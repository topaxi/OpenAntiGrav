//! Which advert each billboard slot of a circuit shows: the half of
//! [`crate::adverts`] that draws nothing, for the ports as well.

use oag_tables::billboard_pool::Order;
use oag_title::adverts::{Adverts, ColourPool};

/// The catalogue a colour fill draws from, on a title that ships one.
const CATALOGUE: &str = r"Data\Plugins\PI004\Definition.xml";

/// One slot of a circuit that authors a quad for it.
#[derive(Debug, Clone)]
pub struct Slot {
    /// The billboard slot, the `num` of the manifest entry.
    pub slot: u32,
    /// The advert model's entry name, or `None` where the slot shows nothing.
    pub model: Option<String>,
    /// What the load report says about the slot's choice, if anything.
    pub note: Option<String>,
}

/// Every slot of `manifest` the track authors a quad for (`has_quad`) but slot 8,
/// the start gantry's, in manifest order.
///
/// **A slot that names a colour draws its advert from the engine's pool**
/// ([`oag_tables::billboard_pool`]), and the draws are made for every colour slot
/// in manifest order, including those without a quad, because each takes its
/// entry out of the pool.
pub fn slots(
    archives: &mut oag_assets::Archives,
    manifest: &oag_tables::trackstartup::TrackStartup,
    spec: &Adverts,
    seed: u32,
    has_quad: impl Fn(u32) -> bool,
    report: &mut Vec<String>,
) -> Vec<Slot> {
    let catalogue = archives
        .read_name(CATALOGUE)
        .map(|blob| oag_tables::billboard_pool::parse(&blob))
        .unwrap_or_default();
    let order = match spec.colour_pool {
        ColourPool::None => None,
        ColourPool::Counter => Some(Order::Counter),
        ColourPool::Seeded => {
            report.push(format!("advert pool shuffled from seed {seed:#010x}"));
            Some(Order::Seeded(seed))
        }
    };
    let fills = order.map_or_else(Vec::new, |order| {
        oag_tables::billboard_pool::colour_fills(manifest, catalogue, order)
    });
    let mut out = Vec::new();
    for billboard in &manifest.billboards {
        if billboard.num == 8 || !has_quad(billboard.num) {
            continue;
        }
        let (model, note) = match billboard.location() {
            Some(name) => (Some(name.to_string()), None),
            None => match fills.iter().find(|(num, _)| *num == billboard.num) {
                Some((_, Some(entry))) => (
                    Some(entry.location.clone()),
                    Some(format!(
                        "billboard slot {}: the colour {:?} draws {} from the engine's advert pool",
                        billboard.num, billboard.fill, entry.name
                    )),
                ),
                _ if order.is_none() => (
                    None,
                    Some(format!(
                        "billboard slot {} names a colour ({:?}) and this title's advert pool \
                         order is not measured, so its placeholder draws nothing",
                        billboard.num, billboard.fill
                    )),
                ),
                _ => (
                    None,
                    Some(format!(
                        "billboard slot {} names a colour ({:?}) and the advert catalogue \
                         holds no entry for it, so its placeholder draws nothing",
                        billboard.num, billboard.fill
                    )),
                ),
            },
        };
        out.push(Slot {
            slot: billboard.num,
            model,
            note,
        });
    }
    out
}
