//! Compiles the one pass that is not kept compiled beside its text: what the denoiser is told. And says in the
//! library whose it is, for the installer to know it by.
use std::path::PathBuf;
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-env-changed=DXC");
    for of in ["src/guides.hlsl", "src/full_pt/shared.hlsli", "src/full_pt/raise.hlsli"] {
        println!("cargo:rerun-if-changed={of}");
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("guides.dxil");
    // (Once for each size of the private buffer: `SIZES` in full_pt.rs.)
    for (name, size) in [("guides", None), ("guidesWide", Some("-DWIDE")), ("guidesLarge", Some("-DLARGE"))] {
        let mut dxc = Command::new(std::env::var("DXC").expect("DXC: the path of dxc.exe"));
        dxc.args(["-nologo", "-T", "cs_6_6", "-E", "main", "-HV", "2021", "-O3", "-Ges", "-WX"]).args(size).arg("-Fo");
        assert!(dxc.arg(out.with_file_name(format!("{name}.dxil"))).arg("src/guides.hlsl").status().unwrap().success());
    }
    // (rc.exe lies beside dxc.exe in the Windows SDK.)
    println!("cargo:rerun-if-changed=version.rc");
    let marks = out.with_file_name("version.res");
    let rc = PathBuf::from(std::env::var("DXC").unwrap()).with_file_name("rc.exe");
    assert!(Command::new(rc).args(["/nologo", "/fo"]).arg(&marks).arg("version.rc").status().unwrap().success());
    println!("cargo:rustc-cdylib-link-arg={}", marks.display());
}
