//! What the engine reads of `AudioConfig.xml`: the rear low-pass's two values, and how far each
//! of a title's emitters is heard.
//!
//! `Data\sound\GlobalAudioConfig.xml` carries `<RearOcclusion>` with one
//! `max_frequency` per output layout, and a circuit's own `AudioConfig.xml`
//! may carry a `<DistanceFilter low_pass="0">` (Moa Therma's), which reads as a
//! high-pass rather than a low-pass (`docs/ghidra/functions/ps4-omega-eu/audio-3d.md`,
//! "The rear low-pass"). Scanned as text, like the rest of the sound tables:
//! one authored document, attributes of single elements.

/// The `max_frequency` of `<RearOcclusion>`'s `child` (`Stereo` or `Surround`), in hertz.
#[must_use]
pub fn rear_occlusion_max_frequency(xml: &str, child: &str) -> Option<f32> {
    let open = xml.find("<RearOcclusion")?;
    let body = &xml[open..];
    let body = &body[..body.find("</RearOcclusion>").unwrap_or(body.len())];
    let from = body.find(&format!("<{child} "))?;
    let element = &body[from..from + body[from..].find('>')?];
    attribute(element, "max_frequency")
}

/// Whether the circuit's `<DistanceFilter>` has its low-pass switched off
/// (`low_pass="0"`), which is the one circuit whose filter is not a low-pass.
#[must_use]
pub fn distance_filter_low_pass_off(xml: &str) -> bool {
    let Some(open) = xml.find("<DistanceFilter") else {
        return false;
    };
    let element = &xml[open..open + xml[open..].find('>').unwrap_or(xml.len() - open)];
    attribute(element, "low_pass") == Some(0.0)
}

/// One `<EmitterRadius>` of a `GlobalAudioConfig.xml`: how far an emitter of this kind is heard.
#[derive(Debug, Clone, PartialEq)]
pub struct EmitterRadius {
    /// The kind (`RocketFire`, `ShipEngine`).
    pub name: String,
    /// Full level up to here, world units (`min`).
    pub inner: f32,
    /// Silent from here, world units (`max`).
    pub outer: f32,
}

/// Every `<EmitterRadius>` of the document, in its order, comments left out. The pair is the row's
/// own `min` and `max`, or where it nests one per output layout (HD's) its `<Stereo>` child's; a
/// row with neither is not returned.
#[must_use]
pub fn emitter_radii(xml: &str) -> Vec<EmitterRadius> {
    let xml = without_comments(xml);
    xml.split("<EmitterRadius ")
        .skip(1)
        .filter_map(|rest| {
            let body = &rest[..rest.find("</EmitterRadius>").unwrap_or(rest.len())];
            // The space the split took is what `attribute` looks for before a name.
            let element = format!(" {}", &body[..body.find('>')?]);
            let (inner, outer) = pair(&element).or_else(|| pair(&stereo(body)?))?;
            Some(EmitterRadius {
                name: text(&element, "name")?.to_string(),
                inner,
                outer,
            })
        })
        .collect()
}

/// `<Gamma>`'s `<Global>` value: the exponent of the level curve is one over it, so `1` is a
/// straight line.
#[must_use]
pub fn global_gamma(xml: &str) -> Option<f32> {
    let gamma = gamma_block(xml)?;
    let from = gamma.find("<Global")?;
    let element = &gamma[from..from + gamma[from..].find('>')?];
    attribute(element, "value").or_else(|| {
        let body = &gamma[from..from + gamma[from..].find("</Global>")?];
        attribute(&stereo(body)?, "value")
    })
}

/// `<Gamma>`'s `<Ship>` `<Stereo>` pair, `(min, max)`: the gamma of the ships' own table with one
/// craft audible and with all eight. [`None`] where the file nests no pair per output layout.
#[must_use]
pub fn ship_gamma(xml: &str) -> Option<(f32, f32)> {
    let gamma = gamma_block(xml)?;
    let from = gamma.find("<Ship")?;
    let body = &gamma[from..from + gamma[from..].find("</Ship>")?];
    pair(&stereo(body)?)
}

fn gamma_block(xml: &str) -> Option<String> {
    let xml = without_comments(xml);
    let body = &xml[xml.find("<Gamma>")?..];
    Some(body[..body.find("</Gamma>")?].to_string())
}

/// The `<Stereo>` element inside `body`, the output layout this engine mixes for, on one line.
fn stereo(body: &str) -> Option<String> {
    let from = body.find("<Stereo")?;
    let element = &body[from..from + body[from..].find('>')?];
    Some(element.replace(['\t', '\n', '\r'], " "))
}

fn pair(element: &str) -> Option<(f32, f32)> {
    Some((attribute(element, "min")?, attribute(element, "max")?))
}

fn without_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(open) = rest.find("<!--") {
        out.push_str(&rest[..open]);
        rest = rest[open..]
            .find("-->")
            .map_or("", |close| &rest[open + close + 3..]);
    }
    out.push_str(rest);
    out
}

fn attribute(element: &str, name: &str) -> Option<f32> {
    let value = text(element, name)?;
    value.trim_end_matches('f').trim().parse().ok()
}

fn text<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let from = element.find(&key)? + key.len();
    Some(&element[from..from + element[from..].find('"')?])
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLOBAL: &str = r#"<AudioConfig>
  <RearOcclusion>
    <Stereo max_frequency="14000.0"/>
    <Surround max_frequency="24000.0"/>
  </RearOcclusion>
  <Gamma value="1"/>
</AudioConfig>"#;

    #[test]
    fn each_layout_reads_its_own_value() {
        assert_eq!(
            rear_occlusion_max_frequency(GLOBAL, "Stereo"),
            Some(14000.0)
        );
        assert_eq!(
            rear_occlusion_max_frequency(GLOBAL, "Surround"),
            Some(24000.0)
        );
        assert_eq!(rear_occlusion_max_frequency(GLOBAL, "Mono"), None);
    }

    #[test]
    fn a_file_with_no_block_reads_nothing() {
        assert_eq!(
            rear_occlusion_max_frequency("<AudioConfig/>", "Stereo"),
            None
        );
    }

    #[test]
    fn the_radii_are_the_rows_with_a_pair_and_not_a_comment() {
        let xml = r#"<EmitterRadii>
  <!-- <EmitterRadius name="RocketFire" min="1.0" max="2.0"/> -->
  <EmitterRadius name="RocketFire" min="25.0" max="300.0"/>
  <EmitterRadius name="GenericMedium"  min="15.0" max="320.0" />
  <EmitterRadius name="ShipEngine">
    <Stereo min="25.0" max="150.0" />
  </EmitterRadius>
  <EmitterRadius name="Turbo"></EmitterRadius>
</EmitterRadii>
<Gamma><!-- 1.0 = linear --><Global  value="1.5" /><Ship min="1.0" max="1.0" /></Gamma>"#;
        let row = |name: &str, inner, outer| EmitterRadius {
            name: name.to_string(),
            inner,
            outer,
        };
        assert_eq!(
            emitter_radii(xml),
            [
                row("RocketFire", 25.0, 300.0),
                row("GenericMedium", 15.0, 320.0),
                row("ShipEngine", 25.0, 150.0)
            ]
        );
        assert_eq!(global_gamma(xml), Some(1.5));
        assert_eq!(global_gamma(GLOBAL), None);
        assert_eq!(ship_gamma(xml), None);
    }

    #[test]
    fn a_pair_per_output_layout_reads_the_stereo_one() {
        let xml = "<EmitterRadii><EmitterRadius name=\"RocketFire\">\r\n\t<Stereo \tmin=\"25.0\" max=\"300.0\" />\r\n\t<Surround\tmin=\"15.0\" max=\"200.0\" />\r\n</EmitterRadius></EmitterRadii>\
<Gamma><Global><Stereo value=\"1.5\" /><Surround value=\"1.6\" /></Global>\
<Ship><Stereo min=\"1.2\" max=\"0.8\" /><Surround min=\"1.2\" max=\"0.4\" /></Ship></Gamma>";
        let radii = emitter_radii(xml);
        assert_eq!((radii[0].inner, radii[0].outer), (25.0, 300.0));
        assert_eq!(global_gamma(xml), Some(1.5));
        assert_eq!(ship_gamma(xml), Some((1.2, 0.8)));
    }

    #[test]
    fn only_a_zero_low_pass_is_off() {
        let off = r#"<DistanceFilter near_cutoff="0.0" far_cutoff="999.0" low_pass="0"/>"#;
        let on = r#"<DistanceFilter near_cutoff="23999.0" far_cutoff="23999.0" low_pass="1"/>"#;
        assert!(distance_filter_low_pass_off(off));
        assert!(!distance_filter_low_pass_off(on));
        assert!(!distance_filter_low_pass_off("<AudioConfig/>"));
    }
}
