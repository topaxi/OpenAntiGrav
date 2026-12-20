//! Where a decoded texture goes the moment it exists, when something is ready to take it.
//!
//! The race load decodes every texture of every model before the scene builds a single
//! `Drawable`, so holding them all on the CPU until then made the peak the sum of the whole
//! circuit. An uploader installed on this thread ([`install`]) takes each texture at
//! [`offer`] and hands back one that carries only a picture ([`Texels::Uploaded`]).
//!
//! **One thread-local slot.** The decode sits behind about fifteen `Textures<'_>` callbacks,
//! none of which takes a device, and the load runs on a different thread from the one that
//! builds the scene, so the picture travels in the texture instead. Installs do not nest: a
//! second one replaces the first.
//!
//! The slot holds a trait object, so this module knows nothing of what uploads; `mesh_render`
//! installs the one that does.

use std::any::Any;
use std::cell::RefCell;

use super::ModelTexture;

/// Something that can take a decoded texture and keep its picture.
pub trait TextureUploader: Any {
    /// The texture with its texels replaced by the picture, or handed back as it came when
    /// nothing could be done with it. A texture already [`Texels::Uploaded`] is never offered.
    fn upload(&mut self, texture: ModelTexture) -> ModelTexture;

    /// For [`inspect`].
    fn as_any(&self) -> &dyn Any;
}

thread_local! {
    static SLOT: RefCell<Option<Box<dyn TextureUploader>>> = const { RefCell::new(None) };
}

/// Makes `uploader` this thread's until [`remove`].
pub fn install(uploader: Box<dyn TextureUploader>) {
    SLOT.with(|cell| *cell.borrow_mut() = Some(uploader));
}

/// Empties this thread's slot.
pub fn remove() {
    SLOT.with(|cell| *cell.borrow_mut() = None);
}

/// Whether an uploader is installed on this thread.
#[must_use]
pub fn is_open() -> bool {
    SLOT.with(|cell| cell.borrow().is_some())
}

/// Reads this thread's uploader as an `S`, or `None` with none installed or another kind.
pub fn inspect<S: Any, T>(read: impl FnOnce(&S) -> T) -> Option<T> {
    SLOT.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|uploader| uploader.as_any().downcast_ref::<S>())
            .map(read)
    })
}

/// Runs `f` with this thread's uploader set aside, so a texture it decodes stays on the CPU,
/// and puts the uploader back afterwards.
///
/// For a caller that has to *read* a model's texels at load - the start gantry looks for the
/// frame its board turns green - and builds one small model to do it. A texture decoded under
/// an uploader is replaced by [`Texels::Uploaded`] and has no texels to read.
pub fn without_scope<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Box<dyn TextureUploader>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let held = self.0.take();
            SLOT.with(|cell| *cell.borrow_mut() = held);
        }
    }
    let _restore = Restore(SLOT.with(|cell| cell.borrow_mut().take()));
    f()
}

/// Uploads `texture` if an uploader is installed on this thread, and returns it with its
/// texels replaced by the picture; otherwise returns it unchanged.
///
/// A texture already [`Texels::Uploaded`] passes through.
pub fn offer(texture: ModelTexture) -> ModelTexture {
    #[cfg(not(target_arch = "wasm32"))]
    if matches!(texture.texels, super::Texels::Uploaded { .. }) {
        return texture;
    }
    SLOT.with(|cell| match cell.borrow_mut().as_mut() {
        Some(uploader) => uploader.upload(texture),
        None => texture,
    })
}
