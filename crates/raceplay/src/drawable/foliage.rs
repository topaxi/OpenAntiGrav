//! The foliage pair a race build left as a recipe (`mesh_render::Built::foliage_later`).

use oag_mesh_render::mesh_render;

use super::Drawable;

impl Drawable {
    /// The foliage pair: built with the drawable, or built since from its recipe.
    pub(super) fn foliage(&self) -> Option<&mesh_render::Foliage> {
        self.foliage.as_ref().or_else(|| {
            self.foliage_later
                .as_ref()
                .and_then(mesh_render::FoliageRecipe::get)
        })
    }
}
