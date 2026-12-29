//! Every function of Windows' own winmm.dll is passed on to it, by its full path.
use std::fmt::Write;
fn main() {
    println!("cargo:rerun-if-changed=noms.txt");
    println!("cargo:rerun-if-changed=version.rc");
    // Orders to the linker that lie in the object itself: on its command line they would be quoted anew.
    let mut orders = String::new();
    for name in include_str!("noms.txt").lines().filter(|n| !n.is_empty()) {
        let _ = write!(orders, " /EXPORT:{name}=\\\\.\\GLOBALROOT\\SystemRoot\\System32\\winmm.{name}");
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("orders.rs"), format!("#[used]\n#[unsafe(link_section = \".drectve\")]\nstatic ORDERS: [u8; {}] = *b{orders:?};\n", orders.len())).unwrap();
    // Whose it is, for the installer to know it by. (rc.exe lies beside dxc.exe in the Windows SDK.)
    let rc = std::path::PathBuf::from(std::env::var_os("DXC").expect("DXC: the path of dxc.exe")).with_file_name("rc.exe");
    assert!(std::process::Command::new(rc).args(["/nologo", "/fo"]).arg(out.join("version.res")).arg("version.rc").status().unwrap().success());
    println!("cargo:rustc-cdylib-link-arg={}", out.join("version.res").display());
}
