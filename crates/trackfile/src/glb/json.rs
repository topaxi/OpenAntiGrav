//! An entity's properties as the glb's `oag_props` extras carry them.

use serde_json::Value;

use crate::Error;
use crate::props::{Props, refuse};

/// A JSON object of properties: numbers and bools.
pub(super) fn from_json(what: &str, value: &Value) -> Result<Props, Error> {
    let object = value
        .as_object()
        .ok_or_else(|| refuse(what, "oag_props entry is not an object"))?;
    object
        .iter()
        .map(|(key, v)| {
            let value = match v {
                Value::Number(n) => n
                    .as_f64()
                    .ok_or_else(|| refuse(what, format!("property {key:?} is not a number")))?
                    as f32,
                Value::Bool(b) => f32::from(u8::from(*b)),
                other => {
                    return Err(refuse(
                        what,
                        format!("property {key:?} is {other}; properties are numbers and bools"),
                    ));
                }
            };
            Ok((key.clone(), value))
        })
        .collect()
}

/// A JSON object of properties, each `f32` widened exactly.
pub(super) fn to_json(props: &Props) -> Value {
    Value::Object(
        props
            .iter()
            .map(|(k, v)| (k.clone(), serde_json::json!(f64::from(*v))))
            .collect(),
    )
}
