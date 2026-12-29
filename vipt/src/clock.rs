//! How long each stage of ours takes on the card, by its own clock: only while a file `clock` lies beside the settings.
//!
//! A mark ends the stage before it and begins the next; `stop` ends the last. What the card wrote down is read once it
//! is done with that picture, and said in the log now and then: the mean over the pictures since. With path tracing
//! off too: what is left then.
use crate::host::Pool;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock, atomic::*};
use windows::Win32::Graphics::Direct3D12::*;

/// So many times are kept at once: a few pictures' worth, some forty stages each.
const MANY: usize = 4096;
struct Clock {
    heap: ID3D12QueryHeap,
    buffer: ID3D12Resource,
    read: *const u64,
    next: AtomicUsize,
    /// Of the card's ticks, how long one is.
    ms: f64,
}
// SAFETY: objects that any thread may use, and memory that lives as long as they do.
unsafe impl Send for Clock {}
unsafe impl Sync for Clock {}
type Marks = Vec<(&'static str, usize)>;
thread_local! {
    /// A list is recorded on one thread: what was marked in it since its last `stop`.
    static OPEN: RefCell<Marks> = const { RefCell::new(Vec::new()) };
}
static DONE: Mutex<VecDeque<(u64, Marks)>> = Mutex::new(VecDeque::new());
/// By stage: the sum in milliseconds, and how often.
static SUMS: Mutex<Option<HashMap<&'static str, (f64, u32)>>> = Mutex::new(None);
static SINCE: AtomicU64 = AtomicU64::new(0);
/// The file is there: looked up now and then (`read`).
static ON: AtomicBool = AtomicBool::new(false);

fn clock() -> Option<&'static Clock> {
    static CLOCK: OnceLock<Option<Clock>> = OnceLock::new();
    if !ON.load(Ordering::Relaxed) {
        return None;
    }
    CLOCK
        .get_or_init(|| {
            let host = crate::host::host()?;
            let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: MANY as u32, NodeMask: 0 };
            let mut heap: Option<ID3D12QueryHeap> = None;
            // SAFETY: plain creation, and a queue that only tells how fast its clock is.
            let hertz = unsafe {
                host.device.CreateQueryHeap(&desc, &mut heap).ok()?;
                let queue: ID3D12CommandQueue = host.device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default()).ok()?;
                queue.GetTimestampFrequency().ok()?
            };
            let (buffer, read) = host.shared_buffer(Pool::RayTracing, MANY as u64 * 8)?;
            tracing::info!(hertz, "the card's clock is read");
            Some(Clock { heap: heap?, buffer, read: read.cast(), next: AtomicUsize::new(0), ms: 1000.0 / hertz as f64 })
        })
        .as_ref()
}
/// From here on in this list: that stage.
pub fn mark(l: &ID3D12GraphicsCommandList, name: &'static str) {
    let Some(c) = clock() else { return };
    let at = c.next.fetch_add(1, Ordering::Relaxed) % MANY;
    // SAFETY: an open list of this thread, and a place of that heap.
    unsafe { l.EndQuery(&c.heap, D3D12_QUERY_TYPE_TIMESTAMP, at as u32) };
    OPEN.with_borrow_mut(|o| o.push((name, at)));
}
/// Ours end here for now.
pub fn stop(l: &ID3D12GraphicsCommandList) {
    let Some(c) = clock() else {
        OPEN.with_borrow_mut(Vec::clear);
        return;
    };
    mark(l, "");
    let marks = OPEN.take();
    for &(_, at) in &marks {
        // SAFETY: as above; each was written before, in this list.
        unsafe { l.ResolveQueryData(&c.heap, D3D12_QUERY_TYPE_TIMESTAMP, at as u32, 1, &c.buffer, at as u64 * 8) };
    }
    DONE.lock().unwrap_or_else(|e| e.into_inner()).push_back((crate::host::mark(), marks));
}
/// So many pictures make one line in the log.
const EACH: u64 = 160;
/// Once a picture: what the card is done with is added up.
pub fn read() {
    static TIMES: AtomicU32 = AtomicU32::new(0);
    if TIMES.fetch_add(1, Ordering::Relaxed) % 32 == 0 {
        ON.store(crate::folder().is_some_and(|d| d.join("clock").is_file()), Ordering::Relaxed);
    }
    let Some(c) = clock() else { return };
    if SINCE.fetch_add(1, Ordering::Relaxed) + 1 == EACH {
        say();
    }
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut sums = SUMS.lock().unwrap_or_else(|e| e.into_inner());
    let sums = sums.get_or_insert_default();
    while done.front().is_some_and(|(then, _)| crate::host::passed(*then)) {
        let Some((_, marks)) = done.pop_front() else { break };
        // SAFETY: places of that buffer, which the card is done with.
        let times: Vec<u64> = marks.iter().map(|&(_, at)| unsafe { c.read.add(at).read_volatile() }).collect();
        add(sums, &marks, &times, c.ms);
    }
}
fn add(sums: &mut HashMap<&'static str, (f64, u32)>, marks: &[(&'static str, usize)], times: &[u64], ms: f64) {
    for (pair, (name, _)) in times.windows(2).zip(marks) {
        // (A stage of more than a second is a place that was written anew meanwhile.)
        let long = pair[1].checked_sub(pair[0]).map(|t| t as f64 * ms).filter(|&t| t < 1000.0);
        if let (Some(long), false) = (long, name.is_empty()) {
            let one = sums.entry(name).or_default();
            one.0 += long;
            one.1 += 1;
        }
    }
}
/// How long each stage took a picture, the longest first, and all together.
fn say() {
    let pictures = SINCE.swap(0, Ordering::Relaxed);
    let Some(sums) = SUMS.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    if pictures == 0 {
        return;
    }
    let mut all: Vec<_> = sums.into_iter().map(|(name, (sum, _))| (name, sum / pictures as f64)).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let total: f64 = all.iter().map(|a| a.1).sum();
    let each: Vec<_> = all.iter().map(|(name, ms)| format!("{name}={ms:.3}")).collect();
    tracing::info!(pictures, total = format!("{total:.3}"), "PT times: {}", each.join("; "));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stage_lasts_until_the_next_mark() {
        let mut sums = HashMap::new();
        let marks = [("a", 0), ("b", 1), ("a", 2), ("", 3)];
        add(&mut sums, &marks, &[1000, 1500, 1700, 2000], 0.001);
        assert!((sums["a"].0 - 0.8).abs() < 1e-9 && sums["a"].1 == 2 && (sums["b"].0 - 0.2).abs() < 1e-9 && sums.len() == 2);
        // One that was written over is left out.
        let mut none = HashMap::new();
        add(&mut none, &marks[..2], &[5000, 10], 0.001);
        assert!(none.is_empty());
    }
}
