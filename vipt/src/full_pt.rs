//! Path traced light in place of the title's probes, reflections, lamps and
//! shadow masks (`VODKA_PT_FULL=1`). The rays walk the title's own top level and
//! read its own material records, textures, lights, sun and sky; DLSS Ray
//! Reconstruction makes the picture of what they find.
//!
//! The title's passes are found by the hash of their programs and used on their
//! own bindings: the probe trace names the material records of the frame, the
//! irradiance cache's shading holds the lights, the sun and the sky, and the
//! final gather holds the view. `pt/check.py` tells whether a new version
//! of the title or of VODKA still has them all.
use crate::host::{HostList, HostPipeline, Pool};
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::atomic::{
    AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

pub mod menu;

/// How many pixels the picture may have. Each takes some 207 bytes of the card's memory, used or not, and the
/// shaders have these numbers built in: there is a set of them for each. The first does for 2560 x 1440 with DLSS
/// Quality and most else, the second for wide screens with it, the third for DLAA up to 3440 x 1440 and 4K.
const SIZES: [u64; 3] = [1 << 21, 3 << 20, 19 << 18];
/// Which of them it is now: what the private buffer was made for.
pub(crate) fn level() -> usize {
    world().map_or(0, |w| w.level)
}
/// One of our shaders, for each of [`SIZES`].
type Built = [&'static [u8]; 3];
macro_rules! built {
    ($($name:literal),+) => {
        [
            include_bytes!(concat!("full_pt/", $($name,)+ ".dxil")) as &'static [u8],
            include_bytes!(concat!("full_pt/wide/", $($name,)+ ".dxil")) as &'static [u8],
            include_bytes!(concat!("full_pt/large/", $($name,)+ ".dxil")) as &'static [u8],
        ]
    };
}
/// The cells of the light cache, and how many of them get new light at most.
const CELLS: u64 = 1 << 19;
const CELLS_LIT: u64 = 1 << 17;
/// The areas of `shared.hlsli`, one after another.
const SMALL: u64 = 4096 + 256 * 256 * 8 + 256 * 256 * 8 + 256 * 256 + (64 + 64 * 36 * 24 * 16) + (48 * 48 * 12 * 32 + 1088);
/// The rays of a frame for each pixel: 8 bytes each, and as much for what they find.
const RAYS: u64 = 2;
/// Places that are known by where their light comes from.
const HINTS: u64 = 1 << 14;
/// All of it, for so many pixels.
const fn size_for(pixels: u64) -> u64 {
    // What each small square of the picture remembers: its lamps, and the light that
    // bounces on it; then the lamps, close together, and where water lies.
    let known = 256 + pixels / 4 * 16 + 16384 * 16 + pixels / 4 * 3 + 49152 + 17664 + 133120;
    // Where the light of each tile comes from (`OFF_RISE`), and what is kept of water
    // in front of the picture (`OFF_WATER`), at the very end.
    let rises = 16 + pixels / 4 + 16384;
    let waters = 256 + pixels * 16;
    // By how much the trees lean in the wind (`OFF_SWAY`).
    let sways = 32 * 32 * 256;
    // The lamps far off (`OFF_FAR`).
    let fars = 144 + 512 * (32 + 384) + 64 + 2 * (16384 * 256 + 32768 * 80);
    65536 + pixels * 40 + pixels / 16 + SMALL + pixels * 56 + 256 + CELLS * 56 + CELLS_LIT * 4 + 64 + RAYS * pixels * 16 + pixels * 4 + HINTS * (16 + 512 + 512 + 32 + 4 + 8 + 8 + 32) + known + pixels * 4 + 256 + pixels * 36 + pixels / 8 + 8192 + 4096 + rises + waters + sways + fars
}
const DUMP: usize = 8192;
/// Groups of 8 x 8 that cover the picture, whichever of its sizes fits in there.
fn full() -> (u32, u32) {
    full_for(level(), crate::ngx::sizes().map(|[w, h, ..]| [w, h]))
}
/// The usual pictures of a level, and the one there is, which may be wider than any of them (screens of 32:9).
fn full_for(level: usize, now: Option<[u32; 2]>) -> (u32, u32) {
    let most = if level == 0 { (320, 180) } else { (480, 208) };
    match now {
        Some(size) if pixels(size) <= SIZES[level] => (most.0.max(size[0].div_ceil(8)), most.1.max(size[1].div_ceil(8))),
        _ => most,
    }
}
/// How many pixels a picture takes: whole groups of 8 x 8.
fn pixels([w, h]: [u32; 2]) -> u64 {
    u64::from(w.div_ceil(8)) * u64::from(h.div_ceil(8)) * 64
}
/// The picture's size as the title's last gather said it, and how many in a row
/// said the same.
static SIZE_NOW: Mutex<([u32; 2], u32)> = Mutex::new(([0; 2], 0));
/// For how many gathers a size has to stand before other lists go by it.
const STANDS: u32 = 16;
/// Groups of 8 x 8 that cover a picture of that size, no more; all there can be
/// if it is not known or makes no sense.
fn cover([w, h]: [u32; 2]) -> (u32, u32) {
    let most = full();
    if w < 8 || h < 8 || w > most.0 * 8 || h > most.1 * 8 { most } else { (w.div_ceil(8), h.div_ceil(8)) }
}
/// The groups for this gather. `size`: of the depth it reads. A picture may be
/// smaller than its depth, never larger.
fn covered(size: Option<[u32; 2]>, fit: bool) -> (u32, u32) {
    let size = size.unwrap_or_default();
    let mut last = SIZE_NOW.lock().unwrap_or_else(|e| e.into_inner());
    if last.0 == size && last.1 > 0 {
        last.1 = last.1.saturating_add(1);
    } else {
        *last = (size, 1);
        tracing::info!(?size, groups = ?cover(size), fit, dlss = ?crate::ngx::sizes(), "PT full: picture");
    }
    // (Not only once: `enlarge` may have written down a larger one meanwhile, for a picture that is gone again.)
    if last.1 >= STANDS {
        remember();
    }
    if fit { cover(size) } else { full() }
}
/// The groups for passes in other lists, which may be recorded before this frame's
/// gather: as few only once the size stood for a while and DLSS was given the same.
fn steady() -> (u32, u32) {
    let fit = CONTROL.lock().unwrap_or_else(|e| e.into_inner()).fit;
    let (size, times) = *SIZE_NOW.lock().unwrap_or_else(|e| e.into_inner());
    let same = crate::ngx::sizes().is_some_and(|[w, h, ..]| [w, h] == size);
    if fit && times >= STANDS && same { cover(size) } else { full() }
}
pub(crate) const PROBE_TRACE: &str = "f22a76fcb967ee59";
const LIGHTS: &str = "a53a7977fe762268";
const SUN_RECORDS: &str = "a1b20bc47e3c9597";
/// The title's other forms of the sun's shadow by rays: with its ray-traced sun shadows above low some of them run,
/// and the one above does not. Each has the material records and the far trees' pictures in the same entries of the
/// same table (read in all of them). Without, the sun's rays went by records long gone, and far trees had no shade
/// until the scene had their mesh.
const SUN_TRACES: [&str; 23] = [
    "1250dc0656b3c091", "17829ac71aab4e8d", "221925bf9ed4e06e", "22f3f0f74693bff9", "43ce3255529b200a", "534b3645dd344ab2", "693d1d787d4a22eb", "7ec122fc9eedf367",
    "813783478ebb80e6", "881646f629ed5b13", "9701445db7a7e2f9", "9ad3577822ed8af2", "a41f0b553a07e79d", "a96bb7e19625fc8d", "afeea48bbb9913ad", "b1e1f8b58b12a8bb",
    "c2d3fdeffa839418", "d50c03da6d935d87", "e8c962358d862e3f", "e9c39e7efe3c508d", "f656e96a62bb116b", "fb515ca95d694c18", "ffd9788ba9fec033",
];
pub(crate) fn sun_trace(hash: &str) -> Option<&'static str> {
    SUN_TRACES.iter().find(|h| **h == hash).copied()
}
/// `standard:CS_RaytracingResolve`: binds what the materials are made of.
const MATERIALS: &str = "32738648a576fea0";
/// standard_inst:CS_RaytracingResolve: what is said of each thing of a series.
const SERIES: &str = "008f3e09ac72b1e0";
/// `CS_ShadowRenderTiledCascades*`, in the title's order; the first has the
/// bindings the sun pass reads.
const SUN_FIRST: &str = "191ecaed66eea3b1";
const SUN_LAST: &str = "f133e35efed2a48a";
const GATHER_A: &str = "2dc364df5d3278b8";
const GATHER_B: &str = "940c2635dc1312f4";
/// The title's filter of the gathered light: reads the motion vectors.
const MOTION: &str = "34fb51b8a0312e82";

/// Whether the light can be ours at all in this run: not where the host has the path tracing inside.
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VODKA_PT_FULL").as_deref() != Ok("1"))
}
/// The title's passes that ours stand before, after or in place of.
pub(crate) const PASSES: [&str; 33] = [
    PROBE_TRACE, LIGHTS, GATHER_A, GATHER_B, SUN_RECORDS, SUN_FIRST, SUN_LAST, MATERIALS, SERIES, LAMP_SHADOWS, MOTION, LAMP_TILES, GLEAM_FILTER, GLEAM_BLUR, CONES,
    PROBES, TILES, HAZE, MATTER, PANE_TILES, PANES, WATERS,
    // Left out while ours stand in their place (`skips`).
    "39f0e9aeb156a61c", "cb6adcc6da2613ff", "66d8f8f6a74feddb", "ffdb43445541c981", "b48d48f8304e5bd3", "6bb493a39685ddcc", "8cb27ccf2d50c606", "51b2cf55e244b3f5",
    "17e736204a05a105", "7168dd781ca7efb9", "3811b0734e389cd6",
];
/// The last of its passes over the lamps that shine in the haze.
const HAZE: &str = "9c15f00bc28065f6";
/// The first pass that reads what each surface is of: it knows which way threads
/// run.
const MATTER: &str = "f0c91b4d2578f5bf";
/// Whether this frame has light of ours for the haze.
static FOG: AtomicBool = AtomicBool::new(false);
/// Where the title puts its light probes, and its lists of tiles that mirror.
const PROBES: &str = "b538852f58c99307";
const TILES: &str = "2cc4c197ee29e291";
/// What of the title's own light is left out while ours stands in its place:
/// 1 its probes, 2 its mirrors, 4 its filter of the light, 8 its cones, 16 its
/// gather of the probes.
static CUT: AtomicU32 = AtomicU32::new(0);
fn cut(c: &Control, whole: u32) -> u32 {
    if whole == 0 || c.strength != 1.0 || c.split > 0.0 {
        return 0;
    }
    if whole & 4 == 0 { c.cut & !(2 | 8) } else { c.cut }
}
/// Whether this dispatch of the title's is left out.
pub(crate) fn skips(p: &HostPipeline) -> bool {
    if !p.compute || !enabled() {
        return false;
    }
    let cut = CUT.load(Relaxed);
    let Some(s) = p.stages.first().filter(|_| cut != 0) else { return false };
    let bit = match s.shader.hash.as_str() {
        PROBE_TRACE | "39f0e9aeb156a61c" | "cb6adcc6da2613ff" | "66d8f8f6a74feddb" | "ffdb43445541c981" | "b48d48f8304e5bd3"
        | "6bb493a39685ddcc" | "8cb27ccf2d50c606" | "51b2cf55e244b3f5" | "17e736204a05a105" => 1,
        "7168dd781ca7efb9" => 2,
        MOTION => 4,
        CONES | "3811b0734e389cd6" => 8,
        GATHER_A | GATHER_B => 16,
        _ => 0,
    };
    cut & bit != 0
}
/// The title's lists of the lamps of each tile of the picture, the last pass
/// over its reflections and the blur that may follow it.
const LAMP_TILES: &str = "307e048e4cdd99d4";
const GLEAM_FILTER: &str = "71883e40620a567a";
const GLEAM_BLUR: &str = "dce085c07b9414b6";
/// How open each pixel is, that the title darkens its mirrors by.
const CONES: &str = "117143a278e9a631";
/// Of the glass in front of the picture: its tiles, and the last pass over what
/// it mirrors.
const PANE_TILES: &str = "a14c1da4be7b9837";
const PANES: &str = "34992f2b65a789a5";
/// The last pass over what its water mirrors (`CS_TemporalResolve2_Water`).
const WATERS: &str = "9a33a94e28209a2f";
/// The title's programs in place of those three where the host hands its reflections on as they were traced ("raw" in
/// its settings, and "Max Ray Tracing"): they put them into the same pictures. No blur comes after them.
const RAW_GLEAM: &str = "4031c6c05fa7ec48";
const RAW_PANES: &str = "1069ceb574bc92ca";
const RAW_WATERS: &str = "441c0b3940ddfa2d";
/// Where it readies the water's rays, the second with a look at the picture first. Which way the water faces is read
/// there, and not by `RAW_WATERS`.
const SEAS: &str = "049459e0c78e0d50";
const SEAS_SCREEN: &str = "11276d0c8bbe180a";
/// Passes that are there or not by the host's settings. One that is not understood takes no light away (`maps.rs`):
/// every build has them made at its start, whether it runs them or not.
pub(crate) const RAW: [&str; 5] = [RAW_GLEAM, RAW_PANES, RAW_WATERS, SEAS, SEAS_SCREEN];
/// The frame, counted from 1, in which one of the first three was there last.
static RAW_LAST: AtomicU64 = AtomicU64::new(0);
/// Whether they are what the title runs now. What `SEAS` shows is kept for them alone.
fn raw_now() -> bool {
    let last = RAW_LAST.load(Relaxed);
    last != 0 && FRAMES.load(Relaxed).saturating_sub(last) < 8
}
/// Ours that goes right behind one of them.
fn raw_put(s: &crate::host::Stage) -> Option<(&'static str, Built)> {
    let given = |all: [u32; 2]| all.iter().all(|u| s.promoted_table_uavs.contains(u));
    match s.shader.hash.as_str() {
        RAW_GLEAM if given([3, 4]) => Some(("putGleamG", built!("putGleamG"))),
        RAW_GLEAM => Some(("putGleamR", built!("putGleamR"))),
        RAW_PANES if !s.sizes => Some(("glassPutG", built!("glassPutG"))),
        RAW_PANES => Some(("glassPut", built!("glassPut"))),
        RAW_WATERS if given([0, 1]) => Some(("waterPutR", built!("waterPutR"))),
        _ => None,
    }
}
/// How often the title has listed its tiles that mirror (once a frame, where it has mirrors at all) since ours last had
/// a place to go in: one of the title's passes that they hang on was there, and ours can be made for it. A host may
/// hand the reflections on by passes we do not know.
static NO_PLACE: AtomicU32 = AtomicU32::new(0);
/// So many frames without, and the mirrors are the title's: with its own left out and ours not taken, what an earlier
/// frame left there would stay, and slide over the picture as the camera turns. Frames in which the title has no
/// mirrors, as in a menu or a map, count for nothing.
const PLACE_WAIT: u32 = 60;
/// Whether the light is ours and the mirrors are the title's all the same, for want of a place.
pub(crate) fn unplaced() -> bool {
    let whole = WHOLE.load(Relaxed);
    whole & 1 != 0 && whole & 4 == 0 && CONTROL.lock().unwrap_or_else(|e| e.into_inner()).mirrors
}
/// What this frame's light is made of: 1 paths on every pixel, 2 the lamps
/// too, 4 mirrors too, 8 with what glows. 0 none: the picture is the title's.
static WHOLE: AtomicU32 = AtomicU32::new(0);
/// The setting `glass`, as the last frame's gather read it.
static GLASS: AtomicU32 = AtomicU32::new(0);
/// The settings `water`, `wet`, `glints` and `drown`, likewise, as "samples" of glass.hlsl holds them.
static WATER: AtomicU32 = AtomicU32::new(0);
/// Whether the sun's shadows are to be put into the water.
pub(crate) fn drowns() -> bool {
    WATER.load(Relaxed) >> 24 != 0
}
/// Whether to paint the water by what became of its shadows, to find a fault.
pub(crate) fn looks() -> bool {
    CONTROL.lock().unwrap_or_else(|e| e.into_inner()).look
}
/// How much of the surfaces' relief the denoiser is told of, 0 to 1 (raise.hlsli).
pub(crate) fn relief() -> f32 {
    CONTROL.lock().unwrap_or_else(|e| e.into_inner()).relief
}
/// How quickly the denoiser follows the light, 0 to 1; none: as it does by itself.
pub(crate) fn quick() -> Option<f32> {
    let quick = CONTROL.lock().unwrap_or_else(|e| e.into_inner()).quick;
    (enabled() && quick > 0.0).then_some(quick)
}
/// The private buffer, while the frame's mirrored light is ours.
pub(crate) fn mirrored() -> Option<&'static ID3D12Resource> {
    if enabled() && WHOLE.load(Relaxed) & 4 != 0 { world().map(|w| &w.buffer) } else { None }
}
/// When the title last came to gather its light (`ngx::clock`): it does so in every picture of its world.
static GATHERED: AtomicU64 = AtomicU64::new(0);
/// Ray Reconstruction made a picture in this run.
static DENOISED: AtomicBool = AtomicBool::new(false);
/// Why the light cannot be ours in this frame, though it is asked for: our
/// paths are only a picture once Ray Reconstruction cleaned them, and there is
/// room for so many pixels.
fn hindered() -> Option<&'static str> {
    // (First what no setting changes: a build whose gather itself could not be taken never comes to the next line.)
    if crate::watch::native() {
        Some("Choose the Classic or Legacy renderer: VIPT does not work in Native")
    } else if let Some(why) = crate::maps::hinder() {
        Some(why)
    // (Asked by the menu before a game is loaded, or over the map: what makes such a picture says nothing of the settings.)
    } else if !crate::ngx::recent(GATHERED.load(Relaxed)) {
        Some("Waiting for the game: no picture to light yet")
    } else if crate::ngx::upscaler() != crate::ngx::DLSS {
        Some("Needs DLSS: choose it as the upscaler")
    } else if !crate::ngx::denoises() {
        Some(if DENOISED.load(Relaxed) { "Ray Reconstruction stopped: turned off, or video memory is full" } else { "Needs Ray Reconstruction: turn it on beside DLSS" })
    } else if let Some(why) = cramped() {
        // (Last of those that ask something of the player: what it makes takes a minute and much memory, for nothing
        // where one of the others stands.)
        Some(why)
    } else if OWN.load(Relaxed).is_null() {
        let since = first_since();
        Some(if REFUSED.load(Relaxed) { "The graphics card refused a step: F4 twice to retry, or update its driver" } else { first_making(since) })
    } else {
        DENOISED.store(true, Relaxed);
        None
    }
}
fn whole(c: &Control) -> u32 {
    if c.on && c.strength > 0.0 && hindered().is_none() {
        1 | u32::from(c.lamps) << 1 | u32::from(c.mirrors) << 2 | u32::from(c.glow) << 3
    } else {
        0
    }
}
fn folder() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| crate::folder().filter(|p| p.is_dir())).as_ref()
}
/// The private buffer, and which of [`SIZES`] it was made for. Whoever writes in it goes by the two together: a shader
/// for another size would find nothing where it looks, or write past the end.
struct World {
    buffer: ID3D12Resource,
    level: usize,
}
impl World {
    fn new(level: usize) -> Option<World> {
        let buffer = crate::host::host()?.uav_buffer(Pool::RayTracing, size_for(SIZES[level]))?;
        Some(World { buffer, level })
    }
}
static WORLD: AtomicPtr<World> = AtomicPtr::new(std::ptr::null_mut());
/// Made when it is first asked for.
fn world() -> Option<&'static World> {
    static FIRST: std::sync::Once = std::sync::Once::new();
    if WORLD.load(Acquire).is_null() {
        FIRST.call_once(|| {
            let level = remembered();
            // (Where a large one has no room the smallest may: `cramped` then says what a larger picture lacks.)
            if let Some(made) = World::new(level).or_else(|| if level > 0 { World::new(0) } else { None }) {
                WORLD.store(Box::into_raw(Box::new(made)), Release);
            }
        });
    }
    // SAFETY: whole when it is stored; `enlarge` lets go of one long after no list uses it.
    unsafe { WORLD.load(Acquire).as_ref() }
}
/// The least of [`SIZES`] that this picture fits in.
fn level_for(asked: u64) -> Option<usize> {
    // (To try a larger one with any picture: a file of that name beside the folder `shaders`.)
    let least = if dev() && folder().is_some_and(|f| f.join("wide.txt").exists()) { SIZES[0] + 1 } else { 0 };
    SIZES.iter().position(|most| asked.max(least) <= *most)
}
fn picture() -> Option<u64> {
    crate::ngx::sizes().map(|[w, h, ..]| pixels([w, h]))
}
/// Larger memory is being made, or what was there before it is not free yet: one at a time.
static MAKING: AtomicBool = AtomicBool::new(false);
/// Since when, for a driver that never comes back from it.
static MAKING_SINCE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// So long no single program ever took (`code` starts the clock again for each).
const MAKING_LONG: std::time::Duration = std::time::Duration::from_secs(300);
/// What the player is told meanwhile.
fn making(since: Option<std::time::Duration>) -> &'static str {
    if since.is_some_and(|long| long > MAKING_LONG) {
        "This takes too long: pick a lower DLSS mode, or restart the game to retry"
    } else {
        "Getting ready for this picture size: a minute or two the first time"
    }
}
/// Since when the first passes are being made (`make_first`).
static FIRST_SINCE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// How long they have been waited for. A driver stuck in the programs of a larger size would be waited for at every start:
/// the next begins with the least.
fn first_since() -> Option<std::time::Duration> {
    let since = FIRST_SINCE.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed());
    if since.is_some_and(|long| long > MAKING_LONG) {
        remember_level(0);
    }
    since
}
/// The same for those: there is no lower size to go back to while they are made.
fn first_making(since: Option<std::time::Duration>) -> &'static str {
    if since.is_some_and(|long| long > MAKING_LONG) {
        "Its shaders take too long: restart the game, or update the graphics driver"
    } else {
        "Getting its shaders ready: longer the first time"
    }
}
/// Which of [`SIZES`] could not be made last, and why. What there was before goes on for the pictures it holds; that one
/// is tried again after a picture that fits, or when path tracing is turned on again (`again`).
static FAILED: Mutex<Option<(usize, &'static str)>> = Mutex::new(None);
/// Why the picture is too large for the memory there is, if it is. What is larger is made beside the game; until
/// then its own light stays.
fn cramped() -> Option<&'static str> {
    let asked = picture()?;
    let now = world().map(|w| w.level);
    let level = match room(asked, memory()) {
        Ok(level) if now.is_some_and(|now| level <= now) => {
            *FAILED.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return None;
        }
        Ok(level) => level,
        Err(why) => return Some(why),
    };
    let last = *FAILED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, why)) = last.filter(|(of, _)| *of == level) {
        return Some(why);
    }
    // (While another is being made this comes by in every frame: what the picture takes by then is asked for then.)
    if !MAKING.swap(true, AcqRel) {
        *MAKING_SINCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
        let make = move || {
            if let Err(why) = enlarge(level) {
                failed(level, why);
            }
            MAKING.store(false, Release);
        };
        if let Err(e) = std::thread::Builder::new().name("pt-enlarge".into()).spawn(make) {
            tracing::warn!(%e, "PT full: no thread for a larger memory");
            failed(level, "Windows gave no thread for it: F4 twice to retry");
            MAKING.store(false, Release);
        }
    }
    let since = MAKING_SINCE.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed());
    if since.is_some_and(|long| long > MAKING_LONG) {
        // (Begun with this size, the next start would have none at all where the driver never comes back from it.)
        remember_level(now.unwrap_or(0));
    }
    Some(making(since))
}
fn failed(level: usize, why: &'static str) {
    *FAILED.lock().unwrap_or_else(|e| e.into_inner()) = Some((level, why));
    // The next start begins with what this one has.
    remember_level(world().map_or(0, |w| w.level));
    tracing::warn!(level, why, "PT full: no larger memory");
}
/// Path tracing was turned on: what was refused before gets another try.
fn again() {
    if !enabled() {
        return;
    }
    *FAILED.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if REFUSED.swap(false, Relaxed) && OWN.load(Relaxed).is_null() {
        make_first();
    }
    // (With no memory at all no frame comes to ask for it.)
    let _ = hindered();
}
/// What a card needs for more than [`MODEST`] pixels: 12 GB, of which a little less can be had. With less, ours and all
/// that the game holds for such a picture would go back and forth.
const AMPLE: u64 = 11 << 30;
/// What there is room for with 8 GB: 3440 x 1440 with DLSS Quality, not 4K with DLSS Balanced.
const MODEST: u64 = 5 << 19;
fn memory() -> u64 {
    crate::host::host().map_or(0, |h| h.memory())
}
/// The largest of [`SIZES`] that this card has room for.
fn largest() -> usize {
    if memory() >= AMPLE { 2 } else { 1 }
}
/// Which of [`SIZES`] a picture of so many pixels takes on a card with so much memory, or what to tell the player.
fn room(asked: u64, memory: u64) -> Result<usize, &'static str> {
    match level_for(asked) {
        None => Err("Picture too large: pick a lower DLSS mode or resolution"),
        Some(_) if asked > MODEST && memory < AMPLE => Err("Needs a card with 12 GB: pick a lower DLSS mode"),
        Some(level) => Ok(level),
    }
}
/// Our passes and their memory once more, for a larger picture. `hindered` keeps ours out of the frames until then.
fn enlarge(level: usize) -> Result<(), &'static str> {
    // (Asked for while the one that made it was just done.)
    if world().is_some_and(|w| w.level >= level) {
        return Ok(());
    }
    let start = std::time::Instant::now();
    // Now already: this takes longer than some wait, and the next start need not begin with too little again.
    remember();
    tracing::info!(level, pixels = SIZES[level], "PT full: a larger picture, passes and memory are made for it");
    // (To see what becomes of a refusal: a file of that name beside the folder `shaders`.)
    if dev() && folder().is_some_and(|f| f.join("refuse.txt").exists()) {
        return Err("Refused by refuse.txt: F4 twice to retry");
    }
    let passes = make_own(level).ok_or("A step was refused at this picture size: F4 twice to retry, or update the driver")?;
    on_roots(level);
    // The picture may be another by now. What it lacks then `cramped` asks for next; memory for nobody is not taken.
    if picture().and_then(level_for) != Some(level) {
        return Ok(());
    }
    let memory = World::new(level).ok_or("No video memory for this picture size: lower the DLSS mode, or F4 twice to retry")?;
    // (`prepare` may still be at the first ones: it leaves these. What is recorded between the two goes without
    // ours: `together`.)
    OWN.store(Box::into_raw(Box::new(passes)), Release);
    let old = WORLD.swap(Box::into_raw(Box::new(memory)), AcqRel);
    // (What still has to be waited for below is not what takes long.)
    *MAKING_SINCE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    remember();
    tracing::info!(level, pixels = SIZES[level], bytes = size_for(SIZES[level]), ms = start.elapsed().as_millis() as u64, "PT full: memory for a larger picture");
    if !old.is_null() {
        // The lists that were recorded with it still have to run. A list may wait for a shader, and the game behind its
        // menu: however long that takes.
        let then = crate::host::mark();
        while !crate::host::passed(then) {
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        tracing::info!(ms = start.elapsed().as_millis() as u64, "PT full: the smaller memory is free again");
        // SAFETY: it came from `Box::into_raw`, and nobody can get at it any more.
        drop(unsafe { Box::from_raw(old) });
    }
    Ok(())
}
/// Our own passes with the memory they are for.
fn together() -> Option<(&'static Own, &'static World)> {
    let (own, world) = (own()?, world()?);
    (own.level == world.level).then_some((own, world))
}
/// The next start begins with the memory that this picture needs.
fn remember() {
    if let Some(level) = picture().and_then(level_for) {
        remember_level(level);
    }
}
fn remember_level(level: usize) {
    static LAST: AtomicUsize = AtomicUsize::new(usize::MAX);
    let Some(folder) = folder() else { return };
    if LAST.swap(level, Relaxed) != level {
        let _ = std::fs::write(folder.join("size.txt"), level.to_string());
    }
}
fn remembered() -> usize {
    match folder().and_then(|f| std::fs::read_to_string(f.join("size.txt")).ok()) {
        Some(last) => first_level(Some(&last), largest()),
        None => crate::window::screen().map_or(0, |screen| first_guess(screen, memory())),
    }
}
/// The very first start knows no picture yet. On a wide screen (3440 x 1440) DLSS Quality takes the second of [`SIZES`]:
/// begun with the first, ours are all made twice, the second time while the player waits for them. Only on a card with
/// memory to spare: with a lower mode the first would have done until the next start.
fn first_guess(screen: [u32; 2], memory: u64) -> usize {
    let quality = screen.map(|n| (n * 2).div_ceil(3));
    usize::from(memory >= AMPLE && room(pixels(quality), memory) == Ok(1))
}
/// What to begin with, by what the last run left: another card may have been in this PC, or the file came from another PC.
fn first_level(last: Option<&str>, largest: usize) -> usize {
    last.and_then(|t| t.trim().parse().ok()).filter(|l| *l < SIZES.len()).unwrap_or(0).min(largest)
}

/// What the user can change while the game runs: `settings.txt`, and the menu (`window.rs`), which writes it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Control {
    on: bool,
    strength: f32,
    split: f32,
    bounces: u32,
    samples: u32,
    far: f32,
    clamp: f32,
    reach: f32,
    sun_reach: f32,
    sun: f32,
    lamps: bool,
    mirrors: bool,
    glow: bool,
    picks: u32,
    cut: u32,
    merge: f32,
    /// Every other pixel sends no new path while it still knows a way.
    half: bool,
    /// How far, by its distance, a pixel looks for plants in the picture.
    plants: f32,
    /// How much of the title's own measure of narrow places dims the light: on what the
    /// rays' scene has, and among plants, which it has not.
    deep: f32,
    green: f32,
    /// The same for what dull surfaces mirror.
    veil: f32,
    /// How near a lamp its housing does not shade it, and how near a plant its own do not.
    gap: f32,
    hedge: f32,
    /// Whose shade of trees: 0 the rays', 1 the title's for the far ones that are solid lumps in the rays' scene,
    /// 2 for all leaves. With [`Self::fine`] at 0, more bits say what else is the title's: 4 people, 8 what the
    /// rays' scene has not; 16 does without the search for such things in the picture.
    trees: u32,
    /// Whether the title's shadow of the sun counts beside the rays': at 0 it does not (but for hair, and the trees
    /// above); from 1 where it lets less than one part of this through, as before.
    fine: f32,
    /// How strong the light is that surfaces send into the haze.
    fog: f32,
    /// Whether light that bounces takes what the picture already has.
    reuse: bool,
    /// Whether it asks only the lamps near where it lands.
    grid: bool,
    /// For how many frames a pixel keeps to a way it found light along, 2 to
    /// this; 0 none.
    restir: u32,
    /// How many pixels around may lend a pixel their ways.
    share: u32,
    /// Whether light that bounces ends in the light cache, and how many of its
    /// cells get new light each frame, in thousands.
    cache: bool,
    cells: u32,
    /// The least radius of a lamp, for the edge of its shadows.
    least: f32,
    /// The reference: long paths, nothing kept or shared, summed up for as long
    /// as the camera rests.
    still: bool,
    /// The model of Ray Reconstruction (1 A to 6 F), 0 the usual one.
    rr: u32,
    /// How quickly it follows the light: 0 as it does by itself, to 1.
    quick: f32,
    /// How much of the surfaces' relief it is told of: all is right for a picture it
    /// makes larger; one that has every pixel already looks grainy with it.
    relief: f32,
    /// Whether rays go by what others found from the same place before.
    hints: bool,
    /// How much of the light that bounces outdoors counts, 1 as it is.
    outdoor: f32,
    /// How much light the shade outdoors gets, 1 as it is.
    shade: f32,
    /// How much narrower than they are mirrors spread, 0 as they are.
    sharp: f32,
    /// What glass in front of the picture mirrors: 0 the title's, 1 ours, 2 ours
    /// and the title's own left out.
    glass: u32,
    /// What water in front of the picture mirrors: 0 the title's, 1 ours, 2 ours
    /// with a ray for every other pixel, in turn.
    water: u32,
    /// How much more of it than the title has it, 1 as much (glass.hlsl, `watery`).
    wet: f32,
    /// The sun's glints on its waves, 1 as strong as they are, 0 none of ours.
    glints: f32,
    /// How dark the sun's shadows in it are, 1 as dark as they would be, 0 none.
    drown: f32,
    /// How much of what lies under the water is seen through it, by a ray of ours (0 to 1).
    see: f32,
    /// Paints the water by what became of its shadows (rr/convert.rs, `drown`).
    look: bool,
    /// Whether passes over the picture run only the groups that it has.
    fit: bool,
    /// Whether what surfaces mirror gets back, as their other light does, what the
    /// bound on rare bright finds takes away.
    gloss: bool,
    /// Whether [`Self::shade`] leaves out rooms with a window.
    rooms: bool,
    reload: u32,
}
impl Control {
    const START: Control = Control {
        on: true,
        strength: 1.0,
        split: 0.0,
        bounces: 6,
        samples: 1,
        far: 20000.0,
        clamp: 100.0,
        reach: 2000.0,
        sun_reach: 2000.0,
        sun: 1.0,
        lamps: true,
        mirrors: true,
        glow: true,
        picks: 1,
        cut: 3,
        merge: 0.5,
        half: false,
        plants: 1.0,
        deep: 0.0,
        green: 1.0,
        veil: 0.0,
        gap: 0.35,
        hedge: 0.5,
        trees: 1,
        fine: 0.0,
        fog: 1.0,
        reuse: false,
        grid: true,
        restir: 1,
        share: 2,
        cache: true,
        cells: 48,
        least: 0.004,
        still: false,
        rr: 0,
        quick: 0.5,
        relief: 1.0,
        hints: true,
        outdoor: 1.0,
        shade: 1.0,
        sharp: 1.0,
        glass: 1,
        water: 1,
        wet: 1.1,
        glints: 0.0,
        drown: 0.5,
        see: 0.22,
        look: false,
        fit: true,
        gloss: true,
        rooms: true,
        reload: 0,
    };
    fn read(&mut self, text: &str) {
        for (key, value) in text.split_whitespace().filter_map(|w| w.split_once('=')) {
            let Ok(v) = value.parse::<f32>() else { continue };
            match key {
                "on" => self.on = v != 0.0,
                "strength" => self.strength = v.clamp(0.0, 4.0),
                "split" => self.split = v.clamp(0.0, 1.0),
                "bounces" => self.bounces = (v as u32).clamp(1, 8),
                "samples" => self.samples = (v as u32).clamp(1, 16),
                "far" => self.far = v.clamp(10.0, 20000.0),
                "clamp" => self.clamp = v.max(0.1),
                "reach" => self.reach = v.clamp(1.0, 5000.0),
                "sun" => self.sun = v.clamp(0.0, 1.0),
                "lamps" => self.lamps = v != 0.0,
                "mirrors" => self.mirrors = v != 0.0,
                "glow" => self.glow = v != 0.0,
                "picks" => self.picks = (v as u32).clamp(1, 8),
                "cut" => self.cut = v as u32 & 31,
                "merge" => self.merge = v.clamp(0.0, 2.0),
                "half" => self.half = v != 0.0,
                "plants" => self.plants = v.clamp(0.0, 4.0),
                "deep" => self.deep = v.clamp(0.0, 4.0),
                "green" => self.green = v.clamp(0.0, 4.0),
                "veil" => self.veil = v.clamp(0.0, 4.0),
                "gap" => self.gap = v.clamp(0.0, 2.0),
                "hedge" => self.hedge = v.clamp(0.0, 4.0),
                "trees" => self.trees = (v as u32).min(63),
                "fine" => self.fine = v.clamp(0.0, 100.0),
                "fog" => self.fog = v.clamp(0.0, 8.0),
                "reuse" => self.reuse = v != 0.0,
                "grid" => self.grid = v != 0.0,
                "restir" => self.restir = (v as u32).min(5),
                "share" => self.share = (v as u32).min(4),
                "cache" => self.cache = v != 0.0,
                "cells" => self.cells = (v as u32).clamp(1, 128),
                "least" => self.least = v.clamp(0.0, 0.5),
                "still" => self.still = v != 0.0,
                "rr" => self.rr = (v as u32).min(15),
                "quick" => self.quick = v.clamp(0.0, 1.0),
                "relief" => self.relief = v.clamp(0.0, 1.0),
                "hints" => self.hints = v != 0.0,
                "outdoor" => self.outdoor = v.clamp(0.0, 2.5),
                "shade" => self.shade = v.clamp(0.0, 2.5),
                "sharp" => self.sharp = v.clamp(0.0, 1.0),
                "glass" => self.glass = (v as u32).min(2),
                "water" => self.water = (v as u32).min(2),
                "wet" => self.wet = v.clamp(0.0, 15.0),
                "glints" => self.glints = v.clamp(0.0, 15.0),
                "drown" => self.drown = v.clamp(0.0, 15.0),
                "see" => self.see = v.clamp(0.0, 1.0),
                "look" => self.look = v != 0.0,
                "fit" => self.fit = v != 0.0,
                "gloss" => self.gloss = v != 0.0,
                "rooms" => self.rooms = v != 0.0,
                "reload" => self.reload = v as u32,
                "sunreach" => self.sun_reach = v.clamp(1.0, 5000.0),
                _ => (),
            }
        }
    }
}
static CONTROL: Mutex<Control> = Mutex::new(Control::START);
/// What was set in the last run, before there is a picture: the menu already shows it and changes it.
pub fn last_time() {
    if let Some(text) = folder().and_then(|d| std::fs::read_to_string(d.join(crate::SETTINGS)).ok()) {
        CONTROL.lock().unwrap_or_else(|e| e.into_inner()).read(&text);
    }
}
/// F4 turns ours on and off, F2 shows both halves. VODKA has F5 to F11, Tequila F3 as well.
fn control(frame: u64) -> Control {
    static TEXT: Mutex<String> = Mutex::new(String::new());
    let mut c = CONTROL.lock().unwrap_or_else(|e| e.into_inner());
    if frame % 8 == 0
        && let Some(text) = folder().and_then(|d| std::fs::read_to_string(d.join(crate::SETTINGS)).ok())
    {
        let mut last = TEXT.lock().unwrap_or_else(|e| e.into_inner());
        if *last != text {
            c.read(&text);
            tracing::info!(control = ?*c, "PT full: settings");
            reload(c.reload);
            *last = text;
        }
    }
    *c
}

/// The title's near top level as the probe trace bound it: its address in the
/// title's memory, never the host's, which is looked up again for each list.
static SCENE: AtomicU64 = AtomicU64::new(0);
/// How many frames went through our passes.
static FRAMES: AtomicU64 = AtomicU64::new(0);
/// The second near top level: vehicles, plants, people, street furniture.
static SCENE1: AtomicU64 = AtomicU64::new(0);
static SCENES: AtomicU64 = AtomicU64::new(0);
pub(crate) const LAMP_SHADOWS: &str = "559d9f0184e15fe3";
/// The structure the title's own rays to the lamps look for shadows in: the
/// one with every near object, not its reduced one.
pub(crate) fn swap_scene(hash: &str, title: Option<u64>) -> Option<u64> {
    if hash != LAMP_SHADOWS || !enabled() {
        return title;
    }
    let near = SCENE1.load(Relaxed);
    let c = *CONTROL.lock().unwrap_or_else(|e| e.into_inner());
    // Where the paths have the lamps, the few the title keeps (those of
    // vehicles) are shaded as it means them to be. So are all of them while
    // nothing is ours: held back or still waiting, the picture is the title's.
    let whole = WHOLE.load(Relaxed);
    if c.on && c.lamps && near != 0 && whole != 0 && whole & 2 == 0 { Some(near) } else { title }
}
pub(crate) fn note_scene(hash: &str, view: u32, title: Option<u64>) {
    if enabled() && census() {
        note_order(|| format!("  scene {hash} view {view} at {:x}", title.unwrap_or(0)));
    }
    if view == 1 && enabled() && hash == PROBE_TRACE {
        SCENE1.store(title.unwrap_or(0), Relaxed);
    }
    if view == 0 && enabled() && hash == PROBE_TRACE && let Some(t) = title {
        SCENE.store(t, Relaxed);
        SCENES.fetch_add(1, Relaxed);
    }
}

/// With a folder `shaders` beside the settings the passes are taken from it, where it has them, and again
/// each time the setting `reload` changes.
fn dev() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| folder().is_some_and(|d| d.join("shaders").is_dir()))
}
fn code(name: &str, built: Built, level: usize) -> Cow<'static, [u8]> {
    // Whatever is being made got as far as this one.
    for since in [&FIRST_SINCE, &MAKING_SINCE] {
        if let Some(at) = since.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            *at = std::time::Instant::now();
        }
    }
    if dev()
        && level == 0
        && let Some(read) = folder().and_then(|d| std::fs::read(d.join("shaders").join(format!("{name}.dxil"))).ok())
    {
        tracing::info!(name, bytes = read.len(), "PT full: a pass from the folder");
        return Cow::Owned(read);
    }
    Cow::Borrowed(built[level])
}
/// How often `reload` has been done: `on_root` makes its passes anew.
static ROUND: AtomicU32 = AtomicU32::new(0);
fn reload(asked: u32) {
    static LAST: AtomicU32 = AtomicU32::new(0);
    if !dev() || LAST.swap(asked, Relaxed) == asked {
        return;
    }
    std::thread::spawn(move || {
        let Some(made) = make_own(level()) else { return };
        // The ones before stay: the card may still run them.
        OWN.store(Box::into_raw(Box::new(made)), Release);
        ROUND.fetch_add(1, Relaxed);
        tracing::info!(asked, "PT full: passes made anew");
    });
}

use crate::watch::compute;
/// Ours on the root signatures of the title's: for which of [`SIZES`], and the shader for all of them.
struct Put {
    root: ID3D12RootSignature,
    name: &'static str,
    level: usize,
    from: (&'static str, Built),
    state: Option<ID3D12PipelineState>,
}
static MADE: Mutex<Vec<Put>> = Mutex::new(Vec::new());
/// All of them once more for another size, before a picture needs them. They were made while that picture was recorded:
/// the first change to a larger one stood still until a driver that never saw them had all forty.
fn on_roots(level: usize) {
    let known = |made: &[Put], put: &Put| made.iter().any(|m| m.level == level && m.name == put.name && m.root.as_raw() == put.root.as_raw());
    let start = std::time::Instant::now();
    let todo: Vec<_> = {
        let made = MADE.lock().unwrap_or_else(|e| e.into_inner());
        made.iter().filter(|m| m.state.is_some() && m.level != level && !known(&made, m)).map(|m| (m.root.clone(), m.name, m.from)).collect()
    };
    let count = todo.len();
    for (root, name, from) in todo {
        let mut put = Put { root, name, level, from, state: None };
        // (With two sizes behind it each stands in the list twice.)
        if known(&MADE.lock().unwrap_or_else(|e| e.into_inner()), &put) {
            continue;
        }
        // (One that is refused is asked for again in the picture, which says why.)
        let Ok(state) = compute(&put.root, &code(from.0, from.1, level)) else { continue };
        put.state = Some(state);
        let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
        if !known(&made, &put) {
            made.push(put);
        }
    }
    tracing::info!(level, count, ms = start.elapsed().as_millis() as u64, "PT full: what the title's own passes take is ready for it");
}
/// Our pipeline on the root signature of one of the title's.
fn on_root(p: &HostPipeline, name: &'static str, code: Built, level: usize) -> Option<ID3D12PipelineState> {
    // Some 40 passes; the title may make a pipeline of its own again, on another
    // root signature, and ours follow.
    const MOST: usize = 512;
    static OF: AtomicU32 = AtomicU32::new(0);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let round = ROUND.load(Relaxed);
    if OF.swap(round, Relaxed) != round {
        // Never freed: the card may still run them.
        std::mem::forget(std::mem::take(&mut *made));
    }
    if let Some(m) = made.iter().find(|m| m.root.as_raw() == p.root.as_raw() && m.name == name && m.level == level) {
        return m.state.clone();
    }
    if made.len() >= MOST {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::warn!(name, "PT full: too many pipelines, the light is not complete"));
        return None;
    }
    let start = std::time::Instant::now();
    let (from, code) = p.stages[0].numbers.then(|| by_number(name)).flatten().unwrap_or((name, code));
    let read = self::code(from, code, level);
    let state = compute(&p.root, &read)
        .map_err(|e| {
            // Registers named here: the build does not hand them to this pass. None: the card's own reason.
            let lacking = crate::root::lacking(p.stages[0].params, &read);
            tracing::warn!(name, hash = %p.stages[0].shader.hash, %e, ?lacking, switched_off = ?crate::maps::switched_off(), "PT full: pipeline refused");
        })
        .ok();
    if state.is_some() {
        tracing::info!(name, hash = %p.stages[0].shader.hash, ms = start.elapsed().as_millis() as u64, "PT full: pipeline ready");
    }
    // (Without those only the play of waves on hulls is missing, or the lamps far off, or the shade of far trees.)
    if state.is_none() && name != "putWaves" && name != "farLamps" && sun_trace(&p.stages[0].shader.hash).is_none() {
        crate::maps::lacks(&p.stages[0].shader.hash);
    }
    made.push(Put { root: p.root.clone(), name, level, from: (from, code), state: state.clone() });
    state
}
/// Those that ask where a buffer of the title's begins in its view, as a build that finds views by number says it
/// (`starts.hlsli`).
fn by_number(name: &str) -> Option<(&'static str, Built)> {
    macro_rules! those {
        ($($name:literal)*) => { match name { $($name => Some((concat!($name, "N"), built!($name, "N"))),)* _ => None } };
    }
    those!("begin" "farLamps" "fogLight" "gbufferFullA" "gbufferFullB" "glassInputs" "glassInputsG" "lampsCopy" "lampsKnown" "lampsMask" "lampsTaken" "materials" "nightInputs" "noPanes" "noProbes" "noTiles" "records" "series" "sky" "skyFine" "sunInputs" "sunRecords" "waterBegin")
}
/// The small programs of `stages.hlsl`: they follow each other, and the card
/// itself says how many groups the next ones need.
struct Steps {
    tally: ID3D12PipelineState,
    tally_more: ID3D12PipelineState,
    tally_none: ID3D12PipelineState,
    hints: ID3D12PipelineState,
    cells_aim: ID3D12PipelineState,
    cells_settle: ID3D12PipelineState,
    aim: ID3D12PipelineState,
    shoot: ID3D12PipelineState,
    shade: ID3D12PipelineState,
    shade_heavy: ID3D12PipelineState,
    leaf_sun: ID3D12PipelineState,
    go_on: ID3D12PipelineState,
    settle: ID3D12PipelineState,
    choose: ID3D12PipelineState,
    look: ID3D12PipelineState,
    mix: ID3D12PipelineState,
    even_find: ID3D12PipelineState,
    even: ID3D12PipelineState,
    /// Five counts of groups, 16 bytes apart.
    orders: ID3D12Resource,
    indirect: ID3D12CommandSignature,
}
impl Steps {
    fn new(host: &crate::host::Host, root: &ID3D12RootSignature, level: usize, long: &dyn Fn(&'static str, Built) -> windows::core::Result<ID3D12PipelineState>) -> windows::core::Result<Steps> {
        let argument = D3D12_INDIRECT_ARGUMENT_DESC { Type: D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH, ..Default::default() };
        let desc = D3D12_COMMAND_SIGNATURE_DESC { ByteStride: 12, NumArgumentDescs: 1, pArgumentDescs: &argument, NodeMask: 0 };
        let mut indirect: Option<ID3D12CommandSignature> = None;
        // SAFETY: a description of one argument, no root arguments.
        unsafe { host.device.CreateCommandSignature(&desc, None::<&ID3D12RootSignature>, &mut indirect)? };
        Ok(Steps {
            tally: compute(root, &code("tally", built!("tally"), level))?,
            tally_more: compute(root, &code("tallyMore", built!("tallyMore"), level))?,
            tally_none: compute(root, &code("tallyNone", built!("tallyNone"), level))?,
            hints: compute(root, &code("hints", built!("hints"), level))?,
            cells_aim: compute(root, &code("cellsAim", built!("cellsAim"), level))?,
            cells_settle: long("cellsSettle", built!("cellsSettle"))?,
            aim: long("aim", built!("aim"))?,
            shoot: compute(root, &code("shoot", built!("shoot"), level))?,
            shade: compute(root, &code("shade", built!("shade"), level))?,
            shade_heavy: long("shadeHeavy", built!("shadeHeavy"))?,
            leaf_sun: compute(root, &code("leafSun", built!("leafSun"), level))?,
            go_on: long("goOn", built!("goOn"))?,
            settle: long("settle", built!("settle"))?,
            choose: long("choose", built!("choose"))?,
            look: compute(root, &code("look", built!("look"), level))?,
            mix: long("mix", built!("mix"))?,
            even_find: compute(root, &code("evenFind", built!("evenFind"), level))?,
            even: compute(root, &code("even", built!("even"), level))?,
            orders: host.uav_buffer(Pool::RayTracing, 256).ok_or_else(windows::core::Error::empty)?,
            indirect: indirect.ok_or_else(windows::core::Error::empty)?,
        })
    }
    /// What lies in the row of rays goes its way: what each meets, its colour,
    /// the sun behind leaves, and on from where nothing is known yet.
    /// `beside`: passes that run next to the first two, for those have no use for what these write.
    /// # Safety
    /// `list` is open with our root signature and its arguments set.
    unsafe fn rays(&self, l: &ID3D12GraphicsCommandList, mark: &dyn Fn(&'static str), names: [&'static str; 4], beside: [Option<Pass<'_>>; 2]) {
        // SAFETY: the caller's; the buffer of counts is ours alone, written by
        // the tallies and read by the card's own front end after them.
        unsafe {
            // (The tallies need no more than the counts' own change of state behind them. The first also empties the lists of
            // "shade" in our memory, and "shoot" reads none of that: what stands behind "shoot" does for it.)
            let count = |state: &ID3D12PipelineState| {
                l.SetPipelineState(state);
                l.Dispatch(1, 1, 1);
                turn(l, &self.orders, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT, false);
            };
            let start = |state: &ID3D12PipelineState, at: u64| {
                l.SetPipelineState(state);
                l.ExecuteIndirect(&self.indirect, 1, &self.orders, at, None, 0);
            };
            let wait = || l.ResourceBarrier(&[everything()]);
            let wait_and_back = || turn(l, &self.orders, D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, true);
            let next_to = |job: Option<Pass<'_>>| {
                if let Some((state, [x, y, z])) = job {
                    l.SetPipelineState(state);
                    l.Dispatch(x, y, z);
                }
            };
            let [first, second] = beside;
            l.SetComputeRootUnorderedAccessView(4, self.orders.GetGPUVirtualAddress());
            mark(names[0]);
            count(&self.tally);
            next_to(first);
            start(&self.shoot, 0);
            wait();
            mark(names[1]);
            next_to(second);
            start(&self.shade, 48);
            wait_and_back();
            count(&self.tally_more);
            start(&self.shade_heavy, 64);
            wait_and_back();
            mark(names[2]);
            count(&self.tally_more);
            start(&self.leaf_sun, 16);
            wait(); // (a ray may be in both lists, and both add to what it found)
            mark(names[3]);
            start(&self.go_on, 32);
            wait_and_back();
        }
    }
}
/// A pass of ours and its groups.
type Pass<'a> = (&'a ID3D12PipelineState, [u32; 3]);
/// `all`: and all that was written before is there for what comes after, in the same wait.
/// # Safety
/// `l` is open and `what` is in the state `from`.
unsafe fn turn(l: &ID3D12GraphicsCommandList, what: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES, all: bool) {
    let change = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: std::mem::ManuallyDrop::new(Some(what.clone())),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: from,
                StateAfter: to,
            }),
        },
    };
    let mut both = [change, everything()];
    // SAFETY: the caller's; the reference taken above is given back.
    unsafe {
        l.ResourceBarrier(if all { &both[..] } else { &both[..1] });
        std::mem::ManuallyDrop::drop(&mut (*both[0].Anonymous.Transition).pResource);
    }
}
struct Own {
    /// Which of [`SIZES`] they are for.
    level: usize,
    root: ID3D12RootSignature,
    settings: ID3D12PipelineState,
    far_keep: ID3D12PipelineState,
    far_age: ID3D12PipelineState,
    far_add: ID3D12PipelineState,
    /// On a root signature of its own (`lamps_drawn`). Without it only those lamps are missing.
    drawn: Option<(ID3D12RootSignature, ID3D12PipelineState)>,
    ready: ID3D12PipelineState,
    grid: ID3D12PipelineState,
    cells_find: ID3D12PipelineState,
    /// The reference's: see [`Own::reference`].
    paths: OnceLock<Option<ID3D12PipelineState>>,
    asked: std::sync::Once,
    steps: Steps,
    skin: ID3D12PipelineState,
    fog: ID3D12PipelineState,
    notes: ID3D12PipelineState,
    sun_trace: ID3D12PipelineState,
    sun_compose: ID3D12PipelineState,
    glass: Panes,
    water: Panes,
}
impl Own {
    /// Whether the pass of the reference is there. It is one of the longest and only the setting `still` has a use for it,
    /// so it is made when that first asks, beside the game; until then the light goes its usual way.
    fn reference(&'static self) -> bool {
        self.asked.call_once(|| {
            let make = move || {
                let made = compute(&self.root, &code("paths", built!("paths"), self.level));
                let _ = self.paths.set(made.inspect_err(|e| tracing::warn!(%e, "PT full: no reference")).ok());
            };
            let _ = std::thread::Builder::new().name("pt-reference".into()).spawn(make);
        });
        matches!(self.paths.get(), Some(Some(_)))
    }
}
/// The passes of `glass.hlsl`, with a count of groups of their own: the title may
/// run them beside others.
struct Panes {
    find: ID3D12PipelineState,
    tally: ID3D12PipelineState,
    trace: ID3D12PipelineState,
    mix: ID3D12PipelineState,
    orders: ID3D12Resource,
}
/// What `prepare` made, or what `reload` last did (`dev`).
static OWN: AtomicPtr<Own> = AtomicPtr::new(std::ptr::null_mut());
/// The first of them were refused (those for a larger picture: `FAILED`).
static REFUSED: AtomicBool = AtomicBool::new(false);
/// Our passes; none while they are being made: the title's own light stays until
/// they are all there.
fn own() -> Option<&'static Own> {
    prepare();
    // SAFETY: made whole by `prepare` or `reload`, and never freed.
    unsafe { OWN.load(Acquire).as_ref() }
}
/// Makes our passes beside the game, from its start on. The first time a driver
/// sees them it needs half a minute and more for them, and the title closes
/// itself when one frame lasts that long.
pub(crate) fn prepare() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if enabled() {
        ONCE.call_once(make_first);
    }
}
fn make_first() {
    let make = || {
        let start = std::time::Instant::now();
        *FIRST_SINCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(start);
        let Some(made) = make_own(level()) else {
            REFUSED.store(true, Relaxed);
            return;
        };
        let made = Box::into_raw(Box::new(made));
        // (Those of `reload` and `enlarge` are newer. Either stays: nothing here is freed.)
        let _ = OWN.compare_exchange(std::ptr::null_mut(), made, Release, Relaxed);
        tracing::info!(ms = start.elapsed().as_millis() as u64, "PT full: passes ready");
    };
    if let Err(e) = std::thread::Builder::new().name("pt-prepare".into()).spawn(make) {
        REFUSED.store(true, Relaxed);
        tracing::warn!(%e, "PT full: own pipelines refused");
    }
}
/// So many of our passes are made at a time. The host makes its own beside them, and each takes its share of memory.
const HANDS: usize = 3;
fn make_own(level: usize) -> Option<Own> {
    let make = || -> windows::core::Result<Own> {
        let host = crate::host::host().ok_or_else(windows::core::Error::empty)?;
        let device = &host.device;
        let paths = &code("paths", built!("paths"), level);
        // SAFETY: the container holds the root signature it was compiled with.
        let root: ID3D12RootSignature = {
            let _ours = crate::list::Ours::begin();
            unsafe { device.CreateRootSignature(0, paths)? }
        };
        // These are nearly all of the minute and more that they take in a driver that never saw them: side by side, the
        // longest first. (The samplers are numbered by the root signatures, which still come one after another.)
        let all: [(&'static str, Built); 11] = [
            ("waterTrace", built!("waterTrace")),
            ("glassTrace", built!("glassTrace")),
            ("shadeHeavy", built!("shadeHeavy")),
            ("goOn", built!("goOn")),
            ("fog", built!("fog")),
            ("mix", built!("mix")),
            ("choose", built!("choose")),
            ("settle", built!("settle")),
            ("aim", built!("aim")),
            ("sunTrace", built!("sunTrace")),
            ("cellsSettle", built!("cellsSettle")),
        ];
        let next = AtomicUsize::new(0);
        let hand = || {
            let mut made = Vec::new();
            while let Some(&(name, built)) = all.get(next.fetch_add(1, Relaxed)) {
                made.push((name, compute(&root, &code(name, built, level))));
            }
            made
        };
        let made = std::thread::scope(|s| {
            let others: Vec<_> = (1..HANDS).filter_map(|_| std::thread::Builder::new().name("pt-prepare".into()).spawn_scoped(s, &hand).ok()).collect();
            let mut made = hand();
            for other in others {
                made.extend(other.join().unwrap_or_default());
            }
            made
        });
        let long = |name: &'static str, built: Built| match made.iter().find(|(of, _)| *of == name) {
            Some((_, state)) => state.clone(),
            None => compute(&root, &code(name, built, level)),
        };
        Ok(Own {
            level,
            settings: compute(&root, &code("settings", built!("settings"), level))?,
            far_keep: compute(&root, &code("farKeep", built!("farKeep"), level))?,
            far_age: compute(&root, &code("farAge", built!("farAge"), level))?,
            far_add: compute(&root, &code("farAdd", built!("farAdd"), level))?,
            drawn: {
                let code = &code("lampsDrawn", built!("lampsDrawn"), level);
                let _ours = crate::list::Ours::begin();
                // SAFETY: as above.
                let made = unsafe { device.CreateRootSignature::<ID3D12RootSignature>(0, code) }.and_then(|root| compute(&root, code).map(|state| (root, state)));
                made.map_err(|e| tracing::warn!(%e, "PT full: the lamps that are drawn are left out")).ok()
            },
            ready: compute(&root, &code("ready", built!("ready"), level))?,
            grid: compute(&root, &code("grid", built!("grid"), level))?,
            cells_find: compute(&root, &code("cellsFind", built!("cellsFind"), level))?,
            paths: OnceLock::new(),
            asked: std::sync::Once::new(),
            steps: Steps::new(host, &root, level, &long)?,
            skin: compute(&root, &code("skin", built!("skin"), level))?,
            fog: long("fog", built!("fog"))?,
            notes: compute(&root, &code("notes", built!("notes"), level))?,
            sun_trace: long("sunTrace", built!("sunTrace"))?,
            sun_compose: compute(&root, &code("sunCompose", built!("sunCompose"), level))?,
            glass: Panes {
                find: compute(&root, &code("glassFind", built!("glassFind"), level))?,
                tally: compute(&root, &code("glassTally", built!("glassTally"), level))?,
                trace: long("glassTrace", built!("glassTrace"))?,
                mix: compute(&root, &code("glassMix", built!("glassMix"), level))?,
                orders: host.uav_buffer(Pool::RayTracing, 256).ok_or_else(windows::core::Error::empty)?,
            },
            water: Panes {
                find: compute(&root, &code("waterFind", built!("waterFind"), level))?,
                tally: compute(&root, &code("waterTally", built!("waterTally"), level))?,
                trace: long("waterTrace", built!("waterTrace"))?,
                mix: compute(&root, &code("waterMix", built!("waterMix"), level))?,
                orders: host.uav_buffer(Pool::RayTracing, 256).ok_or_else(windows::core::Error::empty)?,
            },
            root,
        })
    };
    make().map_err(|e| tracing::warn!(%e, "PT full: own pipelines refused")).ok()
}

/// Before the title draws lamps: takes them down for our rays (`OFF_FAR`).
pub(crate) fn lamps_drawn(list: &crate::list::List, given: &crate::drawn::Given) {
    if !enabled() || WHOLE.load(Relaxed) & 2 == 0 {
        return;
    }
    let Some(w) = world() else { return };
    let Some((root, state)) = own().filter(|own| own.level == w.level).and_then(|own| own.drawn.as_ref()) else { return };
    list.leaves();
    let l = &list.list;
    // SAFETY: an open list that draws; what is bound is what the host set for the draw itself. The list has its
    // own again when `list` goes. (What these write is read behind barriers that others put down.)
    unsafe {
        l.SetComputeRootSignature(root);
        l.SetPipelineState(state);
        l.SetComputeRoot32BitConstants(0, given.words.len() as u32, given.words.as_ptr().cast(), 0);
        l.SetComputeRootShaderResourceView(1, given.first);
        l.SetComputeRootShaderResourceView(2, given.count);
        l.SetComputeRootDescriptorTable(3, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: given.table });
        l.SetComputeRootUnorderedAccessView(4, w.buffer.GetGPUVirtualAddress());
        l.SetComputeRootDescriptorTable(5, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: given.table });
        l.Dispatch(given.words[0].div_ceil(64), 1, 1);
    }
}

fn everything() -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }),
        },
    }
}
fn barrier(list: &HostList) {
    // SAFETY: a global UAV barrier on an open list.
    unsafe { list.list.ResourceBarrier(&[everything()]) }
}

/// With a folder `order` beside the settings: the title's passes of two whole frames, by list, now and
/// then, in `order-<frame>.txt` there.
static CENSUS: Mutex<Option<Vec<String>>> = Mutex::new(None);
fn census() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| folder().is_some_and(|d| d.join("order").is_dir()))
}
fn note_order(line: impl FnOnce() -> String) {
    if let Some(lines) = CENSUS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        lines.push(line());
    }
}
/// A dispatch that none of ours was asked about: which program it runs, and why it was passed over.
pub(crate) fn note_other(list: u64, of: impl FnOnce() -> (Option<u64>, Option<&'static str>, bool)) {
    if census() {
        note_order(|| {
            let (program, pass, whole) = of();
            format!("{list}   other {:016x} {} {}", program.unwrap_or(0), pass.unwrap_or("-"), if whole { "" } else { "lost" })
        });
    }
}
fn census_frame(frame: u64) {
    let mut c = CENSUS.lock().unwrap_or_else(|e| e.into_inner());
    match frame % 600 {
        300 => *c = Some(Vec::new()),
        302 => {
            if let (Some(lines), Some(dir)) = (c.take(), folder()) {
                let _ = std::fs::write(dir.join("order").join(format!("order-{frame}.txt")), lines.join("\n"));
            }
        }
        _ => (),
    }
}

/// Where an indirect dispatch's group counts lie: one after another for the
/// title's materials.
pub(crate) fn note_arguments(line: impl FnOnce() -> String) {
    if enabled() && census() {
        note_order(line);
    }
}
/// Before a dispatch of the title's, all of whose arguments are set. True if
/// the list's compute root signature is another afterwards.
/// `size`: of the picture, as the denoiser was last given it.
pub(crate) fn before(list: &HostList, p: &HostPipeline, size: Option<[u32; 2]>, shifts: impl FnOnce() -> Option<u64>) -> bool {
    if !p.compute || !enabled() {
        return false;
    }
    let Some(s) = p.stages.first() else { return false };
    let hash = s.shader.hash.as_str();
    if census() {
        note_order(|| format!("{} {hash}{}", list.id(), if list.compute { " compute" } else { "" }));
    }
    if matches!(hash, GATHER_A | GATHER_B) {
        GATHERED.store(crate::ngx::clock(), Relaxed);
    }
    if matches!(hash, RAW_GLEAM | RAW_PANES | RAW_WATERS) {
        RAW_LAST.store(FRAMES.load(Relaxed) + 1, Relaxed);
    }
    let Some(param) = s.pt_world else { return false };
    let Some(w) = world() else { return false };
    let run = |jobs: &[(&'static str, Built, [u32; 3])]| -> bool {
        let mut ready = Vec::with_capacity(jobs.len());
        for &(name, code, groups) in jobs {
            let Some(state) = on_root(p, name, code, w.level) else { return false };
            ready.push((name, state, groups));
        }
        list.flush_pending_barriers();
        list.takes(p, param, &w.buffer);
        for (name, state, [x, y, z]) in &ready {
            barrier(list);
            crate::clock::mark(&list.list, name);
            // SAFETY: the pipelines are made for the bound root signature and
            // read what the title's own dispatch reads.
            unsafe {
                list.list.SetPipelineState(state);
                list.list.Dispatch(*x, *y, *z);
            }
        }
        barrier(list);
        crate::clock::stop(&list.list);
        true
    };
    match hash {
        PROBE_TRACE => {
            run(&[("records", built!("records"), [1, 1, 1])]);
            false
        }
        LIGHTS => {
            static LAST: AtomicU64 = AtomicU64::new(0);
            if LAST.swap(list.id(), Relaxed) != list.id() {
                run(&[
                    ("lampsBegin", built!("lampsBegin"), [1, 1, 1]),
                    ("lampsMask", built!("lampsMask"), [64, 1, 1]),
                    ("lampsCopy", built!("lampsCopy"), [4, 1, 1]),
                    ("sky", built!("sky"), [4, 4, 1]),
                    ("clouds", built!("clouds"), [32, 32, 1]),
                    ("skyFine", built!("skyFine"), [32, 32, 1]),
                ]);
            }
            false
        }
        SUN_RECORDS => {
            run(&[("sunRecords", built!("sunRecords"), [1, 1, 1])]);
            false
        }
        // (Several in a frame, each for a kind of tiles: the first says it.)
        _ if sun_trace(hash).is_some() => {
            static LAST: AtomicU64 = AtomicU64::new(0);
            if LAST.swap(list.id(), Relaxed) != list.id() {
                run(&[("sunRecords", built!("sunRecords"), [1, 1, 1])]);
            }
            false
        }
        // Each time: the tables may move from frame to frame.
        MATERIALS => {
            run(&[("materials", built!("materials"), [1, 1, 1])]);
            false
        }
        SERIES => {
            run(&[("series", built!("series"), [1, 1, 1])]);
            false
        }
        LAMP_SHADOWS => {
            run(&[("nightInputs", built!("nightInputs"), [1, 1, 1])]);
            false
        }
        LAMP_TILES | GLEAM_FILTER | GLEAM_BLUR | CONES | PROBES | TILES | HAZE | MATTER | MOTION => false,
        PANE_TILES | RAW_GLEAM | SEAS | SEAS_SCREEN => false,
        PANES | RAW_PANES => {
            PANES_DONE.store(0, Relaxed);
            if WHOLE.load(Relaxed) & 4 == 0 || GLASS.load(Relaxed) == 0 {
                return false;
            }
            let Some(shifts) = shifts() else { return false };
            let (x, y) = steady();
            let inputs: (_, Built) = if p.stages[0].sizes { ("glassInputs", built!("glassInputs")) } else { ("glassInputsG", built!("glassInputsG")) };
            run(&[(inputs.0, inputs.1, [x, y, 1])]) && panes(list, shifts, 0, (x, y))
        }
        WATERS | RAW_WATERS => {
            WATERS_DONE.store(0, Relaxed);
            let how = WATER.load(Relaxed);
            if WHOLE.load(Relaxed) & 4 == 0 || how == 0 {
                return false;
            }
            let Some(shifts) = shifts() else { return false };
            let (x, y) = steady();
            let inputs: (_, Built) = if hash == WATERS { ("waterInputs", built!("waterInputs")) } else { ("waterInputsR", built!("waterInputsR")) };
            run(&[("waterBegin", built!("waterBegin"), [1, 1, 1]), (inputs.0, inputs.1, [x, y, 1])]) && panes(list, shifts, how, (x, y))
        }
        SUN_FIRST => sun(list, shifts, run),
        GATHER_A | GATHER_B => gather(list, p, w, size, shifts, run),
        _ => false,
    }
}

/// What every pass of ours on its own root signature binds.
fn own_root(list: &HostList, own: &Own, w: &ID3D12Resource, at: [u64; 5], shifts: u64, words: &[u32; 16]) {
    let [scene, instances, scene1, instances1, pool] = at;
    let l = &list.list;
    list.leaves();
    // SAFETY: the title's view heap is bound; our root signature indexes it as
    // the title's own ray tracing passes do. All buffers outlive the list.
    unsafe {
        l.SetComputeRootSignature(&own.root);
        l.SetComputeRootUnorderedAccessView(1, w.GetGPUVirtualAddress());
        l.SetComputeRootUnorderedAccessView(2, instances);
        l.SetComputeRootUnorderedAccessView(3, pool);
        l.SetComputeRootUnorderedAccessView(4, w.GetGPUVirtualAddress());
        l.SetComputeRootShaderResourceView(5, scene);
        l.SetComputeRootShaderResourceView(6, shifts);
        l.SetComputeRootShaderResourceView(7, scene1);
        l.SetComputeRootUnorderedAccessView(8, instances1);
        l.SetComputeRoot32BitConstants(0, 16, words.as_ptr().cast(), 0);
    }
}
/// The near top levels as this list may read them.
fn scenes(list: &HostList) -> Option<([u64; 5], bool)> {
    let title = SCENE.load(Relaxed);
    if title == 0 {
        return None;
    }
    let (scene, instances) = crate::rt::structure(list, Some(title), PROBE_TRACE, 0)?;
    let title1 = SCENE1.load(Relaxed);
    let near = if title1 == 0 { None } else { crate::rt::structure(list, Some(title1), PROBE_TRACE, 1) };
    let (scene1, instances1) = near.unwrap_or((scene, instances));
    Some(([scene, instances, scene1, instances1, crate::rt::pool()?], near.is_some()))
}
fn sun_words(c: &Control, second: bool, (x, y): (u32, u32)) -> [u32; 16] {
    let mut words = [0u32; 16];
    words[0] = c.fine.to_bits();
    words[1] = c.trees;
    words[4] = if c.on { c.sun } else { 0.0 }.to_bits();
    words[5] = c.split.to_bits();
    words[7] = u32::from(second);
    // The wind in the leaves goes by the clock, not by the frames.
    static START: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
    words[8] = ((START.elapsed().as_secs_f64() % 3600.0) as f32).to_bits();
    words[13] = c.sun_reach.to_bits();
    // Its size it reads on the card: if these do not cover it, it does nothing.
    words[15] = x | y << 16;
    words
}
/// The last list whose title shadow passes ours is laid over.
static SUN_LIST: AtomicU64 = AtomicU64::new(0);
static SHIFTS: AtomicU64 = AtomicU64::new(0);
/// Before the first of the title's shadow mask passes: what they read.
fn sun(
    list: &HostList,
    shifts: impl FnOnce() -> Option<u64>,
    run: impl Fn(&[(&'static str, Built, [u32; 3])]) -> bool,
) -> bool {
    SUN_LIST.store(0, Relaxed);
    let c = *CONTROL.lock().unwrap_or_else(|e| e.into_inner());
    if WHOLE.load(Relaxed) == 0 || !c.on {
        return false;
    }
    let Some(shifts) = shifts() else { return false };
    if run(&[("sunInputs", built!("sunInputs"), [1, 1, 1])]) {
        SHIFTS.store(shifts, Relaxed);
        SUN_LIST.store(list.id(), Relaxed);
    }
    false
}
/// After the last of them: a ray to the sun where they found it lit, one to
/// what is near for each pixel, and ours over the title's.
fn sun_over(list: &HostList) -> bool {
    if SUN_LIST.swap(0, Relaxed) != list.id() {
        return false;
    }
    let c = *CONTROL.lock().unwrap_or_else(|e| e.into_inner());
    let (Some((own, w)), Some((at, second))) = (together(), scenes(list)) else { return false };
    list.note_gpu_work();
    barrier(list);
    let (x, y) = steady();
    own_root(list, own, &w.buffer, at, SHIFTS.load(Relaxed), &sun_words(&c, second, (x, y)));
    let l = &list.list;
    // SAFETY: as in `own_root`; the depth, the normals and the mask are what
    // the title's dispatches before this used, in this list.
    unsafe {
        crate::clock::mark(l, "sunTrace");
        l.SetPipelineState(&own.sun_trace);
        l.Dispatch(x, y, 1);
        l.ResourceBarrier(&[everything()]);
        // (With the game's shadows alone the first only takes down where they are.)
        if c.sun > 0.0 {
            crate::clock::mark(l, "sunCompose");
            l.SetPipelineState(&own.sun_compose);
            l.Dispatch(x, y, 1);
            l.ResourceBarrier(&[everything()]);
        }
        crate::clock::stop(l);
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| tracing::info!(second, "PT full: first sun pass"));
    true
}

/// The lists ours of the glass and of the water were last recorded in.
static PANES_DONE: AtomicU64 = AtomicU64::new(0);
static WATERS_DONE: AtomicU64 = AtomicU64::new(0);
/// What windows and windscreens mirror (`glass.hlsl`); `glassPut` brings it into
/// the title's picture of it after the title's own pass. True if the list's compute root signature is another afterwards.
/// `water`: 0 for the glass, else as [`WATER`] has it.
fn panes(list: &HostList, shifts: u64, water: u32, groups: (u32, u32)) -> bool {
    let c = *CONTROL.lock().unwrap_or_else(|e| e.into_inner());
    let (Some((own, w)), Some((at, near))) = (together(), scenes(list)) else { return false };
    let mut words = words(&c, WHOLE.load(Relaxed), CUT.load(Relaxed), near);
    words[14] |= EARLY;
    if water != 0 {
        words[1] = water;
    }
    list.note_gpu_work();
    own_root(list, own, &w.buffer, at, shifts, &words);
    // SAFETY: as in `own_root`.
    unsafe { pane_passes(&list.list, own, if water != 0 { &own.water } else { &own.glass }, water != 0, &words, groups) };
    static ONCE: std::sync::Once = std::sync::Once::new();
    static WET: std::sync::Once = std::sync::Once::new();
    if water != 0 {
        WET.call_once(|| tracing::info!(near, water = water & 3, "PT full: first water"));
        WATERS_DONE.store(list.id(), Relaxed);
    } else {
        ONCE.call_once(|| tracing::info!(near, "PT full: first glass"));
        PANES_DONE.store(list.id(), Relaxed);
    }
    true
}
/// # Safety
/// `l` is open with our root signature and its arguments set (`own_root`), and
/// `glassInputs` has run.
unsafe fn pane_passes(l: &ID3D12GraphicsCommandList, own: &Own, g: &Panes, wet: bool, words: &[u32; 16], (x, y): (u32, u32)) {
    // SAFETY: the caller's; the counts are written by the tally alone and read
    // by the card's front end after it.
    unsafe {
        let go = |state: &ID3D12PipelineState, x: u32, y: u32| {
            l.SetPipelineState(state);
            l.Dispatch(x, y, 1);
            l.ResourceBarrier(&[everything()]);
        };
        let mark = |dry: &'static str, water: &'static str| crate::clock::mark(l, if wet { water } else { dry });
        l.SetComputeRootUnorderedAccessView(4, g.orders.GetGPUVirtualAddress());
        // (Where the panes are is looked for beside what gets the lamps ready: neither reads what the other writes.)
        mark("glass find", "water find");
        l.SetPipelineState(&g.find);
        l.Dispatch(x, y, 1);
        go(&own.far_keep, 512, 1);
        mark("glass ready", "water ready");
        l.SetPipelineState(&g.tally);
        l.Dispatch(1, 1, 1);
        go(&own.far_age, 8, 1);
        go(&own.far_add, 8, 1);
        go(&own.ready, 1, 1);
        if words[14] & GRID != 0 {
            go(&own.grid, 48 / 8, 48 * 12 / 8);
        }
        turn(l, &g.orders, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT, false);
        // (water: not every pixel has a ray, but each is mixed)
        for (state, at, dry, water) in [(&g.trace, 0, "glass trace", "water trace"), (&g.mix, if wet { 16 } else { 0 }, "glass mix", "water mix")] {
            mark(dry, water);
            l.SetPipelineState(state);
            l.ExecuteIndirect(&own.steps.indirect, 1, &g.orders, at, None, 0);
            l.ResourceBarrier(&[everything()]);
        }
        turn(l, &g.orders, D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, false);
        crate::clock::stop(l);
    }
}

/// The frame goes without ours for want of something. Said once for each, so that a player's log tells why.
/// None of the title's own light is taken out of it then: it did stay out, and that frame was dark.
#[cold]
fn lacking(what: &'static str) -> bool {
    WHOLE.store(0, Relaxed);
    CUT.store(0, Relaxed);
    static SAID: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if !said.contains(&what) {
        said.push(what);
        tracing::info!(what, "PT full: a frame without ours, for want of");
    }
    false
}
fn gather(
    list: &HostList,
    p: &HostPipeline,
    w: &World,
    size: Option<[u32; 2]>,
    shifts: impl FnOnce() -> Option<u64>,
    run: impl Fn(&[(&'static str, Built, [u32; 3])]) -> bool,
) -> bool {
    // Once per frame, before its first gather: both are in one list. (Lists
    // are recorded side by side: no count of frames holds here.)
    static DONE: AtomicU64 = AtomicU64::new(0);
    if SCENES.load(Relaxed) == 0 || DONE.swap(list.id(), Relaxed) == list.id() {
        return false;
    }
    let frame = FRAMES.fetch_add(1, Relaxed);
    let c = control(frame);
    if census() {
        census_frame(frame);
    }
    let Some(own) = own().filter(|own| own.level == w.level) else {
        if OWN.load(Relaxed).is_null() {
            first_since();
        }
        return lacking("its own passes, for this memory");
    };
    let c = Control { still: c.still && own.reference(), ..c };
    let (Some(shifts), Some(host)) = (shifts(), crate::host::host()) else { return lacking("the shifts of the title's views") };
    let Some((at, near)) = self::scenes(list) else { return lacking("the title's top level") };
    let second = p.stages[0].shader.hash == GATHER_B;
    let placed = NO_PLACE.load(Relaxed) < PLACE_WAIT;
    let whole = if placed { whole(&c) } else { whole(&c) & !4 };
    if WHOLE.swap(whole, Relaxed) != whole {
        tracing::info!(whole, placed, "PT full: way");
    }
    let cut = cut(&c, whole);
    if CUT.swap(cut, Relaxed) != cut {
        tracing::info!(cut, "PT full: left out");
    }
    // Beside the title's own picture its own rays are needed.
    GLASS.store(if c.glass == 2 && (c.split > 0.0 || c.strength != 1.0) { 1 } else { c.glass }, Relaxed);
    let sixteenths = |v: f32| ((v * 16.0).round() as u32).min(255);
    WATER.store(if c.water == 0 { 0 } else { c.water | ((c.see * 63.0).round() as u32).min(63) << 2 | sixteenths(c.wet) << 8 | sixteenths(c.glints) << 16 | sixteenths(c.drown) << 24 }, Relaxed);
    if whole == 0 {
        FOG.store(false, Relaxed);
        return false;
    }
    let (x, y) = covered(size, c.fit);
    let (name, every): (&str, Built) = if second {
        ("gbufferFullB", built!("gbufferFullB"))
    } else {
        ("gbufferFullA", built!("gbufferFullA"))
    };
    if !run(&[(name, every, [x, y, 1])]) {
        return false;
    }
    if whole & 2 != 0 && !run(&[("lampsSame", built!("lampsSame"), [4, 1, 1])]) {
        return false;
    }
    if !run(&[("begin", built!("begin"), [1, 1, 1])]) {
        return false;
    }
    if whole & 4 != 0 {
        // Without it car paint has no varnish: no reason to stop.
        if second {
            run(&[("paintB", built!("paintB"), [x, y, 1])]);
        } else {
            run(&[("paintA", built!("paintA"), [x, y, 1])]);
        }
    }
    let haze = c.fog > 0.0 && c.split == 0.0;
    FOG.store(haze, Relaxed);
    if frame == 0 {
        tracing::info!(second, "PT full: first frame");
    }
    let shot = notes(frame, host);
    let words = words(&c, whole, cut, near);
    list.note_gpu_work();
    let l = &list.list;
    own_root(list, own, &w.buffer, at, shifts, &words);
    // SAFETY: as in `own_root`.
    unsafe {
        passes(l, own, &words, (x, y), haze.then_some(c.fog), &|name| crate::clock::mark(l, name));
        crate::clock::stop(l);
        if let Some(shot) = shot {
            l.SetComputeRootUnorderedAccessView(4, shot.buffer.GetGPUVirtualAddress());
            l.SetPipelineState(&own.notes);
            l.Dispatch(1 + (shot.size - DUMP) as u32 / 4096, 1, 1);
            l.ResourceBarrier(&[everything()]);
            list.hold(Box::new(Export(shot)));
        }
    }
    true
}

/// All the light of a frame, from what the picture shows to what lies in the
/// private buffer for the title's own passes to take.
/// # Safety
/// `l` is open with our root signature and its arguments set (`own_root`).
unsafe fn passes(l: &ID3D12GraphicsCommandList, own: &Own, words: &[u32; 16], (w, h): (u32, u32), haze: Option<f32>, mark: &dyn Fn(&'static str)) {
    // SAFETY: the caller's.
    unsafe {
        let go = |state: &ID3D12PipelineState, x: u32, y: u32, z: u32| {
            l.SetPipelineState(state);
            l.Dispatch(x, y, z);
            l.ResourceBarrier(&[everything()]);
        };
        // Next to the one after it, which neither reads what it writes nor writes what it reads.
        let beside = |(state, [x, y, z]): Pass<'_>| {
            l.SetPipelineState(state);
            l.Dispatch(x, y, z);
        };
        // The lamps are got ready by a few groups that take their time, one of them alone for its rays, and the card stood
        // empty meanwhile. All that wants none of them runs beside that: the hints, and what the light cache asks for up to
        // where its rays end. Their colours want the lamps themselves, but not which of them reach where ("grid"): only
        // those that go on do.
        let s = &own.steps;
        let cache = words[14] & CACHE != 0;
        let grid: Option<Pass<'_>> = (words[14] & GRID != 0).then_some((&own.grid, [48 / 8, 48 * 12 / 8, 1]));
        mark("PT ready");
        go(&own.settings, 1, 1, 1);
        if words[14] & HINTED != 0 {
            beside((&s.hints, [256, (HINTS / 256) as u32, 1]));
        }
        go(&own.far_keep, 512, 1, 1);
        if cache {
            beside((&own.cells_find, [(CELLS / 64) as u32, 1, 1]));
        }
        go(&own.far_age, 8, 1, 1);
        if cache {
            beside((&s.cells_aim, [64, (CELLS_LIT / 64 / 64) as u32, 1]));
        }
        go(&own.far_add, 8, 1, 1);
        if cache {
            s.rays(l, mark, ["PT ready, cells shoot", "PT grid, cells shade", "PT cells leaf sun", "PT cells go on"], [Some((&own.ready, [1, 1, 1])), grid]);
            mark("PT cells settle");
            beside((&s.cells_settle, [64, (CELLS_LIT / 64 / 64) as u32, 1]));
            go(&s.tally_none, 1, 1, 1);
        } else {
            go(&own.ready, 1, 1, 1);
            if let Some((state, [x, y, z])) = grid {
                mark("PT lamp grid");
                go(state, x, y, z);
            }
        }
        if let (true, Some(Some(paths))) = (words[14] & REFERENCE != 0, own.paths.get()) {
            mark("PT paths");
            go(paths, w, h, 1);
        } else {
            mark("PT aim");
            go(&s.aim, w, h, 1);
            for part in 0..RAYS as u32 {
                l.SetComputeRoot32BitConstants(0, 1, [words[6] | part << 24].as_ptr().cast(), 6);
                s.rays(l, mark, ["PT shoot", "PT shade", "PT leaf sun", "PT go on"], [None, None]);
            }
            l.SetComputeRoot32BitConstants(0, 1, [words[6]].as_ptr().cast(), 6);
            mark("PT settle");
            go(&s.settle, w, h, 1);
        }
        mark("PT choose");
        go(&s.choose, w, h, 1);
        mark("PT look");
        go(&s.look, w, h, 1);
        // The haze has nothing to do with the picture: it runs beside "mix".
        if let Some(haze) = haze {
            mark("PT haze and mix");
            l.SetComputeRoot32BitConstants(0, 1, [words[0].min(2)].as_ptr().cast(), 0);
            l.SetComputeRoot32BitConstants(0, 1, [haze.to_bits()].as_ptr().cast(), 11);
            l.SetPipelineState(&own.fog);
            l.Dispatch(16, 9, 6);
            l.SetComputeRoot32BitConstants(0, 1, [words[0]].as_ptr().cast(), 0);
            l.SetComputeRoot32BitConstants(0, 1, [words[11]].as_ptr().cast(), 11);
        } else {
            mark("PT mix");
        }
        go(&s.mix, w, h, 1);
        if words[14] & REFERENCE == 0 {
            mark("PT even");
            go(&s.even_find, w, h, 1);
            go(&s.even, w, h, 1);
        }
        mark("PT skin");
        go(&own.skin, w, h, 1);
    }
}

/// Switches of `tune` (`trace.hlsl`).
const CACHE: u32 = 0x200;
const REFERENCE: u32 = 0x400;
const PICTURE: u32 = 0x800;
const HALF: u32 = 0x1000;
const GRID: u32 = 0x2000;
const HINTED: u32 = 0x4000;
const GLOSS: u32 = 8;
const ROOMS: u32 = 16;
const EARLY: u32 = 0x8000;
/// The settings as the passes of ours read them.
fn words(c: &Control, whole: u32, cut: u32, near: bool) -> [u32; 16] {
    let part = |v: f32, bit: u32| ((v * 100.0).round() as u32).min(1023) << bit;
    let grid = if c.grid && c.lamps { GRID } else { 0 };
    let tune = if c.still {
        REFERENCE | grid
    } else {
        c.restir.min(5) | c.share.min(4) << 6 | grid
            | if c.cache { CACHE } else { 0 }
            | if c.reuse { PICTURE } else { 0 }
            | if c.half { HALF } else { 0 }
            | if c.hints { HINTED } else { 0 }
            | if c.gloss { GLOSS } else { 0 }
            | if c.rooms { ROOMS } else { 0 }
    };
    [
        if c.still { 8 } else { c.bounces },
        c.samples,
        c.plants.to_bits(),
        part(c.deep, 0) | part(c.green, 10) | part(c.veil, 20),
        c.strength.to_bits(),
        c.split.to_bits(),
        whole | ((c.merge * 100.0) as u32) << 8 | cut << 16 | ((c.sharp * 50.0).round() as u32) << 26,
        u32::from(near),
        c.far.to_bits(),
        c.clamp.to_bits(),
        c.gap.to_bits(),
        c.hedge.to_bits(),
        c.reach.to_bits(),
        c.sun_reach.to_bits(),
        tune | ((c.least * 500.0).round() as u32).min(255) << 16 | ((c.outdoor * 100.0).round() as u32).min(255) << 24,
        c.picks | c.cells * 16 << 8 | ((c.shade * 100.0).round() as u32).min(255) << 20,
    ]
}

/// After the title's dispatch, with its arguments still set.
/// True if the list's compute root signature is another afterwards.
pub(crate) fn after(list: &HostList, p: &HostPipeline) -> bool {
    if !p.compute || !enabled() {
        return false;
    }
    let Some(s) = p.stages.first() else { return false };
    if s.shader.hash.as_str() == SUN_LAST {
        return sun_over(list);
    }
    type Job = (&'static str, Built, [u32; 3]);
    let whole = WHOLE.load(Relaxed);
    let hash = s.shader.hash.as_str();
    let glass = if hash == PANE_TILES { GLASS.load(Relaxed) } else { 0 };
    let (x, y) = steady();
    let every = [x, y, 1];
    let goes_in = |(name, code): (&'static str, Built)| world().is_some_and(|w| on_root(p, name, code, w.level).is_some());
    if hash == TILES {
        NO_PLACE.fetch_add(1, Relaxed);
    } else if matches!(hash, GLEAM_FILTER | GLEAM_BLUR) || hash == RAW_GLEAM && raw_put(s).is_some_and(goes_in) {
        NO_PLACE.store(0, Relaxed);
    }
    let raw = match hash {
        RAW_GLEAM if whole & 4 != 0 => raw_put(s),
        RAW_PANES if PANES_DONE.swap(0, Relaxed) == list.id() => raw_put(s),
        RAW_WATERS if WATERS_DONE.swap(0, Relaxed) == list.id() => raw_put(s),
        _ => None,
    };
    let jobs: &[Job] = match hash {
        HAZE if whole & 2 != 0 && FOG.load(Relaxed) => &[("farLamps", built!("farLamps"), [16, 1, 1]), ("fogLight", built!("fogLight"), every)],
        HAZE if whole & 2 != 0 => &[("farLamps", built!("farLamps"), [16, 1, 1])],
        HAZE if whole != 0 && FOG.load(Relaxed) => &[("fogLight", built!("fogLight"), every)],
        MOTION if whole != 0 => &[
            ("putLight", built!("putLight"), every),
            ("putWaves", built!("putWaves"), [x.div_ceil(2), y.div_ceil(2), 1]),
        ],
        MATTER if whole != 0 && !s.promoted_table_srvs.is_empty() => &[("matter", built!("matter"), every)],
        MATTER if whole != 0 => &[("matterLists", built!("matterLists"), every)],
        GLEAM_FILTER if whole & 4 != 0 && [3, 4].iter().all(|u| s.promoted_table_uavs.contains(u)) => &[("putGleamG", built!("putGleamG"), every)],
        GLEAM_FILTER if whole & 4 != 0 => &[("putGleam", built!("putGleam"), every)],
        GLEAM_BLUR if whole & 4 != 0 => &[("putGleamB", built!("putGleamB"), every)],
        CONES if whole & 4 != 0 => &[("wideCone", built!("wideCone"), every)],
        PROBES if CUT.load(Relaxed) & 1 != 0 => &[("noProbes", built!("noProbes"), [64, 32, 1])],
        TILES if whole & 4 != 0 && raw_now() && CUT.load(Relaxed) & 2 != 0 => &[("gleamForm", built!("gleamForm"), [1, 1, 1]), ("noTiles", built!("noTiles"), [1, 1, 1])],
        TILES if whole & 4 != 0 && raw_now() => &[("gleamForm", built!("gleamForm"), [1, 1, 1])],
        TILES if CUT.load(Relaxed) & 2 != 0 => &[("noTiles", built!("noTiles"), [1, 1, 1])],
        PANE_TILES if whole & 4 != 0 && glass == 2 => &[("noPanes", built!("noPanes"), [1, 1, 1])],
        PANES if !s.sizes && PANES_DONE.swap(0, Relaxed) == list.id() => &[("glassPutG", built!("glassPutG"), every)],
        PANES if PANES_DONE.swap(0, Relaxed) == list.id() => &[("glassPut", built!("glassPut"), every)],
        WATERS if WATERS_DONE.swap(0, Relaxed) == list.id() => &[("waterPut", built!("waterPut"), every)],
        LAMP_TILES if whole & 2 != 0 => &[
            ("lampsNone", built!("lampsNone"), [1, 1, 1]),
            ("lampsKnown", built!("lampsKnown"), [16, 1, 1]),
            ("lampsTaken", built!("lampsTaken"), [60, 34, 1]),
        ],
        SEAS | SEAS_SCREEN if whole & 4 != 0 && WATER.load(Relaxed) != 0 && raw_now() => &[("waterFacing", built!("waterFacing"), every)],
        _ => match raw {
            Some((name, code)) => &[(name, code, every)],
            None => return false,
        },
    };
    let (Some(param), Some(w)) = (s.pt_world, world()) else { return false };
    let mut ready = Vec::with_capacity(jobs.len());
    for &(name, code, groups) in jobs {
        let Some(state) = on_root(p, name, code, w.level) else {
            // Without these only the play of waves on hulls is missing, or the lamps far off.
            if name == "putWaves" || name == "farLamps" {
                continue;
            }
            return false;
        };
        ready.push((name, state, groups));
    }
    barrier(list);
    list.takes(p, param, &w.buffer);
    // SAFETY: the same arguments as the title's dispatch, on its root signature with ours at the end.
    unsafe {
        for (name, state, [x, y, z]) in &ready {
            crate::clock::mark(&list.list, name);
            list.list.SetPipelineState(state);
            list.list.Dispatch(*x, *y, *z);
            list.list.ResourceBarrier(&[everything()]);
        }
    }
    crate::clock::stop(&list.list);
    if raw.is_some() {
        list.goes_over();
    }
    false
}
/// Behind each of the title's raw passes the host has one of its own, that makes the rays' light even and writes over
/// the whole picture of it, ours too. So ours go in once more behind that one (`list::once_more`). `list` holds what
/// the title's pass had.
pub(crate) fn behind_the_hosts(list: &HostList, p: &HostPipeline) {
    let (Some(s), Some(w)) = (p.stages.first(), world()) else { return };
    let (Some((name, code)), Some(param)) = (raw_put(s), s.pt_world) else { return };
    let Some(state) = on_root(p, name, code, w.level) else { return };
    let (x, y) = steady();
    barrier(list);
    list.takes(p, param, &w.buffer);
    // SAFETY: as in `after`.
    unsafe {
        list.list.SetPipelineState(&state);
        list.list.Dispatch(x, y, 1);
    }
    barrier(list);
}

// ------------------------------------------------------------------- the log
struct Shot {
    buffer: ID3D12Resource,
    at: usize,
    size: usize,
    frame: u64,
}
/// What a shader from the folder may write down frame by frame ("notes"), beside [`DUMP`].
const RECORD: usize = 4 << 20 | 4096;
struct Export(Arc<Shot>);
/// Now and then, or when `request.txt` asks: what the passes counted.
fn notes(frame: u64, host: &crate::host::Host) -> Option<Arc<Shot>> {
    let asked = frame % 4 == 0 && folder().is_some_and(|d| std::fs::remove_file(d.join("request.txt")).is_ok());
    if !asked && frame % 600 != 60 {
        return None;
    }
    let size = if asked && dev() { DUMP + RECORD } else { DUMP };
    let (buffer, at) = host.shared_buffer(Pool::RayTracing, size as u64)?;
    // SAFETY: a new buffer of that size, mapped for as long as it lives.
    unsafe { std::ptr::write_bytes(at, 0, size) };
    Some(Arc::new(Shot { buffer, at: at as usize, size, frame }))
}
impl Drop for Export {
    fn drop(&mut self) {
        let shot = self.0.clone();
        let _ = std::thread::Builder::new().name("pt-log".into()).spawn(move || tell(&shot));
    }
}
fn tell(shot: &Shot) {
    // SAFETY: the list that wrote it has retired; the resource is held.
    let all = unsafe { std::slice::from_raw_parts(shot.at as *const u8, shot.size) };
    let (bytes, record) = all.split_at(DUMP);
    if dev()
        && let Some(folder) = folder()
    {
        if !record.is_empty() {
            let _ = std::fs::write(folder.join("record.bin"), record);
        }
        let _ = std::fs::write(folder.join("notes.bin"), bytes);
    }
    let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let real = |i: usize| f32::from_bits(word(i));
    tracing::info!(
        frame = shot.frame, tick = word(0), full = ?[word(16), word(20)], still = word(24), exposure = real(28), level = real(124),
        clouds = ?[real(380), real(368), real(372)], theirs = ?[real(1008), real(1012), real(1016), real(1020)], memory = real(996),
        records = ?[word(32), word(36), word(40), word(44)], sun = ?[real(48), real(52), real(56)], sun_on = word(60),
        sun_rgb = ?[real(64), real(68), real(72)], lamps = word(76), lamp_tick = word(92), sky_tick = word(96),
        camera = ?[real(80), real(84), real(88)], rays = word(384), sky = word(388), looks = word(392),
        cells_lit = word(2176), cells = word(2180), "PT full: statistics"
    );
    let base = 1024;
    let marks = word(base + 128);
    let order: Vec<u32> = (0..marks.min(64)).map(|i| word(base + 132 + 4 * ((marks - marks.min(64) + i) as usize & 63))).map(|v| v & 255).collect();
    let n = word(base + 472).max(1) as f32 * 4096.0;
    let mean = |at: usize| word(base + at) as f32 / n;
    // The numbers of the materials no rule is known for, as far as rays met them.
    let unknown: Vec<usize> = (0..512).filter(|n| word(base + 1088 + n / 32 * 4) >> (n % 32) & 1 != 0).collect();
    tracing::info!(?unknown, "PT full: materials without a rule");
    // Panes that rays went through, vehicles, and materials without a rule.
    for at in (0..8).map(|i| 4096 + i * 256).filter(|&at| word(at) != 0) {
        let record: Vec<String> = (0..28).map(|i| format!("{:x}", word(at + 8 + i * 4))).collect();
        let constants: Vec<String> = (0..32).map(|i| at + 120 + i * 4).map(|i| if (1e-4..1e4).contains(&real(i).abs()) { format!("{:.3}", real(i)) } else { format!("{:x}", word(i)) }).collect();
        tracing::info!(number = word(at + 8) >> 22, record = record.join(" "), constants = constants.join(" "), pictures = ?[format!("{:08x}", word(at + 248)), format!("{:08x}", word(at + 252))], "PT full: a pane");
    }
    for at in (0..12).map(|i| 6144 + i * 96).filter(|&at| word(at) != 0) {
        let car = |i: usize| word(at + 4 + i * 4);
        tracing::info!(
            number = (word(at) - 1) & 1023, instance = car(0), part = car(1), record = car(2) / 116, head = format!("{:x}", car(19)), paints = car(14), first = car(8), paint = car(9),
            rgb = format!("{:06x}", car(3)), row = format!("{:x}", car(4)), over = f32::from_bits(car(5)), finish = format!("{:x}", car(6)), own = format!("{:06x}", car(7)), said = format!("{:x}", car(18)),
            coat = format!("{:x} {:x}", car(10), car(20)), marks = ?[car(15), car(16)], shift = car(17), vertex = format!("{:x}", car(21)),
            colour = ?[f32::from_bits(car(11)), f32::from_bits(car(12)), f32::from_bits(car(13))], "PT full: a vehicle"
        );
    }
    for at in (0..8).map(|i| 7296 + i * 32).filter(|&at| word(at) != 0) {
        tracing::info!(number = word(at) - 1, words = ?(1..8).map(|i| format!("{:x}", word(at + i * 4))).collect::<Vec<_>>(), "PT full: a strange material");
    }
    let look = base + 640;
    let kinds: Vec<u32> = (0..16).map(|i| word(look + 4 * i)).collect();
    let half = |v: u32| { let (e, m) = ((v >> 10) & 31, v & 1023); if e == 0 { m as f32 / 16_777_216.0 } else { (1.0 + m as f32 / 1024.0) * (e as f32 - 15.0).exp2() } };
    let some: Vec<String> = (0..12).map(|i| look + 64 + 32 * i).map(|a| format!(
        "type {} flags {:04x} size {:.3} {:.3} power {:.4} soft {:.4} bounce {:.3} mono {:.3} away {:.1}",
        word(a) & 3, word(a) >> 16, real(a + 4), real(a + 8), real(a + 12), real(a + 16), real(a + 20), half(word(a + 24) << 5), real(a + 28))).collect();
    tracing::info!(?kinds, ?some, "PT full: lamps");
    let taken: u32 = (0..32).map(|i| word(base + 4 * i).count_ones()).sum();
    tracing::info!(
        whole = word(base + 392), matched = word(base + 388), taken, lamps_title = word(base + 508), placed = word(base + 504), lamp_away = real(base + 436), light_tick = word(base + 400), light_size = ?[word(base + 404), word(base + 408)],
        gleam = ?[word(base + 412), word(base + 416), word(base + 420)], blur = ?[word(base + 424), word(base + 428), word(base + 432)],
        light_title = mean(464), light_ours = mean(468), gleam_title = mean(476), gleam_ours = mean(480),
        paint = word(base + 512), haze_title = word(base + 528) as f32 / (4096.0 * word(base + 536).max(1) as f32), haze_ours = word(base + 532) as f32 / (4096.0 * word(base + 536).max(1) as f32),
        glow = ?[word(base + 484), word(base + 488), word(base + 496)], woven = word(base + 548), velvet = word(base + 552), lamps_beside = word(base + 556), bulbs = word(base + 636), middle = ?(real(7552), real(7556), real(7560), word(7564)), water = ?[word(base + 460), word(base + 500) & 0x7fff, word(base + 500) >> 16 & 0x7fff, word(base + 500) >> 15 & 1, word(base + 500) >> 31], see_through = word(base + 564), glass = ?[word(base + 600), word(base + 604) & 0xffff, word(base + 604) >> 16, word(base + 608) & 0xffff, word(base + 608) >> 16, word(base + 612)], went = real(base + 616), sky = ?[word(base + 620) & 0xffff, word(base + 620) >> 16], sky_reach = real(base + 624), sky_up = ?[half(word(base + 628) & 0xffff), half(word(base + 628) >> 16)], sky_near = ?[half(word(base + 632) & 0xffff), half(word(base + 632) >> 16)], hour = real(base + 492), ?order, "PT full: whole"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light cache's own programs, compiled here and run on the card: places are asked for at a high count of
    /// frames, then at 1, as after a change of the DLSS mode. All must be found as in use and get new light at once.
    /// (Once the older date stood, and the cache had no light until the count had caught up.)
    #[test]
    #[ignore = "needs dxc and a card"]
    fn an_old_date_does_not_stand() {
        const PLACES: u32 = 100;
        let dxc = std::env::var_os("DXC").map(PathBuf::from).unwrap_or_else(|| {
            let kits = std::fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin").unwrap();
            kits.flatten().map(|k| k.path().join(r"x64\dxc.exe")).filter(|p| p.is_file()).max().unwrap()
        });
        let made = |file: &str, entry: &str| {
            let out = std::env::temp_dir().join(format!("vipt-{}-{entry}.dxil", std::process::id()));
            let args = ["-T", "cs_6_6", "-E", entry, "-O3", "-HV", "2021", "-Fo"];
            let done = std::process::Command::new(&dxc).args(args).arg(&out).arg(file).output().unwrap();
            assert!(done.status.success(), "{entry}: {}", String::from_utf8_lossy(&done.stderr));
            let code = std::fs::read(&out).unwrap();
            let _ = std::fs::remove_file(&out);
            code
        };
        let codes = [made("tools/tests/dates.hlsl", "ask"), made("src/full_pt/path.hlsl", "cellsFind"), made("tools/tests/dates.hlsl", "answer")];
        // SAFETY: plain creation, and lists that are done before anything they use goes.
        unsafe {
            let mut device = None;
            D3D12CreateDevice(None, windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
            let device: ID3D12Device = device.unwrap();
            crate::host::begin(&device);
            let host = crate::host::host().unwrap();
            let uav = |register, space| D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_UAV,
                Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: register, RegisterSpace: space } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            };
            let words = D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 9, Num32BitValues: 2 };
            let params = [
                D3D12_ROOT_PARAMETER {
                    ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                    Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: words },
                    ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
                },
                uav(0, 0),
                uav(0, 9),
                D3D12_ROOT_PARAMETER {
                    ParameterType: D3D12_ROOT_PARAMETER_TYPE_CBV,
                    Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: 0, RegisterSpace: 0 } },
                    ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
                },
            ];
            let desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: params.len() as u32, pParameters: params.as_ptr(), ..Default::default() };
            let mut blob = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1_0, &mut blob, None).unwrap();
            let blob = blob.unwrap();
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes).unwrap();
            let [ask, find, answer] = codes.map(|c| crate::watch::compute(&root, &c).unwrap());
            // (More than the smallest size of the picture needs; new memory of the system's is all zero.)
            let world = host.uav_buffer(Pool::RayTracing, 1 << 30).unwrap();
            let (told, read) = host.shared_buffer(Pool::RayTracing, 256).unwrap();
            // (All zero: cells without light yet are not asked how many may have it.)
            let (settings, _) = host.written_buffer(65536).unwrap();
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default()).unwrap();
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let mut turn = 0;
            let mut frame = |tick: u32| {
                let room: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
                let l: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &room, None).unwrap();
                l.SetComputeRootSignature(&root);
                l.SetComputeRoot32BitConstants(0, 2, [tick, PLACES].as_ptr().cast(), 0);
                l.SetComputeRootUnorderedAccessView(1, world.GetGPUVirtualAddress());
                l.SetComputeRootUnorderedAccessView(2, told.GetGPUVirtualAddress());
                l.SetComputeRootConstantBufferView(3, settings.GetGPUVirtualAddress());
                for (state, groups) in [(&ask, 1), (&find, 524_288 / 64), (&answer, 1)] {
                    l.SetPipelineState(state);
                    l.Dispatch(groups, 1, 1);
                    l.ResourceBarrier(&[everything()]);
                }
                l.Close().unwrap();
                queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(&l).unwrap())]);
                turn += 1;
                queue.Signal(&fence, turn).unwrap();
                fence.SetEventOnCompletion(turn, windows::Win32::Foundation::HANDLE::default()).unwrap();
                read.cast::<[u32; 2]>().read_volatile()
            };
            assert_eq!(frame(140_000), [PLACES; 2]);
            assert_eq!(frame(140_001), [PLACES; 2]);
            assert_eq!(frame(1), [PLACES; 2], "the count starts anew");
            assert_eq!(frame(2), [PLACES; 2]);
        }
    }

    #[test]
    fn a_making_that_never_ends_says_so() {
        let after = |s| making(Some(std::time::Duration::from_secs(s)));
        assert_eq!(making(None), after(10));
        assert_eq!(after(290), after(10));
        assert!(after(301).contains("restart"));
        assert_ne!(first_making(None), first_making(Some(MAKING_LONG * 2)));
        assert_eq!(first_making(None), first_making(Some(MAKING_LONG / 2)));
    }
    /// A file that says "the largest" must not take a gigabyte on a card that has no room for it.
    #[test]
    fn the_first_memory_is_one_the_card_has_room_for() {
        assert_eq!(first_level(None, 2), 0);
        assert_eq!(first_level(Some("1\n"), 1), 1);
        assert_eq!(first_level(Some("2"), 2), 2);
        assert_eq!(first_level(Some("2"), 1), 1);
        assert_eq!(first_level(Some("3"), 2), 0);
        assert_eq!(first_level(Some("large"), 2), 0);
    }

    /// Without that file: wide screens begin with what DLSS Quality takes there, all others with the least.
    #[test]
    fn a_wide_screen_begins_with_the_memory_it_takes() {
        const GB: u64 = 1 << 30;
        for (screen, level) in [([3440, 1440], 1), ([3840, 1600], 1), ([1920, 1080], 0), ([2560, 1080], 0), ([2560, 1440], 0), ([3840, 2160], 0), ([5120, 1440], 0)] {
            assert_eq!(first_guess(screen, 12 * GB - (300 << 20)), level, "{screen:?}");
            assert_eq!(first_guess(screen, 8 * GB), 0, "{screen:?}");
        }
    }

    /// Each screen with each DLSS mode: our passes reach its last pixel, and what a card has no room for is refused.
    #[test]
    fn every_picture_is_covered_or_refused() {
        const GB: u64 = 1 << 30;
        let screens = [[1920, 1080], [2560, 1080], [2560, 1440], [3440, 1440], [3840, 1600], [3840, 2160], [5120, 1440], [5120, 2160], [1080, 1920], [1440, 2560]];
        for screen in screens {
            for part in [1.0, 0.77, 2.0 / 3.0, 0.58, 0.5, 1.0 / 3.0] {
                let size = screen.map(|n| (n as f32 * part).round() as u32);
                match room(pixels(size), 24 * GB) {
                    Ok(level) => {
                        assert!(pixels(size) <= SIZES[level]);
                        let (w, h) = full_for(level, Some(size));
                        assert!(w * 8 >= size[0] && h * 8 >= size[1], "{size:?} by {w} x {h}");
                    }
                    Err(_) => assert!(pixels(size) > SIZES[2], "{size:?}"),
                }
            }
        }
        // 2560 x 1440 and 3440 x 1440 with DLSS Quality are for every card, 4K with DLSS Performance too.
        for size in [[1707, 960], [2293, 960], [1920, 1080]] {
            assert!(room(pixels(size), 8 * GB - (200 << 20)).is_ok(), "{size:?}");
        }
        // 4K with DLSS Balanced and Quality, 2560 x 1440 without upscaling: 12 GB, as those cards say it.
        for size in [[2227, 1253], [2560, 1440]] {
            assert!(room(pixels(size), 10 * GB).is_err());
            assert!(room(pixels(size), 12 * GB - (300 << 20)).is_ok());
        }
        assert!(room(pixels([3840, 2160]), 32 * GB).is_err());
    }
}
