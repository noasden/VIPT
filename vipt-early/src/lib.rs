//! Put beside a host's program as `winmm.dll`, which that program asks for as it starts: loads
//! `mods\vipt.dll` then, before the host opens the graphics card. The host's own mod loader finds it loaded
//! already. Nothing of the host is changed; without this file it starts as before.
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::{HINSTANCE, HMODULE};
use windows::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW, LoadLibraryW};
use windows::core::PCWSTR;

#[unsafe(no_mangle)]
unsafe extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == 1 {
        let mut path = [0u16; 1024];
        // SAFETY: the loader's own call, on the thread that starts the program.
        unsafe {
            let _ = DisableThreadLibraryCalls(HMODULE(module.0));
            let n = GetModuleFileNameW(Some(HMODULE(module.0)), &mut path) as usize;
            let here = std::path::PathBuf::from(String::from_utf16_lossy(&path[..n]));
            // Beside the program, or one folder up (a host that keeps its second engine in a folder of its own).
            let mods = here.ancestors().skip(1).take(2).map(|d| d.join("mods").join("vipt.dll")).find(|p| p.is_file());
            if let Some(vipt) = mods {
                let wide: Vec<u16> = vipt.as_os_str().encode_wide().chain([0]).collect();
                let _ = LoadLibraryW(PCWSTR(wide.as_ptr()));
            }
        }
    }
    1
}

include!(concat!(env!("OUT_DIR"), "/orders.rs"));
