//! The whole of the drawing API in use: plain `citro3d` calls behind a few functions.
//!
//! Every pointer handed to the GPU is in linear memory that lives as long as the program.

use std::ffi::CString;
use std::mem::MaybeUninit;
use std::rc::Rc;

use citro3d_sys as c3d;
use oag_console_pack as pack;
use oag_mesh::craft_shadow::DEPTH_PULL;

use crate::camera;

mod overlap;
use overlap::Overlap;

/// The matrix of what is laid in the top screen's pixels, `x` right and `y` down.
pub const FLAT: [[f32; 4]; 4] = [
    [0.0, -1.0 / 120.0, 0.0, 1.0],
    [-1.0 / 200.0, 0.0, 0.0, 1.0],
    [0.0, 0.0, 0.0, -0.5],
    [0.0, 0.0, 0.0, 1.0],
];

/// The top screen as the GPU sees it: turned a quarter.
const WIDTH: i32 = 240;
const HEIGHT: i32 = 400;

#[repr(C, align(4))]
struct Words<const N: usize>([u8; N]);
static SHADER: &Words<{ include_bytes!(concat!(env!("OUT_DIR"), "/circuit.shbin")).len() }> =
    &Words(*include_bytes!(concat!(env!("OUT_DIR"), "/circuit.shbin")));

/// A block of linear memory. Dropped only while the GPU reads none of it
/// ([`Gpu::settle`]), as every picture and buffer of a race is.
pub struct Linear(*mut u8, usize);

impl Linear {
    pub fn copy_of(bytes: &[u8]) -> Option<Self> {
        // SAFETY: a fresh allocation of the length copied into it.
        unsafe {
            let at = ctru_sys::linearAlloc(bytes.len().max(4)).cast::<u8>();
            if at.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len());
            let _ = ctru_sys::GSPGPU_FlushDataCache(at.cast(), bytes.len() as u32);
            Some(Self(at, bytes.len().max(4)))
        }
    }

    /// Overwrites the block's start and hands it to the GPU. The GPU must not be reading it.
    pub fn write(&mut self, bytes: &[u8]) {
        assert!(bytes.len() <= self.1);
        // SAFETY: inside the allocation, checked above.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.0, bytes.len());
            let _ = ctru_sys::GSPGPU_FlushDataCache(self.0.cast(), bytes.len() as u32);
        }
    }

    /// Has `write` fill the block's start in place, and hands the items it says it wrote to
    /// the GPU. The GPU must not be reading the block.
    pub fn fill<T: Copy>(&mut self, write: impl FnOnce(&mut [T]) -> usize) {
        let size = size_of::<T>();
        assert!(self.0.cast::<T>().is_aligned());
        // SAFETY: the allocation's own bytes, set when it was made and aligned for `T`,
        // which the callers' plain vertices take any of.
        unsafe {
            let used = write(std::slice::from_raw_parts_mut(
                self.0.cast::<T>(),
                self.1 / size,
            ));
            let used = (used * size).min(self.1);
            let _ = ctru_sys::GSPGPU_FlushDataCache(self.0.cast(), used as u32);
        }
    }

    /// Has `write` change the block's items in place, and hands the run of them it says it
    /// changed to the GPU. The GPU must not be reading the block.
    pub fn patch<T: Copy>(&mut self, write: impl FnOnce(&mut [T]) -> std::ops::Range<usize>) {
        let size = size_of::<T>();
        assert!(self.0.cast::<T>().is_aligned());
        // SAFETY: the allocation's own bytes, set when it was made and aligned for `T`,
        // which the callers' plain vertices take any of. The flushed run is clamped to it.
        unsafe {
            let changed = write(std::slice::from_raw_parts_mut(
                self.0.cast::<T>(),
                self.1 / size,
            ));
            let from = (changed.start * size).min(self.1);
            let to = (changed.end * size).clamp(from, self.1);
            if to > from {
                let _ =
                    ctru_sys::GSPGPU_FlushDataCache(self.0.add(from).cast(), (to - from) as u32);
            }
        }
    }

    fn at(&self, offset: usize) -> *const libc::c_void {
        // SAFETY: the callers' offsets come from the lengths that made the block.
        unsafe { self.0.add(offset).cast() }
    }
}

impl Drop for Linear {
    fn drop(&mut self) {
        // SAFETY: `linearAlloc` gave it, and the GPU is through with it (see above).
        unsafe { ctru_sys::linearFree(self.0.cast()) };
    }
}

/// A vertex as the GPU reads it, [`pack::PICA_VERTEX`] bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Vertex {
    pub at: [f32; 3],
    pub uv: [f32; 2],
    pub paint: [u8; 4],
}

const _: () = assert!(size_of::<Vertex>() == pack::PICA_VERTEX);

pub struct Texture(Box<c3d::C3D_Tex>);

impl Drop for Texture {
    fn drop(&mut self) {
        // SAFETY: citro3d initialised it, and frees it from the memory it is in.
        unsafe { c3d::C3D_TexDelete(&mut *self.0) };
    }
}

/// How a flat picture's texels are laid out for [`Texture::flat`].
#[derive(Clone, Copy)]
pub enum Texels {
    /// Four bytes a texel, alpha first.
    Rgba8,
    /// Two: alpha, then luminance.
    La8,
    /// Two: red in the top four bits, alpha in the bottom.
    Rgba4,
}

impl Texture {
    /// A picture drawn over the frame, `tiled` in the PICA200's 8x8 tiles; sizes are powers
    /// of two.
    pub fn flat(width: u16, height: u16, texels: Texels, tiled: &[u8]) -> Option<Self> {
        let format = match texels {
            Texels::Rgba8 => ctru_sys::GPU_RGBA8,
            Texels::La8 => ctru_sys::GPU_LA8,
            Texels::Rgba4 => ctru_sys::GPU_RGBA4,
        };
        // SAFETY: `tex` is zeroed, then initialised by citro3d; `tiled` is one level of it.
        unsafe {
            let mut tex: Box<c3d::C3D_Tex> = Box::new(MaybeUninit::zeroed().assume_init());
            if !c3d::C3D_TexInit(&mut *tex, width, height, format) {
                return None;
            }
            c3d::C3D_TexLoadImage(
                &mut *tex,
                tiled.as_ptr().cast(),
                ctru_sys::GPU_TEXFACE_2D,
                0,
            );
            c3d::C3D_TexSetFilter(&mut *tex, ctru_sys::GPU_LINEAR, ctru_sys::GPU_LINEAR);
            c3d::C3D_TexFlush(&mut *tex);
            Some(Self(tex))
        }
    }

    /// Coordinates outside the picture wrap round it.
    pub fn repeat(&mut self) {
        // SAFETY: a setting of an initialised texture.
        unsafe { c3d::C3D_TexSetWrap(&mut *self.0, ctru_sys::GPU_REPEAT, ctru_sys::GPU_REPEAT) };
    }

    /// Holds the picture's edge where texture coordinates run past it, in place of repeating it.
    pub fn clamp(&mut self) {
        let edge = ctru_sys::GPU_CLAMP_TO_EDGE;
        // SAFETY: a setting of an initialised texture.
        unsafe { c3d::C3D_TexSetWrap(&mut *self.0, edge, edge) };
    }

    /// In linear memory, or with `vram` in video memory; `None` when it does not fit there.
    pub fn new(source: &pack::PicaTexture<'_>, vram: bool) -> Option<Self> {
        let format = match source.format {
            pack::PicaFormat::Rgba4444 => ctru_sys::GPU_RGBA4,
            pack::PicaFormat::Rgb565 => ctru_sys::GPU_RGB565,
        };
        // A mip chain only if the pack's goes all the way down to 8 texels, which is what
        // `C3D_TexInitMipmap` allocates and the unit may sample.
        let shortest = source.width.min(source.height);
        let whole = source.levels.len() > 1 && shortest >> (source.levels.len() - 1) == 8;
        // SAFETY: `tex` is zeroed, then initialised by citro3d; each level is as long as
        // the level it is loaded into (`pack::read` checked the sizes).
        unsafe {
            let mut tex: Box<c3d::C3D_Tex> = Box::new(MaybeUninit::zeroed().assume_init());
            let ok = match (vram, whole) {
                (false, true) => {
                    c3d::C3D_TexInitMipmap(&mut *tex, source.width, source.height, format)
                }
                (false, false) => c3d::C3D_TexInit(&mut *tex, source.width, source.height, format),
                (true, _) => {
                    // The smallest side over 8 texels: no chain, as above.
                    let levels = if whole { source.levels.len() } else { 1 };
                    let params = c3d::C3D_TexInitParams {
                        width: source.width,
                        height: source.height,
                        _bitfield_align_1: [],
                        _bitfield_1: c3d::C3D_TexInitParams::new_bitfield_1(
                            (levels - 1) as u8,
                            format as u8,
                            ctru_sys::GPU_TEX_2D as u8,
                            true,
                        ),
                        __bindgen_padding_0: Default::default(),
                    };
                    c3d::C3D_TexInitWithParams(&mut *tex, std::ptr::null_mut(), params)
                }
            };
            if !ok {
                return None;
            }
            let levels = if whole { source.levels.len() } else { 1 };
            for (level, bytes) in source.levels.iter().take(levels).enumerate() {
                // Video memory is filled by the GPU's copy, which reads linear memory only.
                let staged = if vram {
                    Some(Linear::copy_of(bytes)?)
                } else {
                    None
                };
                let from = staged.as_ref().map_or(bytes.as_ptr().cast(), |s| s.at(0));
                c3d::C3D_TexLoadImage(&mut *tex, from, ctru_sys::GPU_TEXFACE_2D, level as i32);
            }
            c3d::C3D_TexSetFilter(&mut *tex, ctru_sys::GPU_LINEAR, ctru_sys::GPU_LINEAR);
            if whole {
                c3d::C3D_TexSetFilterMipmap(&mut *tex, ctru_sys::GPU_LINEAR);
                c3d::C3D_TexSetLodBias(&mut *tex, LEVEL_BIAS);
            }
            c3d::C3D_TexSetWrap(&mut *tex, ctru_sys::GPU_REPEAT, ctru_sys::GPU_REPEAT);
            if !vram {
                c3d::C3D_TexFlush(&mut *tex);
            }
            Some(Self(tex))
        }
    }
}

/// Added to the unit's own choice of level, in levels. The unit goes by the direction a picture
/// is squeezed most in, so a floor seen flat falls to its coarse levels right ahead of the craft;
/// the original's level goes by the distance alone. Chosen, not measured
/// (`ports/n3ds/README.md`, "The level a texture is read at").
const LEVEL_BIAS: f32 = -1.0;

/// A small picture the GPU draws into and then samples: RGB565 in video memory.
pub struct Card {
    pub texture: Texture,
    target: *mut c3d::C3D_RenderTarget,
}

impl Card {
    /// Both sides a power of two from 8 to 1024.
    pub fn new(width: u16, height: u16) -> Option<Self> {
        // SAFETY: `tex` is zeroed, then initialised by citro3d in video memory; the target
        // is made over it, and both are kept for the run.
        unsafe {
            let mut tex: Box<c3d::C3D_Tex> = Box::new(MaybeUninit::zeroed().assume_init());
            let params = c3d::C3D_TexInitParams {
                width,
                height,
                _bitfield_align_1: [],
                _bitfield_1: c3d::C3D_TexInitParams::new_bitfield_1(
                    0,
                    ctru_sys::GPU_RGB565 as u8,
                    ctru_sys::GPU_TEX_2D as u8,
                    true,
                ),
                __bindgen_padding_0: Default::default(),
            };
            if !c3d::C3D_TexInitWithParams(&mut *tex, std::ptr::null_mut(), params) {
                return None;
            }
            c3d::C3D_TexSetFilter(&mut *tex, ctru_sys::GPU_LINEAR, ctru_sys::GPU_LINEAR);
            c3d::C3D_TexSetWrap(&mut *tex, ctru_sys::GPU_REPEAT, ctru_sys::GPU_REPEAT);
            let target = c3d::C3D_RenderTargetCreateFromTex(
                &mut *tex,
                ctru_sys::GPU_TEXFACE_2D,
                0,
                c3d::C3D_DEPTHTYPE {
                    __e: ctru_sys::GPU_RB_DEPTH16,
                },
            );
            (!target.is_null()).then_some(Self {
                texture: Texture(tex),
                target,
            })
        }
    }
}

/// The vertex layout: position, texture coordinate, colour and, with `normals`, a normal.
///
/// # Safety
///
/// Inside a frame.
unsafe fn attributes(normals: bool) {
    // SAFETY: citro3d's own attribute state.
    unsafe {
        let attributes = c3d::C3D_GetAttrInfo();
        c3d::AttrInfo_Init(attributes);
        c3d::AttrInfo_AddLoader(attributes, 0, ctru_sys::GPU_FLOAT, 3);
        c3d::AttrInfo_AddLoader(attributes, 1, ctru_sys::GPU_FLOAT, 2);
        c3d::AttrInfo_AddLoader(attributes, 2, ctru_sys::GPU_UNSIGNED_BYTE, 4);
        if normals {
            c3d::AttrInfo_AddLoader(attributes, 3, ctru_sys::GPU_BYTE, 4);
        }
    }
}

/// What a craft stands in, for the shader: colours `0..=1`, directions in the craft's space.
pub struct Lights {
    /// Whether the sum is times each vertex's own colour, not in its place.
    pub tinted: bool,
    pub ambient: [f32; 3],
    pub towards: [[f32; 3]; 4],
    pub diffuse: [[f32; 3]; 4],
}

impl Drop for Card {
    fn drop(&mut self) {
        // SAFETY: made over `texture` in `new`, which is dropped after this.
        unsafe { c3d::C3D_RenderTargetDelete(self.target) };
    }
}

unsafe extern "C" {
    /// citro3d's own: writes every state it holds as changed into the command list, as a
    /// draw would first. Not in its headers, so not in the bindings.
    fn C3Di_UpdateContext();
}

/// A stretch of the frame's command list, in words.
#[derive(Clone, Copy)]
pub struct Span {
    from: u32,
    to: u32,
}

/// The command list's start, its size and how far it is written, in words.
fn command_list() -> (*mut u32, u32, u32) {
    let (mut at, mut size, mut written) = (std::ptr::null_mut(), 0, 0);
    // SAFETY: reads libctru's three words about the open list.
    unsafe { ctru_sys::GPUCMD_GetBuffer(&mut at, &mut size, &mut written) };
    (at, size, written)
}

pub struct Gpu {
    targets: [*mut c3d::C3D_RenderTarget; 2],
    program: Box<ctru_sys::shaderProgram_s>,
    /// Where `ambient`, `towards`, `diffuse` and `rig` stand.
    light_at: [i32; 4],
    /// Where `env` and `envaxis` stand.
    env_at: [i32; 2],
    matrix_at: i32,
    shift_at: i32,
    uvmap_at: i32,
    pull_at: i32,
    /// Our own frames, once `overlapped` has taken the GPU over from citro3d's.
    overlap: Option<Overlap>,
    /// The benchmark's: targets of 16 bits of colour and of depth, made on first use, and
    /// which of its changes the eyes draw with.
    low: Option<[*mut c3d::C3D_RenderTarget; 2]>,
    pub bench: Bench,
    /// [`Gpu::flat`].
    flat: bool,
    /// [`cover`], for [`Gpu::clear_depth`].
    cover: Rc<[Linear; 2]>,
}

/// A square over the top screen in its pixels, and its two triangles.
fn cover() -> Option<[Linear; 2]> {
    let square: Vec<u8> = [[0.0, 0.0], [400.0, 0.0], [0.0, 240.0], [400.0, 240.0]]
        .into_iter()
        .flat_map(|[x, y]: [f32; 2]| {
            let vertex = Vertex {
                at: [x, y, 0.0],
                uv: [0.0; 2],
                paint: [0; 4],
            };
            let words = vertex.at.into_iter().chain(vertex.uv);
            words.flat_map(f32::to_le_bytes).chain(vertex.paint)
        })
        .collect();
    let indices: Vec<u8> = [0_u16, 1, 2, 2, 1, 3]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    Some([Linear::copy_of(&square)?, Linear::copy_of(&indices)?])
}

/// What a benchmark pass changes in every eye's drawing.
#[derive(Clone, Copy, Default)]
pub struct Bench {
    /// Draw only the first 8 by 8 pixels.
    pub tiny: bool,
    /// Draw into 16-bit targets; only with the overlapped frames.
    pub low: bool,
    pub early: bool,
}

impl Gpu {
    /// Starts citro3d with a command buffer of `commands` bytes. Needs the screens open.
    pub fn new(commands: usize) -> Option<Self> {
        // SAFETY: the documented start-up order; the shader words are static and aligned.
        unsafe {
            if !c3d::C3D_Init(commands) {
                return None;
            }
            ctru_sys::gfxSet3D(true);
            let mut targets = [std::ptr::null_mut(); 2];
            for (target, side) in targets
                .iter_mut()
                .zip([ctru_sys::GFX_LEFT, ctru_sys::GFX_RIGHT])
            {
                *target = c3d::C3D_RenderTargetCreate(
                    WIDTH,
                    HEIGHT,
                    ctru_sys::GPU_RB_RGBA8,
                    c3d::C3D_DEPTHTYPE {
                        __e: ctru_sys::GPU_RB_DEPTH24_STENCIL8,
                    },
                );
                if target.is_null() {
                    return None;
                }
                // RGBA8 out of the GPU into the screen's RGB8, no scaling, no flip.
                let transfer = u32::from(ctru_sys::GX_TRANSFER_FMT_RGB8) << 12;
                c3d::C3D_RenderTargetSetOutput(*target, ctru_sys::GFX_TOP, side, transfer);
            }

            let words = SHADER.0.as_ptr().cast::<u32>().cast_mut();
            let dvlb = ctru_sys::DVLB_ParseFile(words, SHADER.0.len() as u32);
            let mut program: Box<ctru_sys::shaderProgram_s> =
                Box::new(MaybeUninit::zeroed().assume_init());
            let _ = ctru_sys::shaderProgramInit(&mut *program);
            let _ = ctru_sys::shaderProgramSetVsh(&mut *program, (*dvlb).DVLE);
            let name = CString::new("projection").ok()?;
            let matrix_at = i32::from(ctru_sys::shaderInstanceGetUniformLocation(
                program.vertexShader,
                name.as_ptr(),
            ));
            let name = CString::new("eye").ok()?;
            let shift_at = i32::from(ctru_sys::shaderInstanceGetUniformLocation(
                program.vertexShader,
                name.as_ptr(),
            ));
            let mut light_at = [0; 4];
            for (at, name) in light_at
                .iter_mut()
                .zip(["ambient", "towards", "diffuse", "rig"])
            {
                let name = CString::new(name).ok()?;
                *at = i32::from(ctru_sys::shaderInstanceGetUniformLocation(
                    program.vertexShader,
                    name.as_ptr(),
                ));
            }
            let mut env_at = [0; 2];
            for (at, name) in env_at.iter_mut().zip(["env", "envaxis"]) {
                let name = CString::new(name).ok()?;
                *at = i32::from(ctru_sys::shaderInstanceGetUniformLocation(
                    program.vertexShader,
                    name.as_ptr(),
                ));
            }
            let name = CString::new("pull").ok()?;
            let pull_at = i32::from(ctru_sys::shaderInstanceGetUniformLocation(
                program.vertexShader,
                name.as_ptr(),
            ));
            let name = CString::new("uvmap").ok()?;
            let uvmap_at = i32::from(ctru_sys::shaderInstanceGetUniformLocation(
                program.vertexShader,
                name.as_ptr(),
            ));
            Some(Self {
                targets,
                program,
                matrix_at,
                shift_at,
                uvmap_at,
                pull_at,
                light_at,
                env_at,
                overlap: None,
                low: None,
                bench: Bench::default(),
                flat: false,
                cover: Rc::new(cover()?),
            })
        }
    }

    /// From here on the GPU draws one frame while the next is recorded. There is no way back.
    /// `false` when there is no memory for the second command buffer.
    pub fn overlapped(&mut self) -> bool {
        if self.overlap.is_some() {
            return true;
        }
        // SAFETY: no frame is open; three screens' time drains what citro3d still has, and
        // detaching keeps its own swap off the screen.
        unsafe {
            for _ in 0..3 {
                ctru_sys::gspWaitForEvent(ctru_sys::GSPGPU_EVENT_VBlank0, true);
            }
            for side in [ctru_sys::GFX_LEFT, ctru_sys::GFX_RIGHT] {
                c3d::C3D_RenderTargetSetOutput(std::ptr::null_mut(), ctru_sys::GFX_TOP, side, 0);
            }
        }
        self.overlap = Overlap::new();
        self.overlap.is_some()
    }

    /// An eye's colour as the GPU left it, turned as the screen is, once it is done.
    pub fn pixels(&mut self, eye: usize) -> Vec<u8> {
        if let Some(overlap) = &mut self.overlap {
            overlap.finish();
        }
        // SAFETY: the target holds 240 by 400 words of video memory, which the GPU is not
        // writing.
        unsafe {
            let bytes = 240 * 400 * if self.bench.low { 2 } else { 4 };
            let colour = (*self.drawn()[eye]).frameBuf.colorBuf.cast::<u8>();
            let _ = ctru_sys::GSPGPU_InvalidateDataCache(colour.cast(), bytes);
            std::slice::from_raw_parts(colour, bytes as usize).to_vec()
        }
    }

    /// What the last overlapped [`Self::end_frame`] waited for the GPU and for the screen.
    pub fn waited(&self) -> (f32, f32) {
        self.overlap.as_ref().map_or((0.0, 0.0), |o| o.waited())
    }

    /// Returns once the GPU has put the last frame it was given into the screen's memory.
    pub fn settle(&mut self) {
        if let Some(overlap) = &mut self.overlap {
            overlap.finish();
        }
    }

    /// Whether the last picture handed over showed both eyes.
    pub fn both(&self) -> bool {
        self.overlap.as_ref().is_some_and(Overlap::both)
    }

    /// Runs `load` with the GPU idle and its copies done as they are asked for, as filling
    /// video memory needs; a queue of our own would hold them.
    pub fn loading<T>(&mut self, load: impl FnOnce() -> T) -> T {
        self.settle();
        // No texture stays bound over its release.
        // SAFETY: a state call between frames.
        unsafe { c3d::C3D_TexBind(0, std::ptr::null_mut()) };
        if let Some(overlap) = &mut self.overlap {
            overlap.bind(false);
        }
        let loaded = load();
        if let Some(overlap) = &mut self.overlap {
            overlap.bind(true);
        }
        loaded
    }

    /// With `vsync` the frame waits for the screen; without it only for the GPU's last one.
    pub fn begin_frame(&mut self, vsync: bool) {
        // SAFETY: state calls between `C3D_Init` and `C3D_Fini`.
        unsafe {
            match &mut self.overlap {
                Some(overlap) => overlap.begin(),
                None => {
                    c3d::C3D_FrameBegin(if vsync {
                        c3d::C3D_FRAME_SYNCDRAW as u8
                    } else {
                        0
                    });
                }
            }
            c3d::C3D_BindProgram(&mut *self.program);
            attributes(false);
        }
    }

    /// Clears one eye's screen to `rgba` and draws into it with `rows`, the four rows of the
    /// matrix from world space to the turned clip space.
    pub fn eye(&mut self, eye: usize, rgba: u32, rows: [[f32; 4]; 4]) {
        // SAFETY: the target was created in `new`; `C3D_FVec` is four floats, `w` first.
        unsafe {
            let target = self.drawn()[eye];
            match &mut self.overlap {
                Some(overlap) => overlap.eye(eye, target, rgba),
                None => {
                    c3d::C3D_RenderTargetClear(target, c3d::C3D_CLEAR_ALL, rgba, 0);
                    c3d::C3D_FrameDrawOn(target);
                }
            }
        }
        // SAFETY: state calls inside a frame.
        unsafe {
            let cut = if self.bench.tiny {
                ctru_sys::GPU_SCISSOR_NORMAL
            } else {
                ctru_sys::GPU_SCISSOR_DISABLE
            };
            c3d::C3D_SetScissor(cut, 0, 0, 8, 8);
            c3d::C3D_EarlyDepthTest(false, ctru_sys::GPU_EARLYDEPTH_GREATER, 0);
        }
        self.shift(0.0, 0.0);
        self.uvmap([1.0, 1.0, 0.0, 0.0]);
        // The shader reads it on every vertex, and until it is written the GPU holds what the
        // program before this one left there.
        self.pulled(false);
        self.matrix(rows);
    }

    fn drawn(&mut self) -> [*mut c3d::C3D_RenderTarget; 2] {
        match self.low {
            Some(low) if self.bench.low && self.overlap.is_some() => low,
            _ => self.targets,
        }
    }

    /// Makes the benchmark's 16-bit targets; `false` when video memory has no room.
    pub fn make_low(&mut self) -> bool {
        if self.low.is_none() {
            // SAFETY: citro3d is started; the targets are kept for the run.
            let made = [(); 2].map(|()| unsafe {
                c3d::C3D_RenderTargetCreate(
                    WIDTH,
                    HEIGHT,
                    ctru_sys::GPU_RB_RGB565,
                    c3d::C3D_DEPTHTYPE {
                        __e: ctru_sys::GPU_RB_DEPTH16,
                    },
                )
            });
            if made.iter().any(|t| t.is_null()) {
                return false;
            }
            self.low = Some(made);
        }
        true
    }

    /// Clears `card` to black and draws into it from here on, until the next [`Self::eye`].
    /// Once a frame, before the eyes.
    pub fn card(&mut self, card: &Card) {
        // SAFETY: a frame is open; the target lives as long as citro3d.
        unsafe {
            match &mut self.overlap {
                Some(overlap) => overlap.card(card.target),
                None => {
                    c3d::C3D_RenderTargetClear(card.target, c3d::C3D_CLEAR_ALL, 0, 0);
                    c3d::C3D_FrameDrawOn(card.target);
                }
            }
        }
        // SAFETY: a state call inside a frame.
        unsafe { c3d::C3D_EarlyDepthTest(false, ctru_sys::GPU_EARLYDEPTH_GREATER, 0) };
        self.shift(0.0, 0.0);
        self.uvmap([1.0, 1.0, 0.0, 0.0]);
    }

    /// Writes what is pending, then records `draws` and returns where they stand.
    ///
    /// They can be copied by [`Self::again`] if every state and uniform they use they set
    /// themselves, or is the same for whatever they are copied after.
    pub fn record(&mut self, draws: impl FnOnce(&mut Self)) -> Span {
        // SAFETY: a frame is open.
        unsafe { C3Di_UpdateContext() };
        let from = command_list().2;
        draws(self);
        // SAFETY: as above.
        unsafe { C3Di_UpdateContext() };
        Span {
            from,
            to: command_list().2,
        }
    }

    /// The words of `span` once more, onto the eye and the uniforms set since.
    ///
    /// citro3d does not see the copy. What it holds as the GPU's state is right for all the
    /// span itself set, and wrong for a uniform set between: set every one again before it
    /// is used.
    pub fn again(&mut self, span: Span) {
        // SAFETY: a frame is open; the span is inside what is written of this list, and the
        // copy goes after it, inside the list's size.
        unsafe {
            C3Di_UpdateContext();
            let (at, size, written) = command_list();
            let words = span.to - span.from;
            assert!(written + words + 8 < size, "the command list is full");
            ctru_sys::GPUCMD_AddRawCommands(at.add(span.from as usize), words);
            ctru_sys::GPUCMD_AddSingleParam((0xf << 16) | ctru_sys::GPUREG_FRAMEBUFFER_FLUSH, 1);
            ctru_sys::GPUCMD_AddSingleParam((0xf << 16) | ctru_sys::GPUREG_EARLYDEPTH_CLEAR, 1);
        }
    }

    /// Writes the far depth over the whole of the eye and no colour. Without it a real New
    /// 3DS cuts blocks out of a model drawn over a page, in the right eye
    /// (`ports/n3ds/README.md`, "Holes in the right eye").
    pub fn clear_depth(&mut self) {
        let cover = Rc::clone(&self.cover);
        self.over(false);
        self.shift(0.0, 0.0);
        self.matrix(FLAT);
        self.texture(None);
        // SAFETY: state calls inside a frame.
        unsafe {
            c3d::C3D_DepthTest(true, ctru_sys::GPU_ALWAYS, ctru_sys::GPU_WRITE_DEPTH);
            c3d::C3D_DepthMap(true, 0.0, 0.0);
        }
        self.draw(&cover[0], 0, &cover[1], 0, 6, None);
        self.behind(false);
    }

    /// Scale, then offset, of the texture coordinates of the draws from here on.
    pub fn uvmap(&mut self, [su, sv, u, v]: [f32; 4]) {
        // SAFETY: a uniform write inside a frame.
        unsafe {
            c3d::C3D_FVUnifSet(ctru_sys::GPU_VERTEX_SHADER, self.uvmap_at, su, sv, u, v);
        }
    }

    /// Whether the draws from here on are depth-tested nearer the eye than they stand, as
    /// the craft shadows are.
    pub fn pulled(&mut self, on: bool) {
        let units = if on { DEPTH_PULL } else { 0.0 };
        let constant = camera::NEAR * camera::FAR / (camera::NEAR - camera::FAR);
        // SAFETY: a uniform write inside a frame.
        unsafe {
            c3d::C3D_FVUnifSet(
                ctru_sys::GPU_VERTEX_SHADER,
                self.pull_at,
                units,
                constant,
                0.5,
                0.0,
            );
        }
    }

    /// What the eye adds to the draws from here on: `per_w` of clip w and `plain` to clip y.
    pub fn shift(&mut self, per_w: f32, plain: f32) {
        // SAFETY: a uniform write inside a frame.
        unsafe {
            c3d::C3D_FVUnifSet(
                ctru_sys::GPU_VERTEX_SHADER,
                self.shift_at,
                0.0,
                per_w,
                0.0,
                plain,
            );
        }
    }

    /// The draws from here on are a craft under `lights` ([`Self::draw`] then takes its
    /// normals), until [`Self::unlit`].
    pub fn lit(&mut self, lights: &Lights) {
        let [ambient_at, towards_at, diffuse_at, rig_at] = self.light_at;
        let set = |at: i32, [x, y, z]: [f32; 3]| {
            // SAFETY: a uniform write inside a frame.
            unsafe { c3d::C3D_FVUnifSet(ctru_sys::GPU_VERTEX_SHADER, at, x, y, z, 0.0) };
        };
        let [x, y, z] = lights.ambient;
        let tinted = f32::from(u8::from(lights.tinted));
        // SAFETY: a uniform write inside a frame.
        unsafe {
            c3d::C3D_FVUnifSet(ctru_sys::GPU_VERTEX_SHADER, ambient_at, x, y, z, tinted);
        }
        for i in 0..4 {
            set(towards_at + i, lights.towards[i as usize]);
            set(diffuse_at + i, lights.diffuse[i as usize]);
        }
        self.rig(rig_at, true);
    }

    /// The draws from here on read their texture by environment mapping, `axes` being the two
    /// lights in the vertices' own space ([`Self::draw`] then takes their normals); `None`
    /// goes back to the coordinates the vertices carry. Only over [`Self::unlit`].
    pub fn environment(&mut self, axes: Option<[[f32; 3]; 2]>) {
        let [env_at, axis_at] = self.env_at;
        // SAFETY: state calls and uniform writes inside a frame.
        unsafe {
            c3d::C3D_BoolUnifSet(ctru_sys::GPU_VERTEX_SHADER, env_at, axes.is_some());
            for (i, [x, y, z]) in axes.into_iter().flatten().enumerate() {
                let at = axis_at + i as i32;
                c3d::C3D_FVUnifSet(ctru_sys::GPU_VERTEX_SHADER, at, x, y, z, 0.0);
            }
            attributes(axes.is_some());
        }
    }

    pub fn unlit(&mut self) {
        self.rig(self.light_at[3], false);
    }

    fn rig(&mut self, at: i32, on: bool) {
        // SAFETY: state calls inside a frame. The normals are a fourth attribute, three
        // signed bytes and the lit flag.
        unsafe {
            c3d::C3D_BoolUnifSet(ctru_sys::GPU_VERTEX_SHADER, at, on);
            attributes(on);
        }
    }

    /// The matrix the draws from here on go through.
    pub fn matrix(&mut self, rows: [[f32; 4]; 4]) {
        // SAFETY: a uniform write inside a frame; `C3D_FVec` is four floats, `w` first.
        unsafe {
            let mut matrix: c3d::C3D_Mtx = MaybeUninit::zeroed().assume_init();
            for (row, values) in rows.iter().enumerate() {
                for (lane, value) in values.iter().enumerate() {
                    matrix.m[row * 4 + 3 - lane] = *value;
                }
            }
            c3d::C3D_FVUnifMtx4x4(ctru_sys::GPU_VERTEX_SHADER, self.matrix_at, &matrix);
        }
    }

    /// The fixed-function state of one material.
    pub fn material(&mut self, material: &pack::Material, culled: bool, writes_depth: bool) {
        // The extra pass is added over the fragments its own vertices have already drawn.
        let environment = material.surface == pack::Surface::Environment;
        let (source, destination) = match material.blend {
            _ if environment => (ctru_sys::GPU_ONE, ctru_sys::GPU_ONE),
            pack::Blend::Opaque => (ctru_sys::GPU_ONE, ctru_sys::GPU_ZERO),
            pack::Blend::Alpha => (ctru_sys::GPU_SRC_ALPHA, ctru_sys::GPU_ONE_MINUS_SRC_ALPHA),
            pack::Blend::Additive => (ctru_sys::GPU_SRC_ALPHA, ctru_sys::GPU_ONE),
        };
        // SAFETY: state calls inside a frame.
        unsafe {
            c3d::C3D_AlphaBlend(
                ctru_sys::GPU_BLEND_ADD,
                ctru_sys::GPU_BLEND_ADD,
                source,
                destination,
                source,
                destination,
            );
            c3d::C3D_AlphaTest(
                material.alpha_ref > 0.0,
                ctru_sys::GPU_GREATER,
                (material.alpha_ref * 255.0) as i32,
            );
            c3d::C3D_CullFace(if culled {
                ctru_sys::GPU_CULL_BACK_CCW
            } else {
                ctru_sys::GPU_CULL_NONE
            });
            let written = if writes_depth {
                ctru_sys::GPU_WRITE_ALL
            } else {
                ctru_sys::GPU_WRITE_COLOR
            };
            if self.flat {
                c3d::C3D_DepthTest(false, ctru_sys::GPU_ALWAYS, ctru_sys::GPU_WRITE_COLOR);
            } else {
                let test = if environment {
                    ctru_sys::GPU_GEQUAL
                } else {
                    ctru_sys::GPU_GREATER
                };
                c3d::C3D_DepthTest(true, test, written);
            }
            // Only for what fills the depth buffer as it stands: no blend, no alpha test.
            let early = self.bench.early
                && writes_depth
                && material.blend == pack::Blend::Opaque
                && material.alpha_ref <= 0.0;
            c3d::C3D_EarlyDepthTest(early, ctru_sys::GPU_EARLYDEPTH_GREATER, 0);
        }
    }

    /// Over fragments these vertices have already drawn: a fragment at their own depth
    /// passes, and no depth is written. After [`Self::material`].
    pub fn same_depth(&mut self) {
        if self.flat {
            return;
        }
        // SAFETY: a state call inside a frame.
        unsafe {
            c3d::C3D_DepthTest(true, ctru_sys::GPU_GEQUAL, ctru_sys::GPU_WRITE_COLOR);
        }
    }

    /// Both source and destination whole, over what [`Self::material`] set.
    pub fn add_whole(&mut self) {
        // SAFETY: a state call inside a frame.
        unsafe {
            c3d::C3D_AlphaBlend(
                ctru_sys::GPU_BLEND_ADD,
                ctru_sys::GPU_BLEND_ADD,
                ctru_sys::GPU_ONE,
                ctru_sys::GPU_ONE,
                ctru_sys::GPU_ONE,
                ctru_sys::GPU_ONE,
            );
        }
    }

    /// With `pinned` every draw lands a hair in front of the cleared depth: behind all
    /// that is drawn with depth, whatever its own distance.
    pub fn behind(&mut self, pinned: bool) {
        let (scale, offset) = if pinned {
            // Two steps of the depth buffer, 24 bits or the benchmark's 16.
            (
                0.0,
                2.0 / if self.bench.low {
                    65_535.0
                } else {
                    16_777_215.0
                },
            )
        } else {
            (-1.0, 0.0)
        };
        // SAFETY: a state call inside a frame.
        unsafe { c3d::C3D_DepthMap(true, scale, offset) };
    }

    /// The texture times the vertex colour, or the colour alone.
    pub fn texture(&mut self, texture: Option<&mut Texture>) {
        // SAFETY: state calls inside a frame; the texture outlives the frame.
        unsafe {
            let env = c3d::C3D_GetTexEnv(0);
            c3d::C3D_TexEnvInit(env);
            if let Some(texture) = texture {
                c3d::C3D_TexBind(0, &mut *texture.0);
                c3d::C3D_TexEnvSrc(
                    env,
                    c3d::C3D_Both,
                    ctru_sys::GPU_TEXTURE0,
                    ctru_sys::GPU_PRIMARY_COLOR,
                    ctru_sys::GPU_PRIMARY_COLOR,
                );
                c3d::C3D_TexEnvFunc(env, c3d::C3D_Both, ctru_sys::GPU_MODULATE);
            } else {
                c3d::C3D_TexEnvSrc(
                    env,
                    c3d::C3D_Both,
                    ctru_sys::GPU_PRIMARY_COLOR,
                    ctru_sys::GPU_PRIMARY_COLOR,
                    ctru_sys::GPU_PRIMARY_COLOR,
                );
                c3d::C3D_TexEnvFunc(env, c3d::C3D_Both, ctru_sys::GPU_REPLACE);
            }
        }
    }

    /// While `Some`, what is drawn is multiplied by `colour`, its alpha with it, over
    /// whatever [`Self::texture`] combines.
    pub fn times(&mut self, colour: Option<[f32; 4]>) {
        // SAFETY: state calls inside a frame, on the second stage, which nothing else sets.
        unsafe {
            let env = c3d::C3D_GetTexEnv(1);
            c3d::C3D_TexEnvInit(env);
            let Some(colour) = colour else {
                return;
            };
            c3d::C3D_TexEnvSrc(
                env,
                c3d::C3D_Both,
                ctru_sys::GPU_PREVIOUS,
                ctru_sys::GPU_CONSTANT,
                ctru_sys::GPU_CONSTANT,
            );
            c3d::C3D_TexEnvFunc(env, c3d::C3D_Both, ctru_sys::GPU_MODULATE);
            let [r, g, b, a] = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            c3d::C3D_TexEnvColor(env, u32::from_le_bytes([r, g, b, a]));
        }
    }

    /// The texture times `colour` in place of the vertex colour, whose alpha stays.
    pub fn texture_tinted(&mut self, texture: Option<&mut Texture>, colour: [f32; 3]) {
        let [r, g, b] = colour.map(|c| (c * 255.0 + 0.5) as u8);
        self.texture(texture);
        // SAFETY: state calls inside a frame, on the environment `texture` set up.
        unsafe {
            let env = c3d::C3D_GetTexEnv(0);
            c3d::C3D_TexEnvSrc(
                env,
                c3d::C3D_RGB,
                ctru_sys::GPU_TEXTURE0,
                ctru_sys::GPU_CONSTANT,
                ctru_sys::GPU_PRIMARY_COLOR,
            );
            c3d::C3D_TexEnvColor(env, u32::from_le_bytes([r, g, b, 0xff]));
        }
    }

    /// The texture times `colour`, in place of the vertex colour and alpha.
    pub fn texture_coloured(&mut self, texture: Option<&mut Texture>, colour: [f32; 4]) {
        let textured = texture.is_some();
        self.texture(texture);
        // SAFETY: state calls inside a frame, on the environment `texture` set up.
        unsafe {
            let env = c3d::C3D_GetTexEnv(0);
            let first = if textured {
                ctru_sys::GPU_TEXTURE0
            } else {
                ctru_sys::GPU_CONSTANT
            };
            c3d::C3D_TexEnvSrc(
                env,
                c3d::C3D_Both,
                first,
                ctru_sys::GPU_CONSTANT,
                ctru_sys::GPU_CONSTANT,
            );
            c3d::C3D_TexEnvFunc(
                env,
                c3d::C3D_Both,
                if textured {
                    ctru_sys::GPU_MODULATE
                } else {
                    ctru_sys::GPU_REPLACE
                },
            );
            let [r, g, b, a] = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            c3d::C3D_TexEnvColor(env, u32::from_le_bytes([r, g, b, a]));
        }
    }

    /// While on, a material is drawn untested against depth and writes none.
    pub fn flat(&mut self, on: bool) {
        self.flat = on;
    }

    /// Keeps the drawing left of `x`, in the top screen's pixels; `None` lets it all through.
    /// The target stands on its side, so the screen's left is the far end of its long axis.
    pub fn clip_right(&mut self, x: Option<f32>) {
        let edge = x.map_or(HEIGHT, |x| x.clamp(0.0, HEIGHT as f32).round() as i32);
        let mode = match x {
            Some(_) => ctru_sys::GPU_SCISSOR_NORMAL,
            None => ctru_sys::GPU_SCISSOR_DISABLE,
        };
        // SAFETY: state calls inside a frame.
        unsafe {
            c3d::C3D_SetScissor(mode, 0, (HEIGHT - edge) as u32, WIDTH as u32, HEIGHT as u32);
        }
    }

    /// The state of what is drawn flat over the frame: no depth, both faces, blended.
    pub fn over(&mut self, additive: bool) {
        let destination = if additive {
            ctru_sys::GPU_ONE
        } else {
            ctru_sys::GPU_ONE_MINUS_SRC_ALPHA
        };
        // SAFETY: state calls inside a frame.
        unsafe {
            c3d::C3D_EarlyDepthTest(false, ctru_sys::GPU_EARLYDEPTH_GREATER, 0);
            c3d::C3D_AlphaBlend(
                ctru_sys::GPU_BLEND_ADD,
                ctru_sys::GPU_BLEND_ADD,
                ctru_sys::GPU_SRC_ALPHA,
                destination,
                ctru_sys::GPU_SRC_ALPHA,
                destination,
            );
            c3d::C3D_AlphaTest(false, ctru_sys::GPU_GREATER, 0);
            c3d::C3D_CullFace(ctru_sys::GPU_CULL_NONE);
            c3d::C3D_DepthTest(false, ctru_sys::GPU_ALWAYS, ctru_sys::GPU_WRITE_COLOR);
        }
    }

    /// An outlined glyph from an [`Texels::La8`] atlas: the vertex colour where the
    /// luminance is full, `border` where it is none, at the atlas's alpha.
    pub fn glyphs(&mut self, texture: &mut Texture, border: u32) {
        // SAFETY: state calls inside a frame; the texture outlives the frame.
        unsafe {
            let env = c3d::C3D_GetTexEnv(0);
            c3d::C3D_TexEnvInit(env);
            c3d::C3D_TexBind(0, &mut *texture.0);
            c3d::C3D_TexEnvSrc(
                env,
                c3d::C3D_RGB,
                ctru_sys::GPU_PRIMARY_COLOR,
                ctru_sys::GPU_CONSTANT,
                ctru_sys::GPU_TEXTURE0,
            );
            c3d::C3D_TexEnvFunc(env, c3d::C3D_RGB, ctru_sys::GPU_INTERPOLATE);
            c3d::C3D_TexEnvSrc(
                env,
                c3d::C3D_Alpha,
                ctru_sys::GPU_TEXTURE0,
                ctru_sys::GPU_PRIMARY_COLOR,
                ctru_sys::GPU_PRIMARY_COLOR,
            );
            c3d::C3D_TexEnvFunc(env, c3d::C3D_Alpha, ctru_sys::GPU_MODULATE);
            c3d::C3D_TexEnvColor(env, border);
        }
    }

    /// Triangles of the vertices at `vertex_offset`, by `count` indices at `index_offset`.
    pub fn draw(
        &mut self,
        vertices: &Linear,
        vertex_offset: usize,
        indices: &Linear,
        index_offset: usize,
        count: u32,
        normals: Option<(&Linear, usize)>,
    ) {
        // SAFETY: both blocks are linear memory and `pack::read` checked every index
        // against the draw's vertex count.
        unsafe {
            let buffers = c3d::C3D_GetBufInfo();
            c3d::BufInfo_Init(buffers);
            c3d::BufInfo_Add(
                buffers,
                vertices.at(vertex_offset),
                pack::PICA_VERTEX as isize,
                3,
                0x210,
            );
            // Only where the layout declares them: a buffer past the declared attributes
            // breaks the draw.
            let declared = (*c3d::C3D_GetAttrInfo()).attrCount > 3;
            if let Some((normals, offset)) = normals.filter(|_| declared) {
                c3d::BufInfo_Add(buffers, normals.at(offset), 4, 1, 0x3);
            }
            c3d::C3D_DrawElements(
                ctru_sys::GPU_TRIANGLES,
                count as i32,
                c3d::C3D_UNSIGNED_SHORT as i32,
                indices.at(index_offset),
            );
        }
    }

    /// Ends the frame; returns the processor's and the GPU's milliseconds of the last one and
    /// the share of the command buffer used.
    ///
    /// Overlapped, this is where a frame waits: for the GPU's last one and, with `vsync`,
    /// for the screen.
    pub fn end_frame(&mut self, vsync: bool) -> (f32, f32, f32) {
        let (targets, low) = (self.drawn(), self.bench.low && self.low.is_some());
        if let Some(overlap) = &mut self.overlap {
            let (processing, drawing) = overlap.end(targets, low, vsync);
            return (processing, drawing, 0.0);
        }
        // SAFETY: closes the frame `begin_frame` opened.
        unsafe {
            let used = c3d::C3D_GetCmdBufUsage();
            c3d::C3D_FrameEnd(0);
            (
                c3d::C3D_GetProcessingTime(),
                c3d::C3D_GetDrawingTime(),
                used,
            )
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.overlap = None;
        // SAFETY: `new` started citro3d and no frame is open between two frames.
        unsafe { c3d::C3D_Fini() }
    }
}
