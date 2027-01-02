//! The menu of F1: a small window of our own over the game's, so that no host has to draw it.
//!
//! While it is open it has the keyboard and the mouse, and the game gets neither, nor its controllers. It closes with F1, Escape or a click on the game.
//!
//! The line between the halves of F2 is a window too: drawn into the light it went through Ray Reconstruction and the generated
//! pictures, and left a trail.
use crate::full_pt::menu::{self, PROFILES, Status};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::*};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};
use windows_numerics::{Matrix3x2, Vector2};

static OPEN: AtomicBool = AtomicBool::new(false);
static GAME: AtomicIsize = AtomicIsize::new(0);
/// Where the mouse was last seen over the menu.
static MOUSE: AtomicIsize = AtomicIsize::new(isize::MIN);
/// The row the keys are on.
static ROW: AtomicUsize = AtomicUsize::new(0);

/// The panel, and how far its shadow goes around it.
// (The longest reason why not, that no video memory is left, is 442 wide: its line has 444.)
const WIDE: f32 = 540.0;
const TALL: f32 = 576.0;
const AROUND: f32 = 28.0;
const EDGE: f32 = 20.0;
/// On or off, the four profiles, the sun's shadows, side by side: where each row begins and ends.
const AT: [(f32, f32); ROWS] = [(138.0, 194.0), (232.0, 274.0), (274.0, 316.0), (316.0, 358.0), (358.0, 400.0), (410.0, 466.0), (466.0, 522.0)];
const ROWS: usize = 7;
/// Something the menu shows has changed.
static CHANGED: AtomicBool = AtomicBool::new(false);

/// The menu has the keys. The host gives the game all that are down while any window of its program is in front,
/// and the menu is one: with it open the arrows also took out the player's phone.
static KEYS_ARE_OURS: AtomicBool = AtomicBool::new(false);
/// (And the controllers: `pads.rs`.)
pub fn keys_are_ours() -> bool {
    KEYS_ARE_OURS.load(Relaxed)
}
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
        tracing::info!(kept, xinput = crate::pads::xinput(), "the menu keeps its keys from the game");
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
        CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, w!("VIPT menu"), w!("VIPT"), WS_POPUP, 0, 0, 1, 1, None, None, Some(module.into()), None)
    };
    let window = match window {
        Ok(window) => window,
        Err(e) => {
            tracing::warn!(%e, "the menu's window could not be made: F2, F4 and settings.txt still work");
            HWND::default()
        }
    };
    let line = line();
    let mut lies = None;
    let keys = [VK_F1, VK_F2, VK_F4];
    let mut held = [false; 3];
    let mut ticks = 0u32;
    let mut look = Look::default();
    let mut pen: Option<Pen> = None;
    let mut fails = 0u32;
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
        // (With the menu open that one is in front.)
        let over = front.or_else(|| OPEN.load(Relaxed).then(|| HWND(GAME.load(Relaxed) as *mut _)));
        let to = menu::border().and_then(|at| between(over?, at));
        if to != lies {
            lies = to;
            lay(line, window, to);
        }
        if !OPEN.load(Relaxed) {
            // (And three tries more at the next F1: without them it came up unseen and kept the keys.)
            (look, fails) = (Look::default(), 0);
        } else if fails < 3 {
            let now = menu::status();
            let moved = look.towards(now, ROW.load(Relaxed));
            // (What it says of the last frames may have changed: four times a second.)
            if CHANGED.swap(false, Relaxed) || moved || ticks % 16 == 0 {
                if pen.is_none() {
                    pen = Pen::new().inspect_err(|e| tracing::warn!(%e, "the menu cannot be drawn: F2, F4 and settings.txt still work")).ok();
                }
                if pen.as_mut().is_none_or(|pen| pen.show(window, now, &look).inspect_err(|e| tracing::warn!(%e, "the menu was not drawn")).is_err()) {
                    pen = None;
                    fails += 1;
                    if fails == 3 {
                        close(window);
                    }
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}
/// The line between the two halves: white, over the finished picture; the mouse goes through it. It never has the keys.
fn line() -> HWND {
    // SAFETY: a window of this thread; its class says how it is filled.
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(plain), hInstance: module.into(), lpszClassName: w!("VIPT line"), hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0), ..Default::default() };
        RegisterClassW(&class);
        let how = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
        let made = CreateWindowExW(how, w!("VIPT line"), w!("VIPT"), WS_POPUP, 0, 0, 1, 1, None, None, Some(module.into()), None);
        let shown = made.and_then(|line| SetLayeredWindowAttributes(line, COLORREF(0), 255, LWA_ALPHA).map(|()| line));
        shown.inspect_err(|e| tracing::warn!(%e, "no line between the two halves")).unwrap_or_default()
    }
}
unsafe extern "system" fn plain(window: HWND, what: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    // SAFETY: Windows' own answer to each message.
    unsafe { DefWindowProcW(window, what, a, b) }
}
/// Where it lies over the game's picture: left, top, width, height.
fn between(game: HWND, at: f32) -> Option<[i32; 4]> {
    let (mut size, mut corner) = (RECT::default(), POINT::default());
    // SAFETY: plain questions about the game's window.
    unsafe {
        GetClientRect(game, &mut size).ok()?;
        ClientToScreen(game, &mut corner).ok().ok()?;
    }
    let thick = (size.bottom / 720).max(1);
    (size.right > 0 && size.bottom > 0).then(|| [corner.x + (at * size.right as f32).round() as i32 - thick, corner.y, thick, size.bottom])
}
fn lay(line: HWND, menu: HWND, at: Option<[i32; 4]>) {
    // SAFETY: our window; below the menu, which may lie over it.
    unsafe {
        let _ = match at {
            _ if line.is_invalid() => return,
            Some([x, y, wide, high]) => SetWindowPos(line, Some(if menu.is_invalid() { HWND_TOPMOST } else { menu }), x, y, wide, high, SWP_NOACTIVATE | SWP_SHOWWINDOW),
            None => SetWindowPos(line, None, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_HIDEWINDOW),
        };
    }
}
/// How many pixels the first screen shows, whatever Windows tells this program of their scale.
pub fn screen() -> Option<[u32; 2]> {
    let mut now = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: a plain question; no name stands for the first screen.
    let known = unsafe { EnumDisplaySettingsW(windows::core::PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut now) }.as_bool();
    known.then_some([now.dmPelsWidth, now.dmPelsHeight])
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
        // Never higher than the game's own window: with Windows at 150 % one of 720 lines cut off the last row.
        let tall = (at.bottom - at.top) as f32;
        let s = scale(window).max(tall / 1080.0).min((tall / (TALL + 60.0)).max(1.0));
        let (w, h) = (((WIDE + 2.0 * AROUND) * s) as i32, ((TALL + 2.0 * AROUND) * s) as i32);
        let from = ((40.0 - AROUND) * s) as i32;
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), at.left + from, at.top + from, w, h, SWP_NOACTIVATE);
    }
    CHANGED.store(true, Relaxed);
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
        // (Without path tracing they are the game's either way.)
        5 => {
            if let Some(s) = menu::status().filter(|s| s.on) {
                menu::shadows(!s.shadows);
            }
        }
        _ => menu::side_by_side(!menu::status().is_some_and(|s| s.split)),
    }
}
unsafe extern "system" fn messages(window: HWND, what: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let row_at = |b: LPARAM| {
        // SAFETY: our window.
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(window, &mut r) };
        let s = r.right.max(1) as f32 / (WIDE + 2.0 * AROUND);
        let (x, y) = (b.0 as i16 as f32 / s - AROUND, (b.0 >> 16) as i16 as f32 / s - AROUND);
        AT.iter().position(|&(top, end)| y >= top && y < end && x >= EDGE && x < WIDE - EDGE)
    };
    // SAFETY: our window, on its own thread.
    unsafe {
        match what {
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
                CHANGED.store(true, Relaxed);
            }
            WM_MOUSEMOVE => {
                // (Windows says so too of a mouse that lies still where the menu comes up: the keys keep their row.)
                let was = MOUSE.swap(b.0, Relaxed);
                if was != b.0
                    && was != isize::MIN
                    && let Some(row) = row_at(b)
                {
                    ROW.store(row, Relaxed);
                }
            }
            WM_LBUTTONDOWN => {
                if let Some(row) = row_at(b) {
                    ROW.store(row, Relaxed);
                    choose(row);
                    CHANGED.store(true, Relaxed);
                }
            }
            WM_ACTIVATE if a.0 & 0xffff == WA_INACTIVE as usize => close(window),
            _ => return DefWindowProcW(window, what, a, b),
        }
    }
    LRESULT(0)
}

/// Red, green and blue as they are written, and how much of what lies behind it hides.
type Colour = (u32, f32);
const BACK: Colour = (0x141617, 0.97);
const CARD: Colour = (0x1d2022, 1.0);
const HERE: Colour = (0x2a2e31, 1.0);
/// Thin lines and the edges of keys.
const RIM: Colour = (0xffffff, 0.09);
const TRACK: Colour = (0x3b4145, 1.0);
const WHITE: Colour = (0xf1f3f4, 1.0);
const GREY: Colour = (0x9ba2a8, 1.0);
const GREEN: Colour = (0x7ad68c, 1.0);
const AMBER: Colour = (0xf0b45a, 1.0);
/// The mark's own: where its light ends.
const CORAL: Colour = (0xff8f86, 1.0);
fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    let part = |shift: u32| {
        let (a, b) = ((a.0 >> shift & 255) as f32, (b.0 >> shift & 255) as f32);
        ((a + (b - a) * t).round() as u32) << shift
    };
    (part(16) | part(8) | part(0), a.1 + (b.1 - a.1) * t)
}

/// What moves in the menu, each from 0 to 1: a switch does not jump, it goes over.
#[derive(Clone, Copy, Default)]
struct Look {
    seen: f32,
    on: f32,
    split: f32,
    shadows: f32,
    rows: [f32; ROWS],
    taken: [f32; 4],
}
impl Look {
    fn of(now: Option<Status>, here: usize) -> Look {
        let (on, split, shadows, profile) = now.map_or((false, false, false, None), |s| (s.on, s.split, s.shadows, s.profile));
        let one = |yes: bool| f32::from(u8::from(yes));
        Look { seen: 1.0, on: one(on), split: one(split), shadows: one(shadows), rows: std::array::from_fn(|i| one(i == here)), taken: std::array::from_fn(|i| one(profile == Some(i))) }
    }
    /// One step of the way; whether anything has moved.
    fn towards(&mut self, now: Option<Status>, here: usize) -> bool {
        let to = Look::of(now, here);
        // It comes up as it is: only what the player changes then moves.
        if self.seen == 0.0 {
            *self = Look { seen: 0.25, ..to };
            return true;
        }
        let mut moved = false;
        let mut step = |v: &mut f32, to: f32| {
            if *v != to {
                moved = true;
                *v += (to - *v) * 0.35;
                if (to - *v).abs() < 0.02 {
                    *v = to;
                }
            }
        };
        step(&mut self.seen, to.seen);
        step(&mut self.on, to.on);
        step(&mut self.split, to.split);
        step(&mut self.shadows, to.shadows);
        self.rows.iter_mut().zip(to.rows).for_each(|(v, to)| step(v, to));
        self.taken.iter_mut().zip(to.taken).for_each(|(v, to)| step(v, to));
        moved
    }
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Middle,
    Right,
}
/// A picture of our own that Direct2D draws on, on the processor: Windows makes a Direct3D 11 device of its own for it (WARP),
/// none on the graphics card.
struct Pen {
    on: ID2D1DCRenderTarget,
    mark: ID2D1PathGeometry,
    fonts: [IDWriteTextFormat; 4],
    dc: HDC,
    picture: HBITMAP,
    was: HGDIOBJ,
    size: (i32, i32),
    /// (Only the test reads it.)
    #[allow(dead_code)]
    bits: *mut u8,
}
const TITLE: usize = 0;
const NAME: usize = 1;
const TEXT: usize = 2;
const SMALL: usize = 3;
/// The mark in a square of 36: VI, and PT a step below it, heavy, wide and leaning, the I over the P.
/// Drawn, not written: no font that it needs could be missing.
fn mark(make: &ID2D1Factory) -> Result<ID2D1PathGeometry> {
    const HIGH: f32 = 16.6;
    const LEAN: f32 = 0.24;
    let (a, b, c, d) = (1.1, 1.1 + HIGH, 1.7 + HIGH, 1.7 + 2.0 * HIGH);
    // SAFETY: plain calls on outlines of our own, closed below.
    unsafe {
        let whole = make.CreatePathGeometry()?;
        let sink = whole.Open()?;
        // (What lies inside of two outlines is a hole: the eye of the P.)
        sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
        let lines = |points: &[(f32, f32)], curves: &[[(f32, f32); 3]], after: &[(f32, f32)]| {
            let at = |&(x, y): &(f32, f32)| Vector2 { X: x + (d - y) * LEAN, Y: y };
            sink.BeginFigure(at(&points[0]), D2D1_FIGURE_BEGIN_FILLED);
            points[1..].iter().for_each(|p| sink.AddLine(at(p)));
            curves.iter().for_each(|[p, q, r]| sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: at(p), point2: at(q), point3: at(r) }));
            after.iter().for_each(|p| sink.AddLine(at(p)));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        };
        lines(&[(-7.4, a), (-0.26, a), (2.05, a + HIGH * 0.62), (4.36, a), (11.5, a), (5.9, b), (-1.8, b)], &[], &[]);
        lines(&[(12.1, a), (19.1, a), (19.1, b), (12.1, b)], &[], &[]);
        let bowl = [[(16.82, c), (18.8, c + 2.11), (18.8, c + 5.67)], [(18.8, c + 9.22), (16.56, c + 11.33), (12.67, c + 11.33)]];
        lines(&[(3.6, c), (12.87, c)], &bowl, &[(9.8, c + 11.33), (9.8, d), (3.6, d)]);
        let eye = [[(13.53, c + 4.08), (13.93, c + 4.74), (13.93, c + 5.67)], [(13.93, c + 6.59), (13.53, c + 7.25), (12.34, c + 7.25)]];
        lines(&[(9.7, c + 4.08), (12.34, c + 4.08)], &eye, &[(9.7, c + 7.25)]);
        let bar = c + 4.74;
        lines(&[(19.15, c), (32.75, c), (32.75, bar), (29.05, bar), (29.05, d), (22.85, d), (22.85, bar), (19.15, bar)], &[], &[]);
        sink.Close()?;
        Ok(whole)
    }
}
impl Pen {
    fn new() -> Result<Pen> {
        // SAFETY: plain calls; what they make frees itself, the picture in `drop`.
        unsafe {
            let make: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let on = make.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
            let mark = mark(&make)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font = |size: f32, weight: DWRITE_FONT_WEIGHT| -> Result<IDWriteTextFormat> {
                let font = write.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
                font.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                font.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                font.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &write.CreateEllipsisTrimmingSign(&font)?)?;
                Ok(font)
            };
            let fonts = [font(15.5, DWRITE_FONT_WEIGHT_BOLD)?, font(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?, font(12.5, DWRITE_FONT_WEIGHT_NORMAL)?, font(11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?];
            Ok(Pen { on, mark, fonts, dc: CreateCompatibleDC(None), picture: HBITMAP::default(), was: HGDIOBJ::default(), size: (0, 0), bits: std::ptr::null_mut() })
        }
    }
    /// The picture as large as the window.
    fn fit(&mut self, size: (i32, i32)) -> Result<()> {
        if size == self.size {
            return Ok(());
        }
        // SAFETY: our own picture; the one before it is freed once nothing holds it.
        unsafe {
            let head = BITMAPINFOHEADER { biSize: 40, biWidth: size.0, biHeight: -size.1, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let picture = CreateDIBSection(Some(self.dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(self.dc, picture.into());
            if self.picture.is_invalid() {
                self.was = old;
            } else {
                let _ = DeleteObject(self.picture.into());
            }
            (self.picture, self.size, self.bits) = (picture, size, bits.cast());
            self.on.BindDC(self.dc, &RECT { left: 0, top: 0, right: size.0, bottom: size.1 })
        }
    }
    fn show(&mut self, window: HWND, now: Option<Status>, look: &Look) -> Result<()> {
        let mut r = RECT::default();
        // SAFETY: our window and our picture.
        unsafe {
            GetClientRect(window, &mut r)?;
            self.fit((r.right.max(1), r.bottom.max(1)))?;
            self.draw(now, crate::mirrors_are_half(), look)?;
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (look.seen * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            UpdateLayeredWindow(window, None, None, Some(&SIZE { cx: r.right, cy: r.bottom }), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA)?;
            // (Not before: until here Windows would show the picture of the last time, or take the keys for a window without one.)
            if !IsWindowVisible(window).as_bool() {
                let _ = ShowWindow(window, SW_SHOW);
                let _ = SetForegroundWindow(window);
            }
        }
        Ok(())
    }
    fn brush(&self, (rgb, a): Colour) -> Result<ID2D1SolidColorBrush> {
        let part = |shift: u32| (rgb >> shift & 255) as f32 / 255.0;
        // SAFETY: a brush of this picture's.
        unsafe { self.on.CreateSolidColorBrush(&D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a }, None) }
    }
    /// A box with round corners: left, top, right, bottom.
    fn fill(&self, at: [f32; 4], corner: f32, c: Colour) -> Result<()> {
        let [left, top, right, bottom] = at;
        // SAFETY: between BeginDraw and EndDraw, as all below.
        unsafe { self.on.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left, top, right, bottom }, radiusX: corner, radiusY: corner }, &self.brush(c)?) }
        Ok(())
    }
    /// Its edge, inside of it.
    fn edge(&self, at: [f32; 4], corner: f32, c: Colour, thick: f32) -> Result<()> {
        let h = thick * 0.5;
        let rect = D2D_RECT_F { left: at[0] + h, top: at[1] + h, right: at[2] - h, bottom: at[3] - h };
        // SAFETY: as above.
        unsafe { self.on.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: corner - h, radiusY: corner - h }, &self.brush(c)?, thick, None) }
        Ok(())
    }
    /// What belongs together, on a ground of its own.
    fn card(&self, at: [f32; 4]) -> Result<()> {
        self.fill(at, 10.0, CARD)?;
        self.edge(at, 10.0, (0xffffff, 0.045), 1.0)
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Colour) -> Result<()> {
        self.fill([x - r, y - r, x + r, y + r], r, c)
    }
    /// One line of text, in the middle of the height of its box.
    fn write(&self, at: [f32; 4], font: usize, side: Side, c: Colour, text: &str) -> Result<()> {
        let text: Vec<u16> = text.encode_utf16().collect();
        // (Nothing to write has no address that Windows could read.)
        if text.is_empty() {
            return Ok(());
        }
        let side = match side {
            Side::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            Side::Middle => DWRITE_TEXT_ALIGNMENT_CENTER,
            Side::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        let [left, top, right, bottom] = at;
        // SAFETY: as above.
        unsafe {
            self.fonts[font].SetTextAlignment(side)?;
            self.on.DrawText(&text, &self.fonts[font], &D2D_RECT_F { left, top, right, bottom }, &self.brush(c)?, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
        Ok(())
    }
    /// The name of a key on a small key.
    fn key(&self, x: f32, middle: f32, wide: f32, text: &str) -> Result<()> {
        let at = [x, middle - 9.0, x + wide, middle + 9.0];
        self.fill(at, 4.0, (0xffffff, 0.05))?;
        self.edge(at, 4.0, (0xffffff, 0.13), 1.0)?;
        self.write([at[0], at[1] - 1.0, at[2], at[3]], SMALL, Side::Middle, GREY, text)
    }
    fn switch(&self, right: f32, middle: f32, t: f32) -> Result<()> {
        let left = right - 38.0;
        self.fill([left, middle - 11.0, right, middle + 11.0], 11.0, mix(TRACK, GREEN, t))?;
        self.dot(left + 11.0 + 16.0 * t, middle, 7.5, mix((0xb4babf, 1.0), (0xffffff, 1.0), t))
    }
    /// How the menu's own units lie on the picture, moved by so much.
    fn place(&self, x: f32, y: f32) {
        let s = self.size.0 as f32 / (WIDE + 2.0 * AROUND);
        // SAFETY: this picture.
        unsafe { self.on.SetTransform(&Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: (AROUND + x) * s, M32: (AROUND + y) * s }) };
    }
    /// Over from one colour to the other, on the way between two places.
    fn fade(&self, from: (Vector2, Colour), to: (Vector2, Colour)) -> Result<ID2D1LinearGradientBrush> {
        let stop = |position: f32, (rgb, a): Colour| {
            let part = |shift: u32| (rgb >> shift & 255) as f32 / 255.0;
            D2D1_GRADIENT_STOP { position, color: D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a } }
        };
        // SAFETY: a brush of this picture's.
        unsafe {
            let stops = self.on.CreateGradientStopCollection(&[stop(0.0, from.1), stop(1.0, to.1)], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            self.on.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: from.0, endPoint: to.0 }, None, &stops)
        }
    }
    fn draw(&self, now: Option<Status>, half: bool, look: &Look) -> Result<()> {
        // SAFETY: this picture, from here to EndDraw.
        unsafe {
            self.on.BeginDraw();
            self.on.Clear(Some(&D2D1_COLOR_F::default()));
            self.on.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        self.place(0.0, 0.0);
        let done = self.lines(now, half, look);
        // SAFETY: as above; whatever failed, the picture is given back.
        unsafe { self.on.EndDraw(None, None) }?;
        done
    }
    fn lines(&self, now: Option<Status>, half: bool, look: &Look) -> Result<()> {
        // Its shadow: many thin ones, each a little wider.
        for i in 0..14 {
            let far = i as f32 * 1.7;
            self.fill([-far, 6.0 - far, WIDE + far, TALL + 6.0 + far * 0.9], 14.0 + far, (0x000000, 0.035))?;
        }
        let all = [0.0, 0.0, WIDE, TALL];
        self.fill(all, 14.0, BACK)?;
        self.edge(all, 14.0, RIM, 1.0)?;
        let (left, right) = (EDGE, WIDE - EDGE);

        // The mark, from white to coral across all four letters.
        let light = self.fade((Vector2 { X: 8.0, Y: 8.0 }, (0xffffff, 1.0)), (Vector2 { X: 33.0, Y: 33.0 }, CORAL))?;
        self.place(left - 0.5, 20.0);
        // SAFETY: between BeginDraw and EndDraw.
        unsafe { self.on.FillGeometry(&self.mark, &light, None) };
        self.place(0.0, 0.0);
        self.write([left + 50.0, 20.0, right - 80.0, 55.0], TITLE, Side::Left, (0xffffff, 1.0), "Path Traced Global Illumination")?;
        self.write([left, 20.0, right, 56.0], TEXT, Side::Right, GREY, concat!("Version ", env!("CARGO_PKG_VERSION")))?;

        // What it does now.
        let (state, say, colour) = match now {
            None => ("Not available", "This build's own path tracing is on: turn it off to use this one".to_owned(), AMBER),
            Some(s) if !s.on => ("Off", "The game's own light".to_owned(), GREY),
            Some(s) => match s.hindered {
                // (Amber asks something of the player; what only takes time does not.)
                Some(why) if why.starts_with("Waiting") || why.starts_with("Getting") => ("One moment", why.to_owned(), GREY),
                Some(why) => ("Not running", why.to_owned(), AMBER),
                None if s.running => ("Running", format!("{} path{} a pixel, {} bounces", s.paths, if s.paths == 1 { "" } else { "s" }, s.bounces), GREEN),
                None => ("One moment", "Waiting for the picture".to_owned(), GREY),
            },
        };
        self.card([left, 72.0, right, 128.0])?;
        self.dot(left + 21.0, 100.0, 9.0, (colour.0, 0.18))?;
        self.dot(left + 21.0, 100.0, 4.0, colour)?;
        self.write([left + 42.0, 79.0, right - 14.0, 101.0], NAME, Side::Left, if state == "One moment" { WHITE } else { colour }, state)?;
        self.write([left + 42.0, 99.0, right - 14.0, 119.0], TEXT, Side::Left, GREY, &say)?;
        // (a reason why not needs the whole line)
        if let Some(s) = now.filter(|s| s.on && s.hindered.is_none())
            && let Some([w, h, ow, oh]) = s.sizes
        {
            self.write([left, 79.0, right - 16.0, 101.0], TEXT, Side::Right, GREY, &format!("{w} \u{d7} {h}  \u{2192}  {ow} \u{d7} {oh}"))?;
            self.write([left, 99.0, right - 16.0, 119.0], TEXT, Side::Right, GREY, if s.denoised { "Ray Reconstruction" } else { "" })?;
        }

        self.write([left + 2.0, 206.0, right, 226.0], SMALL, Side::Left, GREY, "Profile")?;
        if now.is_some_and(|s| s.profile.is_none()) {
            self.write([left, 206.0, right - 2.0, 226.0], SMALL, Side::Right, GREY, "Your own settings")?;
        }
        for (top, end) in [AT[0], (AT[1].0, AT[4].1), (AT[5].0, AT[6].1)] {
            self.card([left, top, right, end])?;
        }
        for (i, from) in [(2, 46.0), (3, 46.0), (4, 46.0), (6, 18.0)] {
            self.fill([left + from, AT[i].0, right - 16.0, AT[i].0 + 1.0], 0.0, (0xffffff, 0.05))?;
        }
        let on = now.is_some_and(|s| s.on);
        let light = if half && !on {
            "This build's own reflections stay at half size until a restart"
        } else if on && crate::full_pt::unplaced() {
            "The reflections are the game's: ours found no way in here"
        } else {
            "Light, lamps and reflections"
        };
        let shade = match now {
            Some(s) if !s.on => "With Path Tracing GI only",
            Some(s) if !s.shadows => "The sun's shadows are the game's own",
            _ => "The sun's shadows, by rays",
        };
        for (i, (top, end)) in AT.into_iter().enumerate() {
            let (middle, lit) = ((top + end) * 0.5, look.rows[i]);
            if lit > 0.0 {
                self.fill([left + 4.0, top + 4.0, right - 4.0, end - 4.0], 7.0, (HERE.0, lit))?;
                self.fill([left + 4.0, middle - 9.0, left + 7.0, middle + 9.0], 1.5, (WHITE.0, lit))?;
            }
            if let 1..=4 = i {
                // (Without path tracing the profiles change nothing that is seen.)
                let (name, about, _) = PROFILES[i - 1];
                let (t, x) = (look.taken[i - 1], left + 25.0);
                let taken = mix(GREY, WHITE, look.on);
                self.edge([x - 8.0, middle - 8.0, x + 8.0, middle + 8.0], 8.0, mix((0x6b7379, 1.0), taken, t), 1.5)?;
                if t > 0.0 {
                    self.dot(x, middle, 4.0 * t, (taken.0, t))?;
                }
                self.write([left + 46.0, top - 1.0, left + 130.0, end - 1.0], NAME, Side::Left, mix(GREY, WHITE, look.on), name)?;
                self.write([left + 118.0, top, right - 16.0, end], TEXT, Side::Left, GREY, about)?;
                continue;
            }
            let (name, key, about, t) = match i {
                0 => ("Path Tracing GI", "F4", light, look.on),
                5 => ("Path Traced Shadows", "", shade, look.on * look.shadows),
                _ => ("Compare", "F2", "The game's own light on the left, path tracing on the right", look.split),
            };
            self.write([left + 18.0, top + 8.0, right - 90.0, top + 29.0], NAME, Side::Left, if i == 5 { mix(GREY, WHITE, look.on) } else { WHITE }, name)?;
            self.write([left + 18.0, top + 28.0, right - 90.0, top + 48.0], TEXT, Side::Left, GREY, about)?;
            if !key.is_empty() {
                self.key(right - 90.0, middle, 26.0, key)?;
            }
            self.switch(right - 16.0, middle, t)?;
        }

        let mut x = left;
        for (key, wide, does, room) in [("\u{2191}", 20.0, "", 4.0), ("\u{2193}", 20.0, "Move", 50.0), ("Enter", 40.0, "Change", 62.0), ("F1", 26.0, "Close", 50.0)] {
            self.key(x, 550.0, wide, key)?;
            self.write([x + wide + 8.0, 540.0, right, 559.0], TEXT, Side::Left, GREY, does)?;
            x += wide + room;
        }
        Ok(())
    }
}
impl Drop for Pen {
    fn drop(&mut self) {
        // SAFETY: made by `new` and `fit`, and nothing draws any more.
        unsafe {
            if !self.picture.is_invalid() {
                SelectObject(self.dc, self.was);
                let _ = DeleteObject(self.picture.into());
            }
            let _ = DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every state the menu can be in, each row lit: drawn as in the game, without a window. With VIPT_MENU, a
    /// folder, the pictures are kept there, over a plain ground.
    #[test]
    fn the_menu_is_drawn_in_every_state() {
        let plain = Status { on: true, running: true, hindered: None, split: false, shadows: true, profile: Some(1), paths: 1, bounces: 6, denoised: true, sizes: Some([1712, 960, 2560, 1440]), busy: None };
        let states = [
            ("none", None),
            ("on", Some(plain)),
            ("off", Some(Status { on: false, running: false, ..plain })),
            ("off-half", Some(Status { on: false, running: false, ..plain })),
            ("waits", Some(Status { running: false, sizes: None, ..plain })),
            ("getting", Some(Status { running: false, hindered: Some("Getting ready for this picture size: a minute or two the first time"), ..plain })),
            ("long", Some(Status { running: false, hindered: Some("This takes too long: restart the game, it then starts with this picture size"), ..plain })),
            ("hindered", Some(Status { running: false, hindered: Some("The graphics card refused a step: F4 twice to retry, or update its driver"), ..plain })),
            ("own", Some(Status { profile: None, split: true, shadows: false, paths: 4, bounces: 8, ..plain })),
            ("max", Some(Status { profile: Some(3), ..plain })),
        ];
        let keep = std::env::var_os("VIPT_MENU").map(std::path::PathBuf::from);
        let mut pen = Pen::new().unwrap();
        for (name, now) in states {
            for (here, scale) in (0..ROWS).map(|i| (i, 4)).chain([(1, 3), (1, 6)]) {
                let size = ((WIDE + 2.0 * AROUND) as i32 * scale / 3, (TALL + 2.0 * AROUND) as i32 * scale / 3);
                pen.fit(size).unwrap();
                pen.draw(now, name == "off-half", &Look::of(now, here)).unwrap();
                // SAFETY: the picture just drawn, as large as it was made.
                let mut bytes = unsafe {
                    let _ = GdiFlush();
                    std::slice::from_raw_parts(pen.bits, (size.0 * size.1 * 4) as usize).to_vec()
                };
                let bright = bytes.chunks_exact(4).filter(|p| p[1] > 128).count();
                assert!(bright > 500, "{name}, row {here}: nothing to read");
                assert_eq!(bytes[3], 0, "{name}: the shadow is cut off");
                for p in bytes.chunks_exact_mut(4) {
                    let left = 255 - u32::from(p[3]);
                    for (v, ground) in p.iter_mut().zip([150u32, 128, 104]) {
                        *v = (u32::from(*v) + ground * left / 255).min(255) as u8;
                    }
                }
                if let Some(folder) = keep.as_ref().filter(|_| here == usize::from(name != "off") && scale == 4) {
                    let mut file = b"BM".to_vec();
                    for v in [54 + bytes.len() as u32, 0, 54, 40, size.0 as u32, size.1.wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                        file.extend(v.to_le_bytes());
                    }
                    file.extend(&bytes);
                    std::fs::write(folder.join(format!("{name}.bmp")), file).unwrap();
                }
            }
        }
    }
}
