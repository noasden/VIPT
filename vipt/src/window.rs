//! The menu of F1: a small window of our own over the game's, so that no host has to draw it.
//!
//! While it is open it has the keyboard and the mouse, and the game gets neither. It closes with F1, Escape or a click on the game.
use crate::full_pt::menu::{self, PROFILES, Status};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::*};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

static OPEN: AtomicBool = AtomicBool::new(false);
static GAME: AtomicIsize = AtomicIsize::new(0);
/// Where the mouse was last seen over the menu.
static MOUSE: AtomicIsize = AtomicIsize::new(isize::MIN);
/// The row the keys are on.
static ROW: AtomicUsize = AtomicUsize::new(0);

const WIDE: i32 = 560;
const TALL: i32 = 452;
const EDGE: i32 = 28;
const LINE: i32 = 52;
const FIRST: i32 = 92;
/// On or off, the four profiles, side by side.
const ROWS: usize = 6;

/// The menu has the keys. The host gives the game all that are down while any window of its program is in front,
/// and the menu is one: with it open the arrows also took out the player's phone.
static KEYS_ARE_OURS: AtomicBool = AtomicBool::new(false);
static KEY_STATE: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn key_state(key: i32) -> i16 {
    if KEYS_ARE_OURS.load(Relaxed) {
        return 0;
    }
    // SAFETY: Windows' own function, with the host's argument.
    unsafe {
        let old: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(KEY_STATE.load(Relaxed));
        old(key)
    }
}

/// F1, F2 and F4 are looked at from a thread of ours, for as long as the program runs.
pub fn begin() {
    if let Some(module) = crate::watch::module() {
        // SAFETY: the host's own module; ours takes the same argument.
        let kept = unsafe { crate::hook::import(module, "user32.dll", "GetAsyncKeyState", key_state as *const () as usize, &KEY_STATE) };
        tracing::info!(kept, "the menu keeps its keys from the game");
    }
    let _ = std::thread::Builder::new().name("vipt-menu".into()).spawn(run);
}
fn down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: reads the state of one key.
    unsafe { GetAsyncKeyState(i32::from(key.0)) as u16 & 0x8000 != 0 }
}
/// The game's window, if it is the one in front.
fn game() -> Option<HWND> {
    let mut process = 0;
    // SAFETY: plain queries; no window at all gives process 0.
    unsafe {
        let front = GetForegroundWindow();
        let thread = GetWindowThreadProcessId(front, Some(&mut process));
        (process == std::process::id() && thread != GetCurrentThreadId()).then_some(front)
    }
}
fn run() {
    // SAFETY: a window of this thread, whose messages are taken below.
    let window = unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(messages), hInstance: module.into(), lpszClassName: w!("VIPT menu"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, w!("VIPT menu"), w!("VIPT"), WS_POPUP, 0, 0, WIDE, TALL, None, None, Some(module.into()), None)
    };
    let window = match window {
        Ok(window) => window,
        Err(e) => {
            tracing::warn!(%e, "the menu's window could not be made: F2, F4 and settings.txt still work");
            HWND::default()
        }
    };
    let keys = [VK_F1, VK_F2, VK_F4];
    let mut held = [false; 3];
    let mut ticks = 0u32;
    loop {
        // SAFETY: messages of this thread's window.
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        // (Those that closed it stay ours until they are up: the game would take them for its own.)
        if !OPEN.load(Relaxed) && KEYS_ARE_OURS.load(Relaxed) && ![VK_F1, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_UP, VK_DOWN, VK_LBUTTON].into_iter().any(down) {
            KEYS_ARE_OURS.store(false, Relaxed);
        }
        let front = game();
        for (key, held) in keys.into_iter().zip(&mut held) {
            let now = down(key);
            // Alt and F4 close the game: that is not for us.
            // The press of F1 that has just closed the menu is not one to open it.
            let ours = (key != VK_F4 || !down(VK_MENU)) && (key != VK_F1 || !KEYS_ARE_OURS.load(Relaxed));
            if now && !*held && ours && (front.is_some() || OPEN.load(Relaxed) && key != VK_F1) {
                match key {
                    VK_F1 => open(window, front.unwrap_or_default()),
                    VK_F2 => menu::side_by_side(!menu::status().is_some_and(|s| s.split)),
                    _ => menu::turn(!menu::status().is_some_and(|s| s.on)),
                }
            }
            *held = now;
        }
        ticks += 1;
        if OPEN.load(Relaxed) && ticks % 16 == 0 {
            // SAFETY: our window: what it says of the last frames may have changed.
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}
fn scale(window: HWND) -> f32 {
    // SAFETY: our window.
    (unsafe { GetDpiForWindow(window) }).max(96) as f32 / 96.0
}
fn open(window: HWND, over: HWND) {
    if window.is_invalid() || OPEN.swap(true, Relaxed) {
        return;
    }
    KEYS_ARE_OURS.store(true, Relaxed);
    GAME.store(over.0 as isize, Relaxed);
    MOUSE.store(isize::MIN, Relaxed);
    // SAFETY: our window, over the game's, which is of this program too.
    unsafe {
        let mut at = RECT::default();
        let _ = GetWindowRect(over, &mut at);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), at.left, at.top, 1, 1, SWP_NOACTIVATE);
        // Of the picture's height, so that it is as large on a screen of any resolution.
        let s = scale(window).max((at.bottom - at.top) as f32 / 1080.0);
        let (w, h) = ((WIDE as f32 * s) as i32, (TALL as f32 * s) as i32);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), at.left + (40.0 * s) as i32, at.top + (40.0 * s) as i32, w, h, SWP_SHOWWINDOW);
        let _ = SetLayeredWindowAttributes(window, COLORREF(0), 238, LWA_ALPHA);
        let _ = SetForegroundWindow(window);
        let _ = InvalidateRect(Some(window), None, false);
    }
}
fn close(window: HWND) {
    if !OPEN.swap(false, Relaxed) {
        return;
    }
    // SAFETY: our window, and the game's again.
    unsafe {
        let _ = ShowWindow(window, SW_HIDE);
        let _ = SetForegroundWindow(HWND(GAME.load(Relaxed) as *mut _));
    }
}
fn choose(row: usize) {
    match row {
        0 => menu::turn(!menu::status().is_some_and(|s| s.on)),
        1..=4 => menu::take(row - 1),
        _ => menu::side_by_side(!menu::status().is_some_and(|s| s.split)),
    }
}
unsafe extern "system" fn messages(window: HWND, what: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let row_at = |b: LPARAM| {
        // SAFETY: our window.
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(window, &mut r) };
        let y = (b.0 >> 16) as i16 as i32 * TALL / r.bottom.max(1) - FIRST;
        (y >= 0 && y < LINE * ROWS as i32).then_some((y / LINE) as usize)
    };
    // SAFETY: our window, on its own thread.
    unsafe {
        match what {
            WM_PAINT => {
                paint(window);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_KEYDOWN => {
                let row = ROW.load(Relaxed);
                match VIRTUAL_KEY(a.0 as u16) {
                    VK_UP => ROW.store((row + ROWS - 1) % ROWS, Relaxed),
                    VK_DOWN => ROW.store((row + 1) % ROWS, Relaxed),
                    VK_RETURN | VK_SPACE => choose(row),
                    // F1 held from the press that opened it comes again: bit 30.
                    VK_F1 if b.0 & 1 << 30 == 0 => close(window),
                    VK_ESCAPE => close(window),
                    _ => {}
                }
                let _ = InvalidateRect(Some(window), None, false);
            }
            WM_MOUSEMOVE => {
                // (Windows says so too of a mouse that lies still where the menu comes up: the keys keep their row.)
                let was = MOUSE.swap(b.0, Relaxed);
                if was != b.0
                    && was != isize::MIN
                    && let Some(row) = row_at(b)
                    && ROW.swap(row, Relaxed) != row
                {
                    let _ = InvalidateRect(Some(window), None, false);
                }
            }
            WM_LBUTTONDOWN => {
                if let Some(row) = row_at(b) {
                    choose(row);
                    let _ = InvalidateRect(Some(window), None, false);
                }
            }
            WM_ACTIVATE if a.0 & 0xffff == WA_INACTIVE as usize => close(window),
            _ => return DefWindowProcW(window, what, a, b),
        }
    }
    LRESULT(0)
}

const BACK: COLORREF = COLORREF(0x00_10_0d_0b);
const HERE: COLORREF = COLORREF(0x00_2c_26_22);
const WHITE: COLORREF = COLORREF(0x00_f4_f1_ee);
const GREY: COLORREF = COLORREF(0x00_a0_98_92);
const GREEN: COLORREF = COLORREF(0x00_8c_d6_7a);
const AMBER: COLORREF = COLORREF(0x00_5a_b4_f0);

unsafe fn paint(window: HWND) {
    // SAFETY: our window; what is made here is freed here.
    unsafe {
        let mut p = PAINTSTRUCT::default();
        let screen = BeginPaint(window, &mut p);
        let mut all = RECT::default();
        let _ = GetClientRect(window, &mut all);
        let dc = CreateCompatibleDC(Some(screen));
        let picture = CreateCompatibleBitmap(screen, all.right, all.bottom);
        let was = SelectObject(dc, picture.into());
        draw(dc, all, menu::status(), crate::mirrors_are_half(), ROW.load(Relaxed));
        let _ = BitBlt(screen, 0, 0, all.right, all.bottom, Some(dc), 0, 0, SRCCOPY);
        SelectObject(dc, was);
        let _ = DeleteObject(picture.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(window, &p);
    }
}
/// The whole menu, as large as `all`: `now` is what it says, `here` the row the keys are on.
unsafe fn draw(dc: HDC, all: RECT, now: Option<Status>, half: bool, here: usize) {
    // SAFETY: the caller's `dc`; what is made here is freed here.
    unsafe {
        let s = all.right as f32 / WIDE as f32;
        let px = |v: i32| (v as f32 * s).round() as i32;
        let fill = |r: RECT, c: COLORREF| {
            let brush = CreateSolidBrush(c);
            FillRect(dc, &r, brush);
            let _ = DeleteObject(brush.into());
        };
        fill(all, BACK);
        SetBkMode(dc, TRANSPARENT);
        let font = |size: i32, weight: i32| CreateFontW(-px(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let fonts = [font(22, 600), font(16, 600), font(13, 400)];
        let write = |x: i32, y: i32, f: usize, c: COLORREF, text: &str, right: bool| {
            // An empty one has no address that Windows could read: it did all the same, and the game fell.
            if text.is_empty() {
                return;
            }
            SelectObject(dc, fonts[f].into());
            SetTextColor(dc, c);
            let mut text: Vec<u16> = text.encode_utf16().collect();
            let mut r = RECT { left: px(x), top: px(y), right: px(WIDE - EDGE), bottom: px(y + 40) };
            DrawTextW(dc, &mut text, &mut r, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | if right { DT_RIGHT } else { DT_LEFT });
        };
        write(EDGE, 20, 0, WHITE, "VIPT", false);
        write(EDGE, 24, 2, GREY, concat!("Path tracing  ", env!("CARGO_PKG_VERSION")), true);
        let (say, colour) = match now {
            None => ("Not available with this build".to_owned(), AMBER),
            Some(s) if !s.on => ("Off: the game's own light".to_owned(), GREY),
            Some(s) => match s.hindered {
                Some(why) => (why.to_owned(), AMBER),
                None if s.running => (format!("Running: {} path{} a pixel, {} bounces", s.paths, if s.paths == 1 { "" } else { "s" }, s.bounces), GREEN),
                None => ("Waiting for the picture".to_owned(), GREY),
            },
        };
        write(EDGE, 54, 2, colour, &say, false);
        // (a reason why not needs the whole line)
        if let Some([w, h, ow, oh]) = now.filter(|s| s.hindered.is_none()).and_then(|s| s.sizes) {
            write(EDGE, 54, 2, GREY, &format!("{w} x {h} to {ow} x {oh}"), true);
        }
        let (on, split, profile) = now.map_or((false, false, None), |s| (s.on, s.split, s.profile));
        for i in 0..ROWS {
            let y = FIRST + LINE * i as i32;
            if i == here {
                fill(RECT { left: px(EDGE - 12), top: px(y), right: px(WIDE - EDGE + 12), bottom: px(y + LINE - 4) }, HERE);
            }
            let (name, about, state, lit) = match i {
                0 => ("Path tracing", if half && !on { "F4. This build's own mirrors stay at half size until a restart" } else { "F4" }, if on { "On" } else { "Off" }, on),
                5 => ("Compare", "F2: path tracing on the left, the game's own light on the right", if split { "On" } else { "Off" }, split),
                _ => (PROFILES[i - 1].0, PROFILES[i - 1].1, if profile == Some(i - 1) { "Selected" } else { "" }, profile == Some(i - 1)),
            };
            write(EDGE, y + 5, 1, WHITE, name, false);
            write(EDGE, y + 26, 2, GREY, about, false);
            write(EDGE, y + 12, 1, if lit { GREEN } else { GREY }, state, true);
        }
        write(EDGE, FIRST + LINE * ROWS as i32 + 12, 2, GREY, "Arrows and Enter, or the mouse. F1 closes. Kept for the next start.", false);
        // (a font still in use is not freed)
        SelectObject(dc, GetStockObject(SYSTEM_FONT));
        fonts.iter().for_each(|f| { let _ = DeleteObject((*f).into()); });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every state the menu can be in, each row lit: drawn as in the game, without a window. With VIPT_MENU, a
    /// folder, the pictures are kept there.
    #[test]
    fn the_menu_is_drawn_in_every_state() {
        let plain = Status { on: true, running: true, hindered: None, split: false, profile: Some(1), paths: 1, bounces: 6, denoised: true, sizes: Some([1712, 960, 2560, 1440]), busy: None };
        let states = [
            ("none", None),
            ("on", Some(plain)),
            ("off", Some(Status { on: false, running: false, ..plain })),
            ("off-half", Some(Status { on: false, running: false, ..plain })),
            ("waits", Some(Status { running: false, sizes: None, ..plain })),
            ("hindered", Some(Status { running: false, hindered: Some("Ray Reconstruction stopped: turned off, or video memory is full"), ..plain })),
            ("own", Some(Status { profile: None, split: true, paths: 4, bounces: 8, ..plain })),
            ("max", Some(Status { profile: Some(3), ..plain })),
        ];
        let keep = std::env::var_os("VIPT_MENU").map(std::path::PathBuf::from);
        for (name, now) in states {
            for (here, scale) in (0..ROWS).map(|i| (i, 4)).chain([(1, 3), (1, 6)]) {
                let all = RECT { left: 0, top: 0, right: WIDE * scale / 3, bottom: TALL * scale / 3 };
                // SAFETY: made, drawn on, read and freed here.
                let bytes = unsafe {
                    let dc = CreateCompatibleDC(None);
                    let head = BITMAPINFOHEADER { biSize: 40, biWidth: all.right, biHeight: -all.bottom, biPlanes: 1, biBitCount: 32, ..Default::default() };
                    let mut at = std::ptr::null_mut();
                    let picture = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut at, None, 0).unwrap();
                    let was = SelectObject(dc, picture.into());
                    draw(dc, all, now, name == "off-half", here);
                    let _ = GdiFlush();
                    let bytes = std::slice::from_raw_parts(at as *const u8, (all.right * all.bottom * 4) as usize).to_vec();
                    SelectObject(dc, was);
                    let _ = DeleteObject(picture.into());
                    let _ = DeleteDC(dc);
                    bytes
                };
                let bright = bytes.chunks_exact(4).filter(|p| p[1] > 128).count();
                assert!(bright > 500, "{name}, row {here}: nothing to read");
                if let Some(folder) = keep.as_ref().filter(|_| here == 1 && scale == 4) {
                    let mut file = b"BM".to_vec();
                    for v in [54 + bytes.len() as u32, 0, 54, 40, all.right as u32, all.bottom.wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                        file.extend(v.to_le_bytes());
                    }
                    file.extend(&bytes);
                    std::fs::write(folder.join(format!("{name}.bmp")), file).unwrap();
                }
            }
        }
    }
}
