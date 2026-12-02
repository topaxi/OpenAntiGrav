//! Which `override` constants each entry point of a shader reads.
//!
//! A render pipeline cache keyed on a stage's constants (`oag-mesh`'s
//! `pipeline_cache`) can leave out a constant the stage never reads: two
//! pipelines that differ only there compile to the same code. This walks the
//! naga IR of an entry point and every function it calls for
//! `Expression::Override`.
//!
//! **An answer of `None` means "every override"**: an override used at global
//! scope (another override's initialiser, a private variable's initialiser, an
//! array length) is not traced, so a shader that has one gets no table and a
//! cache keeps every constant.

use std::collections::BTreeSet;

use naga::{Block, Expression, Function, Handle, Module, Statement};

/// Every entry point of `source` with the overrides it reads, by name, in
/// declaration order; `None` for a shader this does not trace (see the module doc).
///
/// # Panics
///
/// On a shader `naga` will not parse; [`crate::validate`] has run first.
#[must_use]
pub fn override_reads(source: &str) -> Option<Vec<(String, Vec<String>)>> {
    let module = naga::front::wgsl::parse_str(source).expect("a shader that validated");
    let global_use = module
        .global_expressions
        .iter()
        .any(|(_, expression)| matches!(expression, Expression::Override(_)));
    let pending_size = module.types.iter().any(|(_, ty)| {
        matches!(
            ty.inner,
            naga::TypeInner::Array {
                size: naga::ArraySize::Pending(_),
                ..
            } | naga::TypeInner::BindingArray {
                size: naga::ArraySize::Pending(_),
                ..
            }
        )
    });
    if global_use || pending_size {
        return None;
    }
    Some(
        module
            .entry_points
            .iter()
            .map(|entry| {
                let mut read = BTreeSet::new();
                let mut seen = BTreeSet::new();
                reads_of(&module, &entry.function, &mut read, &mut seen);
                let names = module
                    .overrides
                    .iter()
                    .filter(|(handle, _)| read.contains(handle))
                    .map(|(_, o)| o.name.clone().expect("a WGSL override is named"))
                    .collect();
                (entry.name.clone(), names)
            })
            .collect(),
    )
}

fn reads_of(
    module: &Module,
    function: &Function,
    read: &mut BTreeSet<Handle<naga::Override>>,
    seen: &mut BTreeSet<Handle<Function>>,
) {
    for (_, expression) in function.expressions.iter() {
        if let Expression::Override(handle) = expression {
            read.insert(*handle);
        }
    }
    let mut callees = Vec::new();
    calls_in(&function.body, &mut callees);
    for callee in callees {
        if seen.insert(callee) {
            reads_of(module, &module.functions[callee], read, seen);
        }
    }
}

fn calls_in(block: &Block, out: &mut Vec<Handle<Function>>) {
    for statement in block.iter() {
        match statement {
            Statement::Call { function, .. } => out.push(*function),
            Statement::Block(inner) => calls_in(inner, out),
            Statement::If { accept, reject, .. } => {
                calls_in(accept, out);
                calls_in(reject, out);
            }
            Statement::Switch { cases, .. } => {
                for case in cases {
                    calls_in(&case.body, out);
                }
            }
            Statement::Loop {
                body, continuing, ..
            } => {
                calls_in(body, out);
                calls_in(continuing, out);
            }
            _ => {}
        }
    }
}

/// Writes `$OUT_DIR/<artifact>_override_reads.rs` from `$OUT_DIR/<artifact>.wgsl`
/// (what [`crate::link`] wrote): a `&[(&str, &[&str])]` expression, entry point and
/// the overrides it reads, for `include!`. An untraced shader writes an empty
/// slice, which a reader takes as "every override" for every entry point.
///
/// # Panics
///
/// When `OUT_DIR` is unset or a file cannot be read or written.
pub fn write_override_reads(artifact: &str) {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let source =
        std::fs::read_to_string(out.join(format!("{artifact}.wgsl"))).expect("the linked artifact");
    let mut text = String::from("&[\n");
    for (entry, names) in override_reads(&source).unwrap_or_default() {
        let names: Vec<String> = names.iter().map(|name| format!("{name:?}")).collect();
        text.push_str(&format!("    ({entry:?}, &[{}]),\n", names.join(", ")));
    }
    text.push(']');
    std::fs::write(out.join(format!("{artifact}_override_reads.rs")), text)
        .expect("writing the override table");
}

#[cfg(test)]
mod tests {
    use super::override_reads;

    #[test]
    fn an_entry_point_reads_what_it_and_its_callees_name() {
        let source = "
            override a: f32 = 0.0;
            override b: f32 = 0.0;
            override c: f32 = 0.0;
            fn helper() -> f32 { return b; }
            fn side() { _ = c; }
            @fragment fn one() -> @location(0) vec4<f32> {
                if a > 0.0 { side(); }
                return vec4(helper());
            }
            @fragment fn two() -> @location(0) vec4<f32> { return vec4(a); }
        ";
        let reads = override_reads(source).expect("traced");
        assert_eq!(
            reads,
            vec![
                ("one".to_string(), vec!["a".into(), "b".into(), "c".into()]),
                ("two".to_string(), vec!["a".into()]),
            ]
        );
    }

    #[test]
    fn an_override_used_at_global_scope_is_not_traced() {
        let source = "
            override a: f32 = 0.0;
            override b: f32 = a * 2.0;
            @fragment fn one() -> @location(0) vec4<f32> { return vec4(b); }
        ";
        assert_eq!(override_reads(source), None);
    }
}
