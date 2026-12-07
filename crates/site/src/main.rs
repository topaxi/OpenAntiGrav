//! `oag-site` natively: renders the site's race headless to PNGs, for judging the look.
//!
//! ```sh
//! oag-site --out DIR [--size 1920x1080] [--at 900,960] [--take 600]
//! ```
//!
//! `--at` lists the ticks to write a frame at (`DIR/site_<tick>.png`); `--take` hands slot
//! 0 to a scripted person at that tick (Cross held, the autopilot's own steering read
//! back as the stick), so the chase camera and the takeover show.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> anyhow::Result<()> {
    native::run()
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use anyhow::{Context, Result, bail};
    use oag_gameplay::InputSnapshot;
    use oag_site::{Site, camera::Camera, draw::Wire, wire};

    struct Args {
        out: std::path::PathBuf,
        width: u32,
        height: u32,
        at: Vec<u64>,
        take: Option<u64>,
        release: Option<u64>,
    }

    fn args() -> Result<Args> {
        let mut out = None;
        let (mut width, mut height) = (1920, 1080);
        let mut at = vec![900];
        let mut take = None;
        let mut release = None;
        let mut it = std::env::args().skip(1);
        while let Some(a) = it.next() {
            let mut value = || it.next().context("missing value");
            match a.as_str() {
                "--out" => out = Some(value()?.into()),
                "--size" => {
                    let v = value()?;
                    let (w, h) = v.split_once('x').context("--size WxH")?;
                    (width, height) = (w.parse()?, h.parse()?);
                }
                "--at" => {
                    at = value()?
                        .split(',')
                        .map(str::parse)
                        .collect::<Result<_, _>>()?
                }
                "--take" => take = Some(value()?.parse()?),
                "--release" => release = Some(value()?.parse()?),
                other => bail!("unknown argument {other}"),
            }
        }
        Ok(Args {
            out: out.context("--out DIR")?,
            width,
            height,
            at,
            take,
            release,
        })
    }

    pub fn run() -> Result<()> {
        env_logger::init();
        let args = args()?;
        std::fs::create_dir_all(&args.out)?;
        let mut site = Site::new(7);
        let track = wire::track(&site.track, 1);
        let fine = wire::track(&site.track, oag_site::FINE_DIVISIONS);
        let instance = wgpu::Instance::default();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .context("no GPU adapter")?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .context("requesting the device")?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut pass = Wire::new(&device, format, &track, &fine);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("site frame"),
            size: wgpu::Extent3d {
                width: args.width,
                height: args.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let row = (args.width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("site readback"),
            size: u64::from(row * args.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut camera = Camera::default();
        let last = args.at.iter().copied().max().unwrap_or(0);
        let mut held = oag_gameplay::input::Input::new();
        for tick in 0..=last {
            if Some(tick) == args.take {
                site.take_over();
                camera.cut();
            }
            if Some(tick) == args.release {
                site.release();
                camera.cut();
            }
            // The scripted person: Cross held, the stick the autopilot's own driver would use.
            let mut pad = InputSnapshot::default();
            if site.mode != oag_site::Mode::Attract {
                held.begin_frame(oag_gameplay::input::Button::Cross.bit());
                pad.buttons = held;
                pad.stick_x = scripted_stick(&site);
            }
            site.tick(pad);
            // The camera eases every tick, as it would at 60 frames a second.
            let (frame, craft) = site.frame(&mut camera, args.width, args.height, 0.08);
            if !args.at.contains(&tick) {
                continue;
            }
            pass.prepare(&queue, &frame, &craft);
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            pass.draw(&mut encoder, &view);
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: Some(args.height),
                    },
                },
                texture.size(),
            );
            queue.submit(Some(encoder.finish()));
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            device.poll(wgpu::PollType::wait_indefinitely())?;
            let mut pixels = Vec::with_capacity((args.width * args.height * 4) as usize);
            {
                let data = slice
                    .get_mapped_range()
                    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
                for y in 0..args.height {
                    let start = (y * row) as usize;
                    pixels.extend_from_slice(&data[start..start + (args.width * 4) as usize]);
                }
            }
            readback.unmap();
            let path = args.out.join(format!("site_{tick:05}.png"));
            std::fs::write(
                &path,
                oag_texture::png::encode_rgba(args.width, args.height, &pixels),
            )?;
            let s = &site.race.core.sim.world.ships[oag_site::PLAYER_SLOT].physics;
            println!(
                "wrote {} ({:?}) slot 0 at {:?} {:.0} u/s blend {:.1}",
                path.display(),
                site.mode,
                s.body.position,
                s.body.linear_velocity.length(),
                s.mag_lock_blend
            );
        }
        Ok(())
    }

    /// Steers toward the track's centre line a little way ahead: enough to keep a scripted
    /// person on the road for a screenshot.
    fn scripted_stick(site: &Site) -> f32 {
        let body = &site.race.core.sim.world.ships[oag_site::PLAYER_SLOT]
            .physics
            .body;
        let line = site.race.core.sim.racing_line();
        let here = line.nearest(body.position, 0, line.len());
        let ahead = line.point((here + 12) % line.len());
        let to = ahead - body.position;
        (to.normalize_or_zero().dot(body.right()) * 4.0).clamp(-1.0, 1.0)
    }
}
