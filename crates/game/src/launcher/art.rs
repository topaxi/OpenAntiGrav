//! Reading the cards' system art off the render thread, for the shared
//! chooser's sheet ([`oag_ui_screens::shell::launcher::art`]).

use oag_source::art::{Art, Picture};
use oag_texture::replacer::Image;
use oag_ui_screens::shell::launcher::art::{self, Loaded};
use oag_ui_screens::shell::launcher::route::PIXELS;

/// Reads every source's art and builds the sheet. Files and decoding: call it
/// from a worker.
#[must_use]
pub fn load(sources: &[String], route: bool) -> Loaded {
    load_with(sources, route, |source| {
        oag_source::art::read(source, super::backdrop::decode)
    })
}

/// [`load`] with the reader handed in.
pub fn load_with(sources: &[String], route: bool, read: impl Fn(&str) -> Option<Art>) -> Loaded {
    let image = |p: Picture| Image {
        width: p.width,
        height: p.height,
        rgba: p.rgba,
    };
    let art = sources.iter().filter_map(|source| {
        read(source).map(|art| art::Art {
            source: source.clone(),
            name: art.name,
            picture: image(art.picture),
            logo: art.logo.map(image),
        })
    });
    let loaded = art::build(art, sources.len(), route, PIXELS);
    if route {
        oag_ui_screens::shell::launcher::route::prepare_fields();
    }
    loaded
}
