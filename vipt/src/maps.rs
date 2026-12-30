//! Reads from the build itself what the registers of its programs hold.
//!
//! Every host of this family keeps each program it translates in its cache, and behind the program the map it
//! made: which entry of which of the title's tables lies in which register (`shader_cache.rs` of VODKA). The
//! file is there before the pipeline is made, at the very first start too. A program that the host replaces by
//! one of its own has the same map in text files beside it (`shader-replace`).
//!
//! A pass whose program is not known yet waits here, and the light with it: the picture is the title's until
//! every pass is understood, and stays so if one is not.
use crate::names::{self, Entries};
use crate::root::Pass;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::time::{Duration, Instant};

/// Passes whose map is being looked for, and those it was not found for.
static WAITING: AtomicUsize = AtomicUsize::new(0);
static UNKNOWN: AtomicUsize = AtomicUsize::new(0);
/// Why the light has to wait or cannot be ours in this build.
pub fn hinder() -> Option<&'static str> {
    if UNKNOWN.load(Relaxed) > 0 {
        Some(switched_off().unwrap_or("Not made for this build yet: the picture is the game's own"))
    } else if WAITING.load(Relaxed) > 0 {
        Some("Getting to know this build: a moment, the first time")
    } else {
        None
    }
}
/// The host's switch for passes that ask the card for the corners of what a ray hits (`rt/nvapi.rs` of vodka-continued).
pub const CORNERS: &str = "LARP_RT_NVAPI_NATIVE";
/// The host was started with one of the switches that keep what the title's passes read out of their root signatures,
/// there to find faults (`promote_bindings_enabled` in `emit/lower.rs` of VODKA for all of them, `parse_lean_shaders`
/// in `pipeline/host.rs` for those it names): ours find nothing on a pass then.
pub fn switched_off() -> Option<&'static str> {
    let is = |name: &str, test: &dyn Fn(&str) -> bool| std::env::var(name).is_ok_and(|v| test(v.trim()));
    if is("LARP_PROMOTE_BINDINGS", &|v| ["0", "off", "false"].iter().any(|off| v.eq_ignore_ascii_case(off))) {
        Some("Start the build without LARP_PROMOTE_BINDINGS=0")
    } else if is("LARP_LEAN_SHADERS", &|v| v.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| crate::part::wants(&w.to_ascii_lowercase()).is_some())) {
        Some("Start the build without LARP_LEAN_SHADERS")
    } else if is(CORNERS, &|v| ["1", "on", "true", "yes"].iter().any(|on| v.eq_ignore_ascii_case(on))) {
        Some("Start the build without LARP_RT_NVAPI_NATIVE")
    } else {
        None
    }
}
/// One of ours does not find on a pass what it reads: the build hands that pass something else.
pub fn lacks(hash: &str) {
    UNKNOWN.fetch_add(counts(hash), Relaxed);
}
/// 1 for a pass that the light has to wait for, 0 for one that the host may never run (`full_pt::RAW`).
fn counts(hash: &str) -> usize {
    usize::from(!crate::full_pt::RAW.contains(&hash))
}

/// A program of the host's whose map is asked for.
pub struct Asked {
    pub pipeline: usize,
    /// The pass as it was taken down meanwhile, without ours.
    pub pass: &'static Pass,
    pub layout: u64,
    pub program: u64,
    pub code: Vec<u8>,
}
static QUEUE: Mutex<Vec<Asked>> = Mutex::new(Vec::new());
static AT_WORK: AtomicBool = AtomicBool::new(false);
/// Looks for that map on a thread of its own; the pass then takes part from the next time it is set.
pub fn ask(asked: Asked) {
    WAITING.fetch_add(counts(asked.pass.hash), Relaxed);
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    queue.push(asked);
    if !AT_WORK.swap(true, AcqRel) && std::thread::Builder::new().name("vipt-maps".into()).spawn(work).is_err() {
        AT_WORK.store(false, Release);
    }
}
fn work() {
    loop {
        // They come many at a time.
        std::thread::sleep(Duration::from_millis(300));
        let mut asked = {
            let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
            if queue.is_empty() {
                AT_WORK.store(false, Release);
                return;
            }
            std::mem::take(&mut *queue)
        };
        for tries in 0..4 {
            let start = Instant::now();
            let codes: Vec<(&str, &[u8])> = asked.iter().map(|a| (a.pass.hash, &a.code[..])).collect();
            let found = find(&codes, &replaced(), &caches());
            let many = found.iter().flatten().count();
            tracing::info!(asked = asked.len(), found = many, ms = start.elapsed().as_millis() as u64, "read from the build what its registers hold");
            let mut left = Vec::new();
            for (a, map) in asked.into_iter().zip(found) {
                match map {
                    Some(have) => settle(&a, have),
                    None => left.push(a),
                }
            }
            asked = left;
            if asked.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_secs(1 << tries));
        }
        for a in asked {
            match names::alike(a.pass.hash, a.layout) {
                Some(have) => {
                    tracing::info!(hash = a.pass.hash, "its map was not found, but it is laid out as one that is known");
                    settle(&a, have);
                }
                None => {
                    lacks(a.pass.hash);
                    WAITING.fetch_sub(counts(a.pass.hash), Relaxed);
                    tracing::warn!(hash = a.pass.hash, layout = format!("{:016x}", a.layout), program = format!("{:016x}", a.program), needed = counts(a.pass.hash) != 0, "a pass of the title's is numbered in a way that could not be learned: where it is needed the light stays the title's");
                }
            }
        }
    }
}
fn settle(a: &Asked, have: Entries) {
    names::learn(a.pass.hash, a.layout, a.program, have);
    if let Err(why) = crate::root::again(a.pipeline, a.pass, a.program) {
        tracing::warn!(hash = a.pass.hash, "a pass of the title's {why}");
    }
    WAITING.fetch_sub(counts(a.pass.hash), Relaxed);
}

// ------------------------------------------------------------ where they are
fn beside_the_host(names: &[&str]) -> Vec<PathBuf> {
    let exe = std::env::current_exe().ok();
    let at = exe.as_deref().and_then(Path::parent);
    let up = at.and_then(Path::parent);
    [at, up, up.and_then(Path::parent)].into_iter().flatten().flat_map(|d| names.iter().map(move |n| d.join(n))).collect()
}
/// What the environment says under a name with that end, whatever the project calls itself (`LARP_…`, `SUSPECT_…`).
fn said(end: &str) -> Vec<PathBuf> {
    std::env::vars_os().filter(|(k, v)| !v.is_empty() && k.to_str().is_some_and(|k| k.ends_with(end))).map(|(_, v)| PathBuf::from(v)).collect()
}
fn there(all: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for d in all.into_iter().filter(|d| d.is_dir()) {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    dirs
}
/// Where a host may keep what it made.
pub fn roots() -> Vec<PathBuf> {
    let mut all = said("_CACHE_DIR");
    all.extend(beside_the_host(&["cache"]));
    all.extend(std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("larp").join("cache")));
    there(all)
}
/// The folders of translated programs.
fn caches() -> Vec<PathBuf> {
    there(roots().into_iter().map(|d| d.join("shaders")).collect())
}
/// Those of programs the host brings along.
fn replaced() -> Vec<PathBuf> {
    let mut all = said("_SHADER_REPLACE");
    all.extend(beside_the_host(&["shader-replace"]));
    there(all)
}

// --------------------------------------------------------------- the reading
/// For each pass and its program, the map the host made for it.
fn find(asked: &[(&str, &[u8])], replaced: &[PathBuf], caches: &[PathBuf]) -> Vec<Option<Entries>> {
    let mut found: Vec<Option<Entries>> = asked.iter().map(|(hash, code)| replaced.iter().find_map(|d| beside(d, hash, code))).collect();
    let lost: Vec<usize> = (0..asked.len()).filter(|&i| found[i].is_none()).collect();
    if lost.is_empty() {
        return found;
    }
    let folders: Vec<PathBuf> = caches.iter().filter_map(|c| std::fs::read_dir(c).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    let (next, left) = (AtomicUsize::new(0), AtomicUsize::new(lost.len()));
    let maps: Vec<Mutex<Option<Entries>>> = lost.iter().map(|_| Mutex::new(None)).collect();
    // (Opening a file is what takes the time: several folders at once, and none once all are found.)
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(folder) = folders.get(next.fetch_add(1, Relaxed)) {
                    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                        if left.load(Relaxed) == 0 {
                            return;
                        }
                        let Ok(size) = file.metadata().map(|m| m.len() as usize) else { continue };
                        // The map behind a program takes some hundred bytes.
                        let fits = |&(_, &i): &(usize, &usize)| (40..8000).contains(&size.wrapping_sub(asked[i].1.len()));
                        if !lost.iter().enumerate().any(|l| fits(&l)) {
                            continue;
                        }
                        let Some(n) = length(&file.path()) else { continue };
                        if !lost.iter().any(|&i| asked[i].1.len() == n) {
                            continue;
                        }
                        let Ok(bytes) = std::fs::read(file.path()) else { continue };
                        for (k, &i) in lost.iter().enumerate() {
                            let mut map = maps[k].lock().unwrap_or_else(|e| e.into_inner());
                            if map.is_none() && let Some(m) = behind(&bytes, asked[i].1) {
                                *map = Some(m);
                                left.fetch_sub(1, Relaxed);
                            }
                        }
                    }
                }
            });
        }
    });
    for (i, map) in lost.into_iter().zip(maps) {
        found[i] = map.into_inner().unwrap_or_else(|e| e.into_inner());
    }
    found
}
/// How long the program in a file of the cache is.
fn length(file: &Path) -> Option<usize> {
    use std::io::Read;
    let mut head = [0u8; 12];
    std::fs::File::open(file).ok()?.read_exact(&mut head).ok()?;
    (&head[..4] == FORMAT).then(|| u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize)
}
const FORMAT: &[u8] = b"VSH5";
struct Words<'a>(&'a [u8]);
impl<'a> Words<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn word(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.word()? as usize;
        self.take(n)
    }
    /// A list of rows of so many words.
    fn rows<const N: usize>(&mut self) -> Option<Vec<[u32; N]>> {
        let n = self.word()? as usize;
        if n > self.0.len() / (4 * N) {
            return None;
        }
        (0..n)
            .map(|_| {
                let mut row = [0; N];
                for w in &mut row {
                    *w = self.word()?;
                }
                Some(row)
            })
            .collect()
    }
}
/// The map behind that program in a file of the host's cache, if it is that one's: read to the last byte, so
/// that another format is never taken for this one.
fn behind(file: &[u8], code: &[u8]) -> Option<Entries> {
    // (At its end 32 bytes that bind it to what it was made of.)
    let mut r = Words(file.get(..file.len().checked_sub(32)?)?);
    if r.take(4)? != FORMAT {
        return None;
    }
    r.word()?; // the stage
    if r.bytes()? != code {
        return None;
    }
    r.rows::<4>()?; // the title's own words
    r.rows::<4>()?;
    r.rows::<10>()?; // samplers
    for _ in 0..3 {
        r.bytes()?; // root views
    }
    r.rows::<5>()?;
    r.rows::<2>()?;
    r.take(12)?;
    r.rows::<4>()?;
    r.rows::<2>()?;
    let mut map = Entries::new();
    map.extend(r.rows::<3>()?.iter().map(|w| ((b'b', w[0]), (w[1], w[2]))));
    map.extend(r.rows::<4>()?.iter().map(|w| ((b't', w[0]), (w[1], w[2]))));
    map.extend(r.rows::<4>()?.iter().map(|w| ((b'T', w[0]), (w[1], w[2]))));
    r.word()?;
    r.rows::<4>()?;
    map.extend(r.rows::<4>()?.iter().map(|w| ((b'U', w[0]), (w[1], w[2]))));
    r.take(8)?;
    r.0.is_empty().then_some(map)
}
/// The map of a program that the host replaces: `register table entry` in a file for each class.
fn beside(folder: &Path, hash: &str, code: &[u8]) -> Option<Entries> {
    let at = |end: &str| folder.join(format!("{hash}.compute.{end}"));
    if std::fs::read(at("dxil")).ok()? != code {
        return None;
    }
    let mut map = Entries::new();
    for (class, end) in [(b'b', "cbvs"), (b't', "srvs"), (b'T', "tsrvs"), (b'U', "tuavs")] {
        for line in std::fs::read_to_string(at(end)).unwrap_or_default().lines() {
            let mut w = line.split('#').next().unwrap_or_default().split_ascii_whitespace().map(|w| w.parse::<u32>());
            if let (Some(Ok(register)), Some(Ok(table)), Some(Ok(entry))) = (w.next(), w.next(), w.next()) {
                map.insert((class, register), (table, entry));
            }
        }
    }
    Some(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(code: &[u8]) -> Vec<u8> {
        let mut f = FORMAT.to_vec();
        let mut w = |all: &[u32]| f.extend(all.iter().flat_map(|v| v.to_le_bytes()));
        w(&[5, code.len() as u32]);
        f.extend(code);
        let mut w = |all: &[u32]| f.extend(all.iter().flat_map(|v| v.to_le_bytes()));
        w(&[1, 5, 1, 2, 0]);
        w(&[0, 0, 0, 0, 0, 0, 0]);
        w(&[1, 2, 3]);
        w(&[0, 0]);
        w(&[2, 128, 0, 94, 129, 1, 14]);
        w(&[1, 128, 0, 17, 16]);
        w(&[1, 3, 1, 9, 2]);
        w(&[0, 0]);
        w(&[1, 0, 1, 17, 2]);
        w(&[0, 0]);
        f.extend([7; 32]);
        f
    }

    #[test]
    fn the_map_behind_a_program_is_read_to_the_end() {
        let f = file(b"DXBC program");
        let map = behind(&f, b"DXBC program").unwrap();
        assert_eq!(map.len(), 5);
        assert_eq!(map[&(b'b', 129)], (1, 14));
        assert_eq!(map[&(b'T', 3)], (1, 9));
        assert_eq!(map[&(b'U', 0)], (1, 17));
        // Another program, one word too many, and one cut short are not taken.
        assert!(behind(&f, b"DXBC another").is_none());
        let mut long = f.clone();
        long.extend([0; 4]);
        assert!(behind(&long, b"DXBC program").is_none());
        assert!((0..f.len()).all(|n| behind(&f[..n], b"DXBC program").is_none()));
    }

    /// Against what `tools/registers.py` read from the same build:
    /// VIPT_PASSES=<dumped passes> VIPT_CACHE=<cache/shaders> VIPT_REPLACE=<shader-replace> VIPT_LINES=<its table>.
    #[test]
    #[ignore = "needs a build's cache"]
    fn a_builds_own_maps() {
        let dir = |k| std::env::var_os(k).map(PathBuf::from);
        let (passes, cache) = (dir("VIPT_PASSES").unwrap(), dir("VIPT_CACHE").unwrap());
        let programs: Vec<(String, Vec<u8>)> = std::fs::read_dir(passes)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "dxil"))
            .map(|e| (e.path().file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap()))
            .collect();
        let asked: Vec<(&str, &[u8])> = programs.iter().map(|(h, c)| (&h[..], &c[..])).collect();
        let start = Instant::now();
        let found = find(&asked, &dir("VIPT_REPLACE").into_iter().collect::<Vec<_>>(), &[cache]);
        println!("{} of {} in {:?}", found.iter().flatten().count(), asked.len(), start.elapsed());
        let lines = std::fs::read_to_string(dir("VIPT_LINES").unwrap()).unwrap();
        for ((hash, code), map) in asked.iter().zip(&found) {
            let map = map.as_ref().unwrap_or_else(|| panic!("{hash} was not found"));
            let mut all: Vec<_> = map.iter().map(|((c, r), (t, e))| format!("{}{r}={t}:{e}", *c as char)).collect();
            all.sort();
            let line = lines.lines().find(|l| l.contains(hash) && l.contains(&format!("{:016x}", names::program(code)))).unwrap_or_else(|| panic!("{hash} is not in the table"));
            let mut theirs: Vec<_> = line.split(' ').skip(4).filter(|w| !w.is_empty()).map(str::to_owned).collect();
            // (`want` may have names besides, for builds that hand a pass more than VODKA does.)
            theirs.retain(|w| !line.starts_with("want") || all.contains(w) || !["U3=1:16", "U4=1:18"].contains(&&w[..]));
            theirs.sort();
            assert_eq!(all, theirs, "{hash}");
        }
    }
}
