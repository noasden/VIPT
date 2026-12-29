//! How the mod reaches the host's use of Direct3D 12, with nothing of the host changed on the disk.
//!
//! The host imports a few functions of `d3d12.dll` and `kernel32.dll`; the entries of its import table are
//! pointed at ours before its own code first uses them ([`import`]). The objects it then makes are of a few
//! classes, whose tables of methods are watched ([`Watched`]).
use std::ffi::{CString, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::*};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows::Win32::System::Memory::{MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect, VirtualQuery};
use windows::core::PCSTR;

pub type This = *mut c_void;

/// Puts `to` at `place`, which lies in read-only memory of a loaded module.
/// # Safety
/// `place` holds a pointer that code of this process calls, and `to` takes the same arguments.
unsafe fn write(place: *mut usize, to: usize) -> bool {
    let mut was = PAGE_PROTECTION_FLAGS(0);
    // SAFETY: the caller's; one aligned word, stored whole.
    unsafe {
        if VirtualProtect(place.cast(), 8, PAGE_READWRITE, &mut was).is_err() {
            return false;
        }
        (*place.cast::<AtomicUsize>()).store(to, SeqCst);
        VirtualProtect(place.cast(), 8, was, &mut was).is_ok()
    }
}

/// Points the entry for `name` of `dll` in `module`'s import table at `to`, once `keep` holds the old one.
/// False where the module does not import it.
/// # Safety
/// `module` is loaded, and `to` takes the arguments of the function it stands for.
pub unsafe fn import(module: HMODULE, dll: &str, name: &str, to: usize, keep: &AtomicUsize) -> bool {
    // SAFETY: the headers of a loaded module, as the loader itself read them.
    unsafe {
        let base = module.0 as *const u8;
        let at = |o: usize| base.add(o).cast::<u32>().read_unaligned() as usize;
        let text = |o: usize| std::ffi::CStr::from_ptr(base.add(o).cast()).to_bytes();
        let optional = at(60) + 24;
        let mut entry = at(optional + 112 + 8);
        while entry != 0 && at(entry + 12) != 0 {
            if text(at(entry + 12)).eq_ignore_ascii_case(dll.as_bytes()) {
                let (names, places) = (at(entry), at(entry + 16));
                for i in 0.. {
                    let v = base.add(names + i * 8).cast::<u64>().read_unaligned();
                    if v == 0 {
                        break;
                    }
                    if v >> 63 == 0 && text(v as usize + 2) == name.as_bytes() {
                        let place = base.add(places + i * 8).cast_mut().cast::<usize>();
                        // (It may be asked for again.)
                        if *place == to {
                            return true;
                        }
                        keep.store(*place, SeqCst);
                        return write(place, to);
                    }
                }
            }
            entry += 20;
        }
        // Libraries that the host only loads when it first calls them have a table of their own.
        let mut entry = at(optional + 112 + 13 * 8);
        while entry != 0 && at(entry + 4) != 0 {
            // (Places counted from the module: the only kind that linkers write now.)
            if at(entry) & 1 == 1 && text(at(entry + 4)).eq_ignore_ascii_case(dll.as_bytes()) {
                let (places, names) = (at(entry + 12), at(entry + 16));
                for i in 0.. {
                    let v = base.add(names + i * 8).cast::<u64>().read_unaligned();
                    if v == 0 {
                        break;
                    }
                    if v >> 63 == 0 && text(v as usize + 2) == name.as_bytes() {
                        // Until its first call the place leads to code that finds the function and then writes it
                        // there, over ours: so it is found now.
                        let Ok(wide) = CString::new(dll) else { return false };
                        let Ok(library) = LoadLibraryA(PCSTR(wide.as_ptr().cast())) else { return false };
                        let Ok(word) = CString::new(name) else { return false };
                        let Some(found) = GetProcAddress(library, PCSTR(word.as_ptr().cast())) else { return false };
                        keep.store(found as usize, SeqCst);
                        return write(base.add(places + i * 8).cast_mut().cast::<usize>(), to);
                    }
                }
            }
            entry += 32;
        }
        false
    }
}

/// The methods of one command list, by its own table: while a list is open the runtime gives it a table
/// inside the list, filled with the driver's functions, and one that all share once it is closed. So this is
/// done for each list each time it is opened, and what a method led to is kept with the list.
/// `mine`: the places in the table and what they shall lead to; `old`: what they led to.
/// False where the table cannot be written.
/// # Safety
/// `object` is a live, open command list of this thread, and each of `mine` takes the arguments of the
/// method it stands for.
#[inline]
pub unsafe fn adopt<const N: usize>(object: This, mine: &[(usize, usize); N], old: &mut [usize; N], known: &mut usize) -> bool {
    // SAFETY: the caller's. Only the thread that records into a list uses its table.
    unsafe {
        let table = *object.cast::<usize>();
        if *known == table {
            for (old, &(offset, to)) in old.iter_mut().zip(mine) {
                let place = (table + offset) as *mut usize;
                if *place != to {
                    *old = *place;
                    *place = to;
                }
            }
            return true;
        }
        first(object, table, mine, old, known)
    }
}
/// Tables that lie in a module, one for many lists (the debug layer's): what their methods led to.
static SHARED: Mutex<Vec<(usize, Vec<usize>)>> = Mutex::new(Vec::new());
#[cold]
unsafe fn first<const N: usize>(object: This, table: usize, mine: &[(usize, usize); N], old: &mut [usize; N], known: &mut usize) -> bool {
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, olds)) = shared.iter().find(|(t, _)| *t == table) {
        old.copy_from_slice(olds);
        return true;
    }
    let mut about = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: the caller's.
    unsafe {
        VirtualQuery(Some(table as *const c_void), &mut about, size_of::<MEMORY_BASIC_INFORMATION>());
        if about.Type == MEM_PRIVATE && about.Protect == PAGE_READWRITE {
            *known = table;
            return adopt(object, mine, old, known);
        }
        for (old, &(offset, _)) in old.iter_mut().zip(mine) {
            *old = *((table + offset) as *const usize);
        }
        shared.push((table, old.to_vec()));
        mine.iter().all(|&(offset, to)| write((table + offset) as *mut usize, to))
    }
}

/// The classes of one kind of object whose first `N` methods of interest lead to ours, each with what it
/// led to before: the runtime has one, the debug layer another.
pub struct Watched<const N: usize> {
    classes: [Class<N>; 8],
    one: Mutex<()>,
}
struct Class<const N: usize> {
    table: AtomicUsize,
    old: [AtomicUsize; N],
}
impl<const N: usize> Watched<N> {
    pub const fn new() -> Self {
        Watched { classes: [const { Class { table: AtomicUsize::new(0), old: [const { AtomicUsize::new(0) }; N] } }; 8], one: Mutex::new(()) }
    }
    /// Watches the class of `object`: `methods` are the places in its table and what they shall lead to.
    /// None if it already is, or cannot be.
    /// # Safety
    /// `object` is a live COM object with those methods, and each of ours takes the arguments of the one it stands for.
    pub unsafe fn watch(&self, object: This, methods: &[(usize, usize); N]) -> Option<usize> {
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the caller's.
        unsafe {
            let table = *object.cast::<usize>();
            if self.classes.iter().any(|c| c.table.load(Acquire) == table) {
                return None;
            }
            let free = self.classes.iter().find(|c| c.table.load(Relaxed) == 0)?;
            for (old, &(offset, _)) in free.old.iter().zip(methods) {
                old.store(*((table + offset) as *const usize), Relaxed);
            }
            free.table.store(table, Release);
            methods.iter().all(|&(offset, to)| write((table + offset) as *mut usize, to)).then_some(table)
        }
    }
    /// What the method led to before, for this object.
    #[inline]
    pub fn old(&self, object: This, method: usize) -> usize {
        // SAFETY: a live COM object begins with the pointer to its methods.
        let table = unsafe { *object.cast::<usize>() };
        let class = self.classes.iter().find(|c| c.table.load(Relaxed) == table).unwrap_or(&self.classes[0]);
        class.old[method].load(Relaxed)
    }
}

/// Defines functions that stand for methods: each may call what it stands for with `old!(arguments)`.
/// (The first word is a dollar sign, which the inner macro needs.)
#[macro_export]
macro_rules! methods {
    ($d:tt $watched:ident; $($n:literal $name:ident($this:ident $(, $a:ident: $t:ty)*) $(-> $r:ty)? $body:block)*) => {$(
        unsafe extern "system" fn $name($this: $crate::hook::This $(, $a: $t)*) $(-> $r)? {
            #[allow(unused_macros)]
            macro_rules! old {
                ($d($d v:expr),* $d(,)?) => {{
                    // SAFETY: the method of this very class, with its own arguments.
                    unsafe {
                        let f: unsafe extern "system" fn($crate::hook::This $(, $t)*) $(-> $r)? = std::mem::transmute($watched.old($this, $n));
                        f($this $d(, $d v)*)
                    }
                }};
            }
            $body
        }
    )*};
}
