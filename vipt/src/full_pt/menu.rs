//! What the F1 menu shows of the path tracing, and what it changes.

use super::{CONTROL, Control, GATHERED, WHOLE, again, enabled, folder, hindered};
use std::sync::atomic::Ordering::Relaxed;

/// The profiles: a name, a line about it, and what it sets, as `settings.txt` has
/// it. The launcher of the pack has the same four.
pub const PROFILES: [(&str, &str, &str); 4] = [
    ("Light", "Fastest, a little more noise", "samples=1 bounces=3 picks=1 half=1 cells=32 reach=1200 sunreach=1200 restir=1 share=2"),
    ("Normal", "Recommended", "samples=1 bounces=6 picks=1 half=0 cells=48 reach=2000 sunreach=2000 restir=1 share=2"),
    ("High", "Two paths a pixel, more reach", "samples=2 bounces=6 picks=2 half=0 cells=96 reach=2500 sunreach=2500 restir=1 share=2"),
    ("Max", "Four paths, eight bounces", "samples=4 bounces=8 picks=4 half=0 cells=128 reach=3500 sunreach=3500 restir=1 share=2"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub on: bool,
    /// The light of the last frame was ours.
    pub running: bool,
    /// Why it cannot be, although it is on.
    pub hindered: Option<&'static str>,
    pub split: bool,
    /// The sun's shadows are ours.
    pub shadows: bool,
    /// The one whose every value is set, if any.
    pub profile: Option<usize>,
    pub paths: u32,
    pub bounces: u32,
    /// Ray Reconstruction made the last picture.
    pub denoised: bool,
    /// Width and height rendered at, then shown at.
    pub sizes: Option<[u32; 4]>,
    /// How busy the card is, in percent.
    pub busy: Option<f32>,
}

fn with(c: &Control, i: usize) -> Control {
    let mut c = *c;
    c.read(PROFILES[i].2);
    c
}

/// `None` when this run has no path tracing at all.
pub fn status() -> Option<Status> {
    if !enabled() {
        return None;
    }
    let c = *CONTROL.lock().unwrap_or_else(|e| e.into_inner());
    Some(Status {
        on: c.on,
        running: c.on && WHOLE.load(Relaxed) & 1 != 0,
        // (Not asked while it is off: it would make passes and memory for a larger picture.)
        hindered: if c.on { hindered() } else { None },
        split: c.split > 0.0,
        shadows: c.sun > 0.0,
        profile: (0..PROFILES.len()).find(|&i| with(&c, i) == c),
        paths: c.samples,
        bounces: c.bounces,
        denoised: crate::ngx::denoises(),
        sizes: crate::ngx::sizes(),
        busy: None,
    })
}

/// How far over the picture the two halves meet while they are side by side, 0 to 1 (`edgeOf` in instead.hlsl).
/// None over the title's own map and menus: no light is gathered for those, and there are no halves. (`running` is still
/// of the last picture that had some. In milliseconds: longer than a slow frame, or the line would blink.)
pub fn border() -> Option<f32> {
    if crate::ngx::clock().saturating_sub(GATHERED.load(Relaxed)) > 400 {
        return None;
    }
    let split = CONTROL.lock().unwrap_or_else(|e| e.into_inner()).split;
    let [wide, ..] = crate::ngx::sizes().filter(|s| s[0] > 0)?;
    let edge = (split * wide as f32) as u32 & !7;
    (edge > 0 && status().is_some_and(|s| s.running)).then(|| edge as f32 / wide as f32)
}

pub fn turn(on: bool) {
    CONTROL.lock().unwrap_or_else(|e| e.into_inner()).on = on;
    tracing::info!(on, "PT full: menu");
    keep(if on { "on=1" } else { "on=0" });
    if on {
        again();
    }
}

pub fn side_by_side(split: bool) {
    CONTROL.lock().unwrap_or_else(|e| e.into_inner()).split = if split { 0.5 } else { 0.0 };
    tracing::info!(split, "PT full: menu");
}

/// The sun's shadows: by our rays, or as the game makes them.
pub fn shadows(ours: bool) {
    CONTROL.lock().unwrap_or_else(|e| e.into_inner()).sun = f32::from(u8::from(ours));
    tracing::info!(ours, "PT full: menu, the sun's shadows");
    keep(if ours { "sun=1" } else { "sun=0" });
}

/// `text` with the values of `new` in place of its own.
fn merged(text: &str, new: &str) -> String {
    let key = |word: &str| word.split_once('=').map(|(k, _)| k.to_owned());
    let set: Vec<_> = new.split_whitespace().filter_map(key).collect();
    let kept = text.split_whitespace().filter(|w| key(w).is_none_or(|k| !set.contains(&k)));
    kept.chain(new.split_whitespace()).collect::<Vec<_>>().join(" ")
}

/// Takes a profile from the next frame on.
pub fn take(i: usize) {
    let Some((name, _, values)) = PROFILES.get(i) else { return };
    CONTROL.lock().unwrap_or_else(|e| e.into_inner()).read(values);
    tracing::info!(profile = name, "PT full: menu");
    keep(values);
}
/// Writes it into the settings, for the next start too. (They are read again when they change: they must say
/// the same as what is in force.)
fn keep(values: &str) {
    if let Some(path) = folder().map(|d| d.join(crate::SETTINGS))
        && let Err(error) = write(&path, values)
    {
        tracing::warn!(%error, "PT full: settings.txt not written");
    }
}
/// The file is changed whole or not at all: written beside, then put in its place. One that cannot be read as
/// text is kept under another name rather than written over.
fn write(path: &std::path::Path, values: &str) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            std::fs::rename(path, path.with_extension("unreadable.txt"))?;
            tracing::warn!("PT full: settings.txt could not be read: kept aside, and begun anew");
            String::new()
        }
        Err(e) => return Err(e),
    };
    let beside = path.with_extension("new");
    std::fs::write(&beside, merged(&text, values))?;
    // (Someone else may be reading it at this instant.)
    for _ in 0..20 {
        if std::fs::rename(&beside, path).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::fs::rename(&beside, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_differ_and_the_usual_one_is_how_it_starts() {
        assert_eq!(with(&Control::START, 1), Control::START);
        for i in 0..PROFILES.len() {
            let c = with(&Control::START, i);
            assert_eq!((0..PROFILES.len()).find(|&j| with(&c, j) == c), Some(i));
        }
    }

    #[test]
    fn a_file_is_changed_whole_and_an_unreadable_one_is_kept() {
        let folder = std::env::temp_dir().join(format!("vipt-settings-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("settings.txt");
        write(&path, "on=1").unwrap();
        write(&path, "frames=1").unwrap();
        write(&path, "on=0 mine=7").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "frames=1 on=0 mine=7");
        std::fs::write(&path, [0xffu8, 0xfe, 0x80]).unwrap();
        write(&path, "on=1").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "on=1");
        assert_eq!(std::fs::read(folder.join("settings.unreadable.txt")).unwrap(), [0xff, 0xfe, 0x80]);
        assert!(!folder.join("settings.new").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_profile_leaves_the_rest_of_the_file() {
        assert_eq!(merged("wet=1.1 samples=1\r\nreload=3", "samples=4 picks=2"), "wet=1.1 reload=3 samples=4 picks=2");
        assert_eq!(merged("", "samples=4"), "samples=4");
    }
}
