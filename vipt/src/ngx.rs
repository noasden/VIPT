//! NVIDIA's upscaler and denoiser, as the host calls them: what size the picture has, whether Ray
//! Reconstruction makes it, and, just before it does, what it is told of the surfaces ([`crate::guides`]).
//!
//! The host finds NGX's functions by name (`GetProcAddress`), so three of them are answered with ours. Every
//! host that offers Ray Reconstruction makes this same call with the same names.
use crate::hook::This;
use std::ffi::{CStr, c_char, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList;
use windows::Win32::System::LibraryLoader::GetProcAddress;
use windows::Win32::System::ProcessStatus::K32EnumProcessModules;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::core::{Interface, s};

/// What `dlss::upscaler` answers while NVIDIA's makes the picture.
pub const DLSS: u32 = 1;
const RAY_RECONSTRUCTION: u32 = 13;
const SUPER_RESOLUTION: u32 = 1;

type Get = unsafe extern "system" fn(HMODULE, *const c_char) -> *const c_void;
static GET: AtomicUsize = AtomicUsize::new(0);
type Create = unsafe extern "C" fn(This, u32, This, *mut This) -> u32;
type Evaluate = unsafe extern "C" fn(This, This, This, *const c_void) -> u32;
type Release = unsafe extern "C" fn(This) -> u32;
static CREATE: AtomicUsize = AtomicUsize::new(0);
static EVALUATE: AtomicUsize = AtomicUsize::new(0);
static RELEASE: AtomicUsize = AtomicUsize::new(0);

/// Begins to listen: false where the host does not ask that way.
pub fn begin() -> bool {
    let Some(module) = crate::watch::module() else { return false };
    // SAFETY: the host's own module; ours takes the same arguments.
    ["kernel32.dll", "api-ms-win-core-libraryloader-l1-2-0.dll"].iter().any(|dll| unsafe { crate::hook::import(module, dll, "GetProcAddress", get as *const () as usize, &GET) })
}
unsafe extern "system" fn get(module: HMODULE, name: *const c_char) -> *const c_void {
    // SAFETY: the host's own arguments. A name below 64 KiB is a number.
    unsafe {
        let old: Get = std::mem::transmute(GET.load(Relaxed));
        let found = old(module, name);
        if found.is_null() || (name as usize) < 0x10000 {
            return found;
        }
        let (keep, ours) = match CStr::from_ptr(name).to_bytes() {
            b"NVSDK_NGX_D3D12_CreateFeature" => (&CREATE, create as *const c_void),
            b"NVSDK_NGX_D3D12_EvaluateFeature" => (&EVALUATE, evaluate as *const c_void),
            b"NVSDK_NGX_D3D12_ReleaseFeature" => (&RELEASE, release as *const c_void),
            // Some hosts leave NGX to NVIDIA's Streamline, whose plugins find these functions the same way.
            b"slSetD3DDevice" => (&SET_DEVICE, set_device as *const c_void),
            // Not NVIDIA's, but found the same way: how the host reads its controllers.
            b"SDL_GetGamepadButton" => (&crate::pads::BUTTON, crate::pads::button as *const c_void),
            b"SDL_GetGamepadAxis" => (&crate::pads::AXIS, crate::pads::axis as *const c_void),
            _ => return found,
        };
        match keep.compare_exchange(0, found as usize, AcqRel, Acquire) {
            Ok(_) => tracing::info!(name = %CStr::from_ptr(name).to_string_lossy(), "goes through here"),
            Err(first) if first == found as usize => {}
            // Of another copy of NGX: left alone.
            Err(_) => return found,
        }
        ours
    }
}

type SetDevice = unsafe extern "C" fn(This) -> i32;
static SET_DEVICE: AtomicUsize = AtomicUsize::new(0);
/// Streamline is given the device: its plugins are loaded, and set NGX up in this call.
unsafe extern "C" fn set_device(device: This) -> i32 {
    // SAFETY: loaded modules, and the host's own argument.
    unsafe {
        let (mut all, mut bytes) = ([HMODULE::default(); 1024], 0);
        let _ = K32EnumProcessModules(GetCurrentProcess(), all.as_mut_ptr(), size_of_val(&all) as u32, &mut bytes);
        let mut many = 0;
        for &module in &all[..(bytes as usize / size_of::<HMODULE>()).min(all.len())] {
            if GetProcAddress(module, s!("slGetPluginFunction")).is_some() {
                many += u32::from(crate::hook::import(module, "kernel32.dll", "GetProcAddress", get as *const () as usize, &GET));
            }
        }
        tracing::info!(many, "Streamline's plugins are listened to");
        let old: SetDevice = std::mem::transmute(SET_DEVICE.load(Relaxed));
        old(device)
    }
}

/// The features alive: the handle and what it is.
static FEATURES: Mutex<Vec<(usize, u32)>> = Mutex::new(Vec::new());
unsafe extern "C" fn create(list: This, feature: u32, params: This, handle: *mut This) -> u32 {
    // SAFETY: the host's own arguments.
    unsafe {
        let old: Create = std::mem::transmute(CREATE.load(Relaxed));
        let r = old(list, feature, params, handle);
        if ok(r) && !handle.is_null() && !(*handle).is_null() {
            let mut all = FEATURES.lock().unwrap_or_else(|e| e.into_inner());
            all.retain(|(h, _)| *h != *handle as usize);
            all.push((*handle as usize, feature));
            tracing::info!(feature, "NGX: a feature was made");
        }
        r
    }
}
unsafe extern "C" fn release(handle: This) -> u32 {
    FEATURES.lock().unwrap_or_else(|e| e.into_inner()).retain(|(h, _)| *h != handle as usize);
    // SAFETY: the host's own argument.
    unsafe {
        let old: Release = std::mem::transmute(RELEASE.load(Relaxed));
        old(handle)
    }
}
fn ok(r: u32) -> bool {
    r & 0xfff0_0000 != 0xbad0_0000
}

/// The last picture made: by what, and its sizes (rendered, then shown), 16 bits each.
static MADE_BY: AtomicU32 = AtomicU32::new(0);
static SIZES: AtomicU64 = AtomicU64::new(0);
/// Pictures made, and when the last was, in milliseconds of the system's clock.
pub static PICTURES: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
/// A picture this long ago is the last of those that NVIDIA's made: the host has gone over to something else,
/// or shows none. (In milliseconds: longer than any frame of a game that goes on.)
const STALE: u64 = 1500;
/// Pictures by the upscaler alone since the last that Ray Reconstruction made.
static ALONE: AtomicU32 = AtomicU32::new(0);
pub fn clock() -> u64 {
    // SAFETY: a plain query.
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}
/// Whether that was a moment ago, by [`clock`].
pub fn recent(then: u64) -> bool {
    clock().saturating_sub(then) < STALE
}

unsafe extern "C" fn evaluate(list: This, handle: This, params: This, callback: *const c_void) -> u32 {
    // SAFETY: the host's own arguments; the list is open and of this thread.
    unsafe {
        let old: Evaluate = std::mem::transmute(EVALUATE.load(Relaxed));
        let feature = FEATURES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(h, _)| *h == handle as usize).map(|f| f.1);
        let Some(feature) = feature.filter(|f| matches!(*f, SUPER_RESOLUTION | RAY_RECONSTRUCTION)) else {
            return old(list, handle, params, callback);
        };
        let map = Map::of(params);
        let picture = map.as_ref().map(|map| {
            let size = |n| map.get_u32(n).unwrap_or(0).min(0xffff);
            let now = [size(c"DLSS.Render.Subrect.Dimensions.Width"), size(c"DLSS.Render.Subrect.Dimensions.Height"), size(c"OutWidth"), size(c"OutHeight")];
            (now, now.iter().fold(0u64, |b, &v| b << 16 | u64::from(v)))
        });
        // While Ray Reconstruction makes the pictures, one alone by the upscaler stands in for one that was missed. Two in
        // a row are the end of it, and so is another size: after a change of the DLSS mode the hosts begin with the upscaler.
        let same = picture.is_none_or(|(_, bits)| bits == SIZES.load(Relaxed));
        if feature == SUPER_RESOLUTION && same && denoises() && ALONE.fetch_add(1, Relaxed) == 0 {
            return old(list, handle, params, callback);
        }
        if let Some((now, bits)) = picture {
            if SIZES.swap(bits, Relaxed) != bits {
                tracing::info!(render = ?[now[0], now[1]], shown = ?[now[2], now[3]], ray_reconstruction = feature == RAY_RECONSTRUCTION, "the picture");
            }
        }
        if let Some(list) = ID3D12GraphicsCommandList::from_raw_borrowed(&list) {
            crate::host::frame(list);
        }
        crate::clock::read();
        let mark = |name: Option<&'static str>| {
            if let Some(l) = ID3D12GraphicsCommandList::from_raw_borrowed(&list) {
                name.map_or_else(|| crate::clock::stop(l), |n| crate::clock::mark(l, n));
            }
        };
        mark(Some("guides"));
        let told = (feature == RAY_RECONSTRUCTION).then(|| map.as_ref().and_then(|map| crate::guides::tell(list, map))).flatten();
        mark(Some("DLSS itself"));
        let r = old(list, handle, params, callback);
        mark(None);
        drop(told);
        // (One that was refused is no picture: the host makes it by the other, in the same frame.)
        if ok(r) {
            if feature == RAY_RECONSTRUCTION {
                ALONE.store(0, Relaxed);
            }
            static TURNS: AtomicU32 = AtomicU32::new(0);
            if MADE_BY.swap(feature, Relaxed) != feature && TURNS.fetch_add(1, Relaxed) < 100 {
                tracing::info!(ray_reconstruction = feature == RAY_RECONSTRUCTION, "what makes the picture now");
            }
            LAST.store(clock(), Relaxed);
            PICTURES.fetch_add(1, Relaxed);
        } else {
            static SAID: AtomicU32 = AtomicU32::new(0);
            if SAID.swap(r, Relaxed) != r {
                tracing::warn!(feature, result = format_args!("{r:#x}"), "NGX refused a picture");
            }
        }
        r
    }
}
/// What makes the pictures: [`DLSS`], or 0 for something else or nothing yet.
pub fn upscaler() -> u32 {
    if MADE_BY.load(Relaxed) != 0 && recent(LAST.load(Relaxed)) { DLSS } else { 0 }
}
pub fn denoises() -> bool {
    upscaler() == DLSS && MADE_BY.load(Relaxed) == RAY_RECONSTRUCTION
}
pub fn sizes() -> Option<[u32; 4]> {
    let bits = SIZES.load(Relaxed);
    let all = [48, 32, 16, 0].map(|s| (bits >> s & 0xffff) as u32);
    (all[0] != 0 && all[1] != 0).then_some(all)
}

/// One of NGX's tables of named values. Its methods lie in one of two orders, by the compiler that made it.
pub struct Map {
    at: This,
    order: &'static Order,
}
struct Order {
    set_resource: usize,
    get_u32: usize,
    get_f32: usize,
    get_resource: usize,
    get_pointer: usize,
}
const ORDERS: [Order; 2] = [
    Order { set_resource: 1, get_u32: 12, get_f32: 14, get_resource: 9, get_pointer: 8 },
    Order { set_resource: 6, get_u32: 11, get_f32: 9, get_resource: 14, get_pointer: 15 },
];
impl Map {
    /// `at`: of a call the host is making. Its size, which every call has, tells the order.
    unsafe fn of(at: This) -> Option<Map> {
        static KNOWN: AtomicU32 = AtomicU32::new(0);
        if at.is_null() {
            return None;
        }
        let known = KNOWN.load(Relaxed);
        if known != 0 {
            return ORDERS.get(known as usize - 1).map(|order| Map { at, order });
        }
        let found = ORDERS.iter().position(|order| {
            let map = Map { at, order };
            map.get_u32(c"DLSS.Render.Subrect.Dimensions.Width").is_some_and(|w| (64..=16384).contains(&w)) && map.get_u32(c"vipt.none").is_none()
        });
        KNOWN.store(found.map_or(9, |i| i as u32 + 1), Relaxed);
        tracing::info!(order = ?found, "NGX: its tables");
        found.map(|i| Map { at, order: &ORDERS[i] })
    }
    fn method(&self, i: usize) -> usize {
        // SAFETY: a live table of NGX's, with 17 methods.
        unsafe { (*self.at.cast::<*const usize>()).add(i).read() }
    }
    fn get(&self, i: usize, name: &CStr) -> Option<u64> {
        let mut out = 0u64;
        // SAFETY: one of its getters, each of which writes eight bytes at most.
        let r = unsafe {
            let f: unsafe extern "C" fn(This, *const c_char, *mut u64) -> u32 = std::mem::transmute(self.method(i));
            f(self.at, name.as_ptr(), &mut out)
        };
        ok(r).then_some(out)
    }
    pub fn get_u32(&self, name: &CStr) -> Option<u32> {
        self.get(self.order.get_u32, name).map(|v| v as u32)
    }
    #[allow(dead_code)]
    pub fn get_f32(&self, name: &CStr) -> Option<f32> {
        self.get(self.order.get_f32, name).map(|v| f32::from_bits(v as u32))
    }
    /// The resource under that name, not held.
    pub fn resource(&self, name: &CStr) -> Option<usize> {
        self.get(self.order.get_resource, name).map(|v| v as usize).filter(|&v| v != 0)
    }
    pub fn set_resource(&self, name: &CStr, value: usize) {
        // SAFETY: its setter for a resource of Direct3D 12; NGX holds no reference to it.
        unsafe {
            let f: unsafe extern "C" fn(This, *const c_char, usize) = std::mem::transmute(self.method(self.order.set_resource));
            f(self.at, name.as_ptr(), value);
        }
    }
    /// The sixteen numbers of a matrix under that name.
    pub fn matrix(&self, name: &CStr) -> Option<[[f32; 4]; 4]> {
        let at = self.get(self.order.get_pointer, name)? as *const [[f32; 4]; 4];
        // SAFETY: the host set it for this call.
        (!at.is_null()).then(|| unsafe { at.read_unaligned() })
    }
    pub fn copy(&self) -> Map {
        Map { at: self.at, order: self.order }
    }
}
