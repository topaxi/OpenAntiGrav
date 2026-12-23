//! The shockwave rings in HD's chain ([`crate::hd_rings`]): drawn into the scene after the
//! ladder, the gate and the blurs have read it, and before the zoom ring and the encode, the
//! order `FunkLayer_RunBloomChain` (`0x003b4690`) draws them in.

use super::Chain;
use crate::hd_rings::Pass;
use crate::wo_composite::Rings;

/// The pass, the device it sizes its copy on, and the rings the next run draws.
#[derive(Debug)]
pub(super) struct Layer {
    device: wgpu::Device,
    pass: Pass,
    next: Option<Rings>,
}

impl Chain {
    /// Builds the rings' pass for a race that can raise one, or drops it: a chain without it
    /// draws none. `multisampled` is whether the depth the rings are tested against is.
    pub fn attach_rings(&self, device: &wgpu::Device, raised: bool, multisampled: bool) {
        let encoded = self.params.store == oag_display::scene_store::SceneStore::Encoded;
        *self.rings.borrow_mut() = raised.then(|| Layer {
            device: device.clone(),
            pass: Pass::new(device, self.scene_format(), encoded, multisampled),
            next: None,
        });
    }

    /// The rings the next run draws over its view, and no run after it.
    pub fn set_rings(&self, rings: Option<Rings>) {
        if let Some(layer) = self.rings.borrow_mut().as_mut() {
            layer.next = rings;
        }
    }

    pub(super) fn draw_rings(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        (origin, viewport): ((u32, u32), (u32, u32)),
    ) {
        let mut layer = self.rings.borrow_mut();
        let Some(layer) = layer.as_mut() else {
            return;
        };
        let Some(rings) = layer.next.take() else {
            return;
        };
        layer.pass.draw(
            &layer.device,
            queue,
            encoder,
            (&self.sized.scene.texture, &self.sized.scene.view),
            (origin.0, origin.1, viewport.0, viewport.1),
            &rings,
        );
    }
}
