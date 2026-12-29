//! The TOML manifest: names, version, integer structure and the counts the glb
//! is checked against. A float the simulation reads lives in the glb, since a decimal
//! round trip is not guaranteed bit-exact; `[props]`, `track.air_seconds` and
//! `[[channels.send]]` are the
//! exceptions, each written as its `f32` widened to `f64`, which reads back the same.

use std::collections::BTreeMap;

use oag_vex::track::Junction;
use serde::{Deserialize, Serialize};

use crate::art::ArtTable;
use crate::pads::PadTable;
use crate::sends::SendRow;
use crate::{Error, FORMAT_MAJOR, SCHEMA_KIND, Track};

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Manifest {
    #[serde(rename = "toml-schema")]
    pub toml_schema: Option<oag_schema::Header>,
    pub track: TrackTable,
    pub spline: Spline,
    pub counts: Counts,
    /// The track's own properties for a simulation mod; written only when it has some.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<ArtTable>,
    /// Which pads each race mode arms; written only when the track says.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pads: BTreeMap<String, PadTable>,
    /// The event channels the track publishes; written only when it publishes any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<ChannelsTable>,
    /// The track's own loading screen; written only when it supplies one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loading: Option<LoadingTable>,
    /// The track's stills; written only when it has some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<PreviewTable>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, toml::Value>,
}

/// `[loading]`: what the track supplies of its loading screen.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct LoadingTable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_heading: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_text: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, toml::Value>,
}

/// `[preview]`: what a track screen shows of the circuit.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PreviewTable {
    #[serde(default)]
    pub pictures: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, toml::Value>,
}

/// Refuses a picture outside the track's own folder, naming it.
fn check_pictures(pictures: &[String]) -> Result<(), Error> {
    match pictures
        .iter()
        .find(|file| !crate::model::is_own_file(file))
    {
        Some(file) => Err(Error::Manifest(format!(
            "preview.pictures {file:?} is not a file inside the track's own folder"
        ))),
        None => Ok(()),
    }
}

impl LoadingTable {
    fn of(loading: &crate::Loading) -> Self {
        Self {
            layout: loading.layout.clone(),
            caption: loading.caption.clone(),
            feature_image: loading.feature_image.clone(),
            feature_title: loading.feature_title.clone(),
            feature_heading: loading.feature_heading.clone(),
            feature_text: loading.feature_text.clone(),
            extra: BTreeMap::new(),
        }
    }

    fn read(self) -> crate::Loading {
        crate::Loading {
            layout: self.layout,
            caption: self.caption,
            feature_image: self.feature_image,
            feature_title: self.feature_title,
            feature_heading: self.feature_heading,
            feature_text: self.feature_text,
        }
    }
}

/// `[channels]`: what a trigger's `oag_emit` may name, and what the race sends by itself.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ChannelsTable {
    #[serde(default)]
    pub publishes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub send: Vec<SendRow>,
    #[serde(flatten)]
    extra: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct TrackTable {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub titles: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_seconds: Option<f64>,
    /// What happens to a craft a moving part leaves no room; written when not the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trapped: Option<String>,
    pub glb: String,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Spline {
    pub point_version: u32,
    #[serde(default)]
    pub path: Vec<PathRow>,
    #[serde(default)]
    pub junction: Vec<JunctionRow>,
}

/// `entry` and `exit` are junction indices, `-1` for none (TOML has no null).
/// `max_spacing_bits` is the `f32`'s bit pattern: an integer, so exact.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PathRow {
    pub points: usize,
    pub entry: i64,
    pub exit: i64,
    pub max_spacing_bits: u32,
}

/// Path indices, `-1` for none: primary then alternate.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct JunctionRow {
    #[serde(deserialize_with = "pair")]
    pub prev: [i64; 2],
    #[serde(deserialize_with = "pair")]
    pub next: [i64; 2],
}

/// Exactly two integers: a fixed-size array alone would read the first two of a
/// longer one and drop the rest unseen.
fn pair<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[i64; 2], D::Error> {
    let given: Vec<i64> = Deserialize::deserialize(d)?;
    <[i64; 2]>::try_from(given)
        .map_err(|v| serde::de::Error::invalid_length(v.len(), &"an array of exactly two integers"))
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Counts {
    pub collision_nodes: usize,
    pub speedup_pads: usize,
    pub weapon_pads: usize,
    /// Written only when the track has art, so a file without it is what 1.0 wrote.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub art_meshes: usize,
    /// Written only when the track has triggers.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub triggers: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// What a manifest read produced for the glb half to finish.
#[derive(Debug)]
pub(crate) struct Parsed {
    pub glb: String,
    pub id: String,
    pub title: String,
    pub host: Option<String>,
    pub titles: Vec<String>,
    pub air_seconds: Option<f32>,
    pub trapped: crate::Trapped,
    pub notes: Vec<String>,
    pub point_version: u32,
    pub paths: Vec<PathRow>,
    pub junctions: Vec<Junction>,
    pub counts: Counts,
    pub art: Option<ArtTable>,
    pub pads: crate::PadRules,
    pub props: crate::props::Props,
    pub channels: Vec<String>,
    pub sends: Vec<crate::sends::Send>,
    pub loading: Option<crate::Loading>,
    pub previews: Vec<String>,
    pub unread: Vec<String>,
}

/// `track.air_seconds` as the race runs it, or why it is refused.
fn air_seconds(given: Option<f64>) -> Result<Option<f32>, String> {
    let allowed = crate::AIR_SECONDS;
    given
        .map(|seconds| {
            let seconds_f32 = seconds as f32;
            if allowed.contains(&seconds_f32) {
                Ok(seconds_f32)
            } else {
                Err(format!(
                    "track.air_seconds is {seconds}; the time in the air before a craft is put \
                     back is {} to {} seconds, or leave the key out for the game's own",
                    allowed.start(),
                    allowed.end()
                ))
            }
        })
        .transpose()
}

/// `track.host` is required when the art borrows from a disc and never empty;
/// no entry of `titles` is empty (ADR-0076 decision 13). The reader runs this
/// once the art is read, the writer before anything is written.
pub(crate) fn host_rule(
    host: Option<&str>,
    art: Option<&crate::art::Art>,
    titles: &[String],
) -> Result<(), String> {
    match host {
        Some(h) if h.trim().is_empty() => {
            return Err(
                "track.host is empty; name the title the art borrows from, e.g. \
                        \"wipeout-pulse\", or leave the key out"
                    .into(),
            );
        }
        None if art.is_some_and(crate::art::Art::borrows_from_a_disc) => {
            return Err(
                "the art borrows from a disc (a host texture or a sky) but track.host \
                        names no title it borrows from, e.g. \"wipeout-pulse\""
                    .into(),
            );
        }
        _ => {}
    }
    if titles.iter().any(|t| t.trim().is_empty()) {
        return Err("track.titles has an empty entry".into());
    }
    Ok(())
}

pub(crate) fn opt(v: i64) -> Option<usize> {
    usize::try_from(v).ok()
}

fn code(v: Option<usize>) -> i64 {
    v.map_or(-1, |i| i64::try_from(i).unwrap_or(i64::MAX))
}

pub(crate) fn write(track: &Track, glb_name: &str) -> Result<String, Error> {
    if track.id.is_empty() {
        return Err(Error::Unwritable("the track has no id".into()));
    }
    host_rule(track.host.as_deref(), track.art.as_ref(), &track.titles)
        .map_err(Error::Unwritable)?;
    track.pads.check().map_err(Error::Unwritable)?;
    let air = track.air_seconds.map(f64::from);
    air_seconds(air).map_err(Error::Unwritable)?;
    check_pictures(&track.previews)?;
    if let Some(loading) = &track.loading {
        loading
            .validate()
            .map_err(|e| Error::Unwritable(e.to_string()))?;
    }
    let manifest = Manifest {
        toml_schema: Some(oag_schema::Header {
            location: oag_schema::location(SCHEMA_KIND, FORMAT_MAJOR),
            version: oag_schema::LANGUAGE_VERSION.to_owned(),
        }),
        track: TrackTable {
            id: track.id.clone(),
            title: track.title.clone(),
            host: track.host.clone(),
            titles: track.titles.clone(),
            air_seconds: air,
            trapped: track.trapped.written(),
            glb: glb_name.to_string(),
            notes: track.notes.clone(),
            extra: BTreeMap::new(),
        },
        spline: Spline {
            point_version: track.ai.version,
            path: track
                .ai
                .paths
                .iter()
                .map(|p| PathRow {
                    points: p.points.len(),
                    entry: code(p.entry),
                    exit: code(p.exit),
                    max_spacing_bits: p.max_spacing.to_bits(),
                })
                .collect(),
            junction: track
                .ai
                .junctions
                .iter()
                .map(|j| JunctionRow {
                    prev: j.prev.map(code),
                    next: j.next.map(code),
                })
                .collect(),
        },
        counts: Counts {
            collision_nodes: track.nodes.len(),
            speedup_pads: track.speedup_pads.len(),
            weapon_pads: track.weapon_pads.len(),
            art_meshes: track.art.as_ref().map_or(0, |a| a.meshes.len()),
            triggers: track.triggers.len(),
        },
        props: crate::props::to_toml(&track.props),
        art: track.art.as_ref().map(ArtTable::of),
        pads: crate::pads::to_tables(&track.pads),
        channels: (!track.channels.is_empty()).then(|| ChannelsTable {
            publishes: track.channels.clone(),
            send: track.sends.iter().map(SendRow::of).collect(),
            extra: BTreeMap::new(),
        }),
        loading: track.loading.as_ref().map(LoadingTable::of),
        preview: (!track.previews.is_empty()).then(|| PreviewTable {
            pictures: track.previews.clone(),
            extra: BTreeMap::new(),
        }),
        extra: BTreeMap::new(),
    };
    toml::to_string(&manifest).map_err(|e| Error::Unwritable(e.to_string()))
}

pub(crate) fn read(text: &str) -> Result<Parsed, Error> {
    let m: Manifest = toml::from_str(text).map_err(|e| Error::Manifest(e.to_string()))?;
    oag_schema::check(m.toml_schema.as_ref(), SCHEMA_KIND, FORMAT_MAJOR)?;
    if m.track.id.is_empty() {
        return Err(Error::Manifest("track.id is empty".into()));
    }
    let mut unread: Vec<String> = m
        .extra
        .keys()
        .map(|k| format!("manifest key [{k}]"))
        .collect();
    unread.extend(
        m.track
            .extra
            .keys()
            .map(|k| format!("manifest key track.{k}")),
    );
    let mut art = m.art;
    if let Some(table) = &mut art {
        unread.extend(
            std::mem::take(&mut table.extra)
                .into_keys()
                .map(|k| format!("manifest key art.{k}")),
        );
    }
    let loading = match m.loading {
        Some(mut table) => {
            unread.extend(
                std::mem::take(&mut table.extra)
                    .into_keys()
                    .map(|k| format!("manifest key loading.{k}")),
            );
            let loading = table.read();
            loading.validate()?;
            Some(loading)
        }
        None => None,
    };
    let previews = match m.preview {
        Some(table) => {
            unread.extend(
                table
                    .extra
                    .keys()
                    .map(|k| format!("manifest key preview.{k}")),
            );
            check_pictures(&table.pictures)?;
            table.pictures
        }
        None => Vec::new(),
    };
    let (channels, sends) = m.channels.map_or_else(Default::default, |table| {
        for key in table.extra.keys() {
            unread.push(format!("manifest key channels.{key}"));
        }
        for key in table.send.iter().flat_map(|row| row.extra.keys()) {
            unread.push(format!("manifest key channels.send.{key}"));
        }
        let sends = table.send.into_iter().map(SendRow::read).collect();
        (table.publishes, sends)
    });
    let pads = crate::pads::from_tables(m.pads, &mut unread)?;
    let n = m.spline.path.len();
    let range = |what: &str, v: i64, limit: usize| -> Result<Option<usize>, Error> {
        if v == -1 {
            return Ok(None);
        }
        match usize::try_from(v) {
            Ok(i) if i < limit => Ok(Some(i)),
            _ => Err(Error::Range {
                what: what.to_string(),
                why: format!("{v} is not -1 or an index below {limit}"),
            }),
        }
    };
    for (i, p) in m.spline.path.iter().enumerate() {
        range(
            &format!("spline.path[{i}].entry"),
            p.entry,
            m.spline.junction.len(),
        )?;
        range(
            &format!("spline.path[{i}].exit"),
            p.exit,
            m.spline.junction.len(),
        )?;
    }
    let junctions = m
        .spline
        .junction
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let one = |name: &str, v: [i64; 2]| -> Result<[Option<usize>; 2], Error> {
                Ok([
                    range(&format!("spline.junction[{i}].{name}[0]"), v[0], n)?,
                    range(&format!("spline.junction[{i}].{name}[1]"), v[1], n)?,
                ])
            };
            Ok(Junction {
                prev: one("prev", j.prev)?,
                next: one("next", j.next)?,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(Parsed {
        glb: m.track.glb,
        id: m.track.id,
        title: m.track.title,
        host: m.track.host,
        titles: m.track.titles,
        air_seconds: air_seconds(m.track.air_seconds).map_err(Error::Manifest)?,
        trapped: crate::Trapped::read(m.track.trapped.as_deref()).map_err(Error::Manifest)?,
        notes: m.track.notes,
        point_version: m.spline.point_version,
        paths: m.spline.path,
        junctions,
        counts: m.counts,
        art,
        pads,
        props: crate::props::from_toml(m.props)?,
        channels,
        sends,
        loading,
        previews,
        unread,
    })
}
