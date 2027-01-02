//! `vipt.dll`: path tracing for a host that loads libraries from its `mods` folder. Nothing of the host is
//! changed on the disk; without the library it is as it was.
//!
//! Beside the library, in `VIPT`: `settings.txt` (what the light is made of, kept from run to run) and `log.txt`.
mod clock;
mod drawn;
mod full_pt;
mod guides;
mod hook;
mod host;
mod list;
mod log;
mod maps;
mod names;
mod ngx;
mod numbers;
mod pads;
mod part;
mod root;
mod rt;
mod watch;
mod window;

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::Win32::Foundation::{HINSTANCE, HMODULE};
use windows::Win32::System::Environment::SetEnvironmentVariableW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::core::w;

pub(crate) const SETTINGS: &str = "settings.txt";
/// We asked larp-more-better, which reads it once, for the title's mirrors at half size: with our light turned off
/// they stay so until the next start.
static HALF_MIRRORS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FOLDER: OnceLock<PathBuf> = OnceLock::new();
fn mirrors_are_half() -> bool {
    // SAFETY: a plain question; the engine's own library is only in that build.
    HALF_MIRRORS.load(std::sync::atomic::Ordering::Relaxed) && unsafe { GetModuleHandleW(w!("larp_runtime.dll")) }.is_ok()
}
/// Where our own files lie.
pub(crate) fn folder() -> Option<PathBuf> {
    FOLDER.get().cloned()
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
unsafe extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason != 1 {
        return 1;
    }
    let mut path = [0u16; 1024];
    // SAFETY: the loader calls this once, before the host's own code uses what is changed here.
    let folder = unsafe {
        let n = GetModuleFileNameW(Some(HMODULE(module.0)), &mut path) as usize;
        // The host then names its pipelines, which is how the title's passes are known.
        let _ = SetEnvironmentVariableW(w!("LARP_NAME_OBJECTS"), w!("1"));
        // (The same setting where the project gave its settings a name of its own.)
        let _ = SetEnvironmentVariableW(w!("SUSPECT_NAME_OBJECTS"), w!("1"));
        PathBuf::from(String::from_utf16_lossy(&path[..n])).parent().map(|p| p.join("VIPT")).unwrap_or_default()
    };
    // Where the card itself gives the corners of what a ray hits, a host may leave its own copies of them unmade:
    // ours read those. Its passes with rays then have a second form as well, which is in the host's program alone and
    // whose registers nothing tells (vodka-continued from 1.1.4 on): the first one, as before and as beside that
    // host's own path tracing.
    for (name, wide) in [("LARP_RT_NVAPI_ELIDE_COPIES", w!("LARP_RT_NVAPI_ELIDE_COPIES")), (maps::CORNERS, w!("LARP_RT_NVAPI_NATIVE"))] {
        if std::env::var_os(name).is_none() {
            // SAFETY: as above.
            let _ = unsafe { SetEnvironmentVariableW(wide, w!("0")) };
        }
    }
    let _ = std::fs::create_dir_all(&folder);
    let settings = std::fs::read_to_string(folder.join(SETTINGS)).unwrap_or_default();
    // A card with little memory: some hosts then set Ray Reconstruction aside for a while, and our light with
    // it, since that is what cleans it. Their own setting keeps it, and only a run that starts with our light on
    // asks for it.
    let off = settings.split_ascii_whitespace().any(|w| w == "on=0");
    if !off && std::env::var_os("LARP_RR_FORCE").is_none() {
        // SAFETY: as above.
        let _ = unsafe { SetEnvironmentVariableW(w!("LARP_RR_FORCE"), w!("1")) };
    }
    // larp-more-better has the title trace its own mirrors at the full size of the picture, and gives them to Ray
    // Reconstruction as they come. The title then takes other passes than those ours stand in for, and what it
    // traced would be thrown away. With ours they stay as the console has them.
    // It also keeps its top levels from frame to frame, moved in place and made for a quick build. Millions of rays go
    // through ours: made anew in each frame for a quick trace, as the title asks, they cost less than they save.
    if !off {
        let ours = [
            ("LARP_RR_FULL_RATE", w!("LARP_RR_FULL_RATE"), w!("half")),
            ("LARP_RR_GLASS_CUT", w!("LARP_RR_GLASS_CUT"), w!("0")),
            ("LARP_RR_WATER_CUT", w!("LARP_RR_WATER_CUT"), w!("0")),
            ("LARP_PTLAS", w!("LARP_PTLAS"), w!("0")),
            ("LARP_RT_FAST_BUILD_TLAS", w!("LARP_RT_FAST_BUILD_TLAS"), w!("0")),
        ];
        for (name, wide, value) in ours {
            // (One that the player or the host has set already stays.)
            if std::env::var_os(name).is_none() {
                // SAFETY: as above.
                let _ = unsafe { SetEnvironmentVariableW(wide, value) };
                if name == "LARP_RR_FULL_RATE" {
                    HALF_MIRRORS.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
    }
    log::begin(&folder.join("log.txt"));
    let _ = FOLDER.set(folder);
    let host = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    let (device, denoiser) = (watch::begin(), ngx::begin());
    pads::begin();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), host, device, denoiser, "VIPT is loaded");
    1
}
