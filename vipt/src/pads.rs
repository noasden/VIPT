//! The game's controllers while the menu of F1 is open: they lie still.
//!
//! The host reads them whatever window is in front, in one of three ways: by two functions of SDL's, which it finds by
//! name ([`crate::ngx`] answers with ours); by Windows' XInput where SDL is missing; and PlayStation's pads from the
//! device itself, report by report. A pad stays connected, and its motors and lights go on.
use crate::hook::{This, import};
use crate::window::keys_are_ours;
use std::ffi::c_void;
use std::mem::transmute;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

pub static BUTTON: AtomicUsize = AtomicUsize::new(0);
pub static AXIS: AtomicUsize = AtomicUsize::new(0);
pub unsafe extern "C" fn button(pad: This, which: i32) -> bool {
    // SAFETY: SDL's own function, with the host's arguments.
    !keys_are_ours() && unsafe { transmute::<usize, unsafe extern "C" fn(This, i32) -> bool>(BUTTON.load(Relaxed))(pad, which) }
}
pub unsafe extern "C" fn axis(pad: This, which: i32) -> i16 {
    if keys_are_ours() {
        return 0;
    }
    // SAFETY: as above.
    unsafe { transmute::<usize, unsafe extern "C" fn(This, i32) -> i16>(AXIS.load(Relaxed))(pad, which) }
}

static STATE: AtomicUsize = AtomicUsize::new(0);
/// `out`: a count, then twelve bytes of buttons, triggers and sticks.
unsafe extern "system" fn state(slot: u32, out: *mut [u32; 4]) -> u32 {
    // SAFETY: XInput's own function, with the host's arguments; it has just written there.
    unsafe {
        let r = transmute::<usize, unsafe extern "system" fn(u32, *mut [u32; 4]) -> u32>(STATE.load(Relaxed))(slot, out);
        if r == 0 && keys_are_ours() {
            out.cast::<u32>().add(1).write_bytes(0, 3);
        }
        r
    }
}

/// A PlayStation pad the host has opened: the device, whether it is a DualSense, and the read that waits for its next
/// report: what the host knows it by, and where the report goes.
struct Pad {
    device: AtomicUsize,
    sense: AtomicBool,
    by: AtomicUsize,
    into: AtomicUsize,
    long: AtomicUsize,
}
const NONE: Pad = Pad { device: AtomicUsize::new(0), sense: AtomicBool::new(false), by: AtomicUsize::new(0), into: AtomicUsize::new(0), long: AtomicUsize::new(0) };
static PADS: [Pad; 16] = [const { NONE }; 16];
fn known(device: This) -> Option<&'static Pad> {
    PADS.iter().find(|p| !device.is_null() && p.device.load(Acquire) == device as usize)
}
/// A place for one more. The host also opens pads only to ask them something, or that do not answer: those take each
/// other's places, never that of one it reads from while there is another.
fn place() -> &'static Pad {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let next = || &PADS[NEXT.fetch_add(1, Relaxed) % PADS.len()];
    (0..PADS.len()).map(|_| next()).find(|p| p.into.load(Relaxed) == 0).unwrap_or_else(next)
}
/// `HIDD_ATTRIBUTES`.
#[repr(C)]
struct About {
    _size: u32,
    vendor: u16,
    product: u16,
    _version: u16,
}
static ABOUT: AtomicUsize = AtomicUsize::new(0);
/// The host asks each pad what it is before it reads from it. Its reads are listened to from the first of them on:
/// without one nothing of this is in the way.
unsafe extern "system" fn about(device: This, out: *mut About) -> u8 {
    // SAFETY: Windows' own function, with the host's arguments; it has just written there.
    unsafe {
        let r = transmute::<usize, unsafe extern "system" fn(This, *mut About) -> u8>(ABOUT.load(Relaxed))(device, out);
        if r != 0 && (*out).vendor == 0x054c {
            let pad = known(device).unwrap_or_else(place);
            pad.by.store(0, Relaxed);
            pad.into.store(0, Relaxed);
            pad.sense.store(matches!((*out).product, 0x0ce6 | 0x0df2), Relaxed);
            pad.device.store(device as usize, Release);
            static READS: Once = Once::new();
            READS.call_once(|| {
                let Some(module) = crate::watch::module() else { return };
                let kept = import(module, "kernel32.dll", "GetOverlappedResultEx", done as *const () as usize, &DONE)
                    && import(module, "kernel32.dll", "ReadFile", read as *const () as usize, &READ);
                tracing::info!(kept, "the menu keeps a PlayStation pad from the game");
            });
        }
        r
    }
}
static READ: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn read(file: This, into: *mut u8, long: u32, got: *mut u32, overlapped: *mut c_void) -> i32 {
    if let Some(pad) = known(file) {
        pad.into.store(into as usize, Relaxed);
        pad.long.store(long as usize, Relaxed);
        pad.by.store(overlapped as usize, Release);
    }
    // SAFETY: Windows' own function, with the host's arguments.
    unsafe { transmute::<usize, unsafe extern "system" fn(This, *mut u8, u32, *mut u32, *mut c_void) -> i32>(READ.load(Relaxed))(file, into, long, got, overlapped) }
}
static DONE: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn done(file: This, overlapped: *const c_void, got: *mut u32, wait: u32, alertable: i32) -> i32 {
    // SAFETY: as above. The host keeps the buffer of a read until this says that it is done.
    unsafe {
        let r = transmute::<usize, unsafe extern "system" fn(This, *const c_void, *mut u32, u32, i32) -> i32>(DONE.load(Relaxed))(file, overlapped, got, wait, alertable);
        // (What it writes to the pad ends here too. A read that is done is forgotten whether the menu is open or not:
        // the next write may be known by the same place on the host's stack.)
        if r != 0
            && let Some(pad) = known(file)
            && pad.by.compare_exchange(overlapped as usize, 0, Acquire, Relaxed).is_ok()
            && keys_are_ours()
            && pad.long.load(Relaxed) >= 64
        {
            at_rest(std::slice::from_raw_parts_mut(pad.into.load(Relaxed) as *mut u8, pad.long.load(Relaxed)), pad.sense.load(Relaxed));
        }
        r
    }
}
/// Makes it the report of a pad that nobody touches.
fn at_rest(report: &mut [u8], sense: bool) {
    // Where its sticks, triggers, buttons and the first of two fingers on its touchpad lie.
    let [sticks, triggers, buttons, finger] = match (report[0], sense, report.len() == 64) {
        (0x01, true, true) => [1, 5, 8, 33],
        (0x31, true, _) => [2, 6, 9, 34],
        (0x01, ..) => [1, 8, 5, 35],
        (0x11, false, _) => [3, 10, 7, 37],
        _ => return,
    };
    report[sticks..sticks + 4].fill(128);
    report[triggers..triggers + 2].fill(0);
    // (8: none of the arrows; 4: the microphone's button, which is the host's.)
    report[buttons] = 8;
    report[buttons + 1] = 0;
    report[buttons + 2] &= 4;
    report[finger] |= 128;
    report[finger + 4] |= 128;
}

/// To be called before the host opens its first pad.
pub fn begin() {
    if let Some(module) = crate::watch::module() {
        // SAFETY: the host's own module; ours takes the same arguments.
        let listens = unsafe { import(module, "hid.dll", "HidD_GetAttributes", about as *const () as usize, &ABOUT) };
        tracing::debug!(listens, "PlayStation pads");
    }
}
/// The other way, at leisure: a build may not have loaded that library yet.
pub fn xinput() -> bool {
    // SAFETY: as above.
    crate::watch::module().is_some_and(|module| unsafe { import(module, "xinput1_4.dll", "XInputGetState", state as *const () as usize, &STATE) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_at_rest_holds_nothing() {
        for (long, id, sense, sticks, buttons) in [(64, 1, true, 1, 8), (78, 0x31, true, 2, 9), (78, 1, true, 1, 5), (64, 1, false, 1, 5), (547, 0x11, false, 3, 7)] {
            let mut report = vec![0x7fu8; long];
            report[0] = id;
            at_rest(&mut report, sense);
            assert_eq!(report[sticks..sticks + 4], [128; 4]);
            assert_eq!(report[buttons..buttons + 3], [8, 0, 4]);
            assert_eq!(report.iter().filter(|&&b| b == 0xff).count(), 2, "both fingers are up");
        }
    }
}
