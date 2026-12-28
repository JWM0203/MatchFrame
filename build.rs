use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/windows.rc");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if !cfg!(windows) {
        return;
    }
    let base = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let mut exe: Vec<_> = fs::read_dir(base)
        .unwrap()
        .flatten()
        .map(|x| x.path().join("x64/rc.exe"))
        .filter(|x| x.is_file())
        .collect();
    exe.sort();
    let exe = exe.pop().expect("Windows SDK resource compiler");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let out = dir.join("matchframe.res");
    let input = dir.join("matchframe.rc");
    let version = env!("CARGO_PKG_VERSION");
    let file_version = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let source = fs::read_to_string("assets/windows.rc")
        .unwrap()
        .replace("@FILE_VERSION@", &file_version)
        .replace("@VERSION@", version);
    fs::write(&input, source).unwrap();
    assert!(Command::new(exe)
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg(input)
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg-bin=MatchFrame={}", out.display());
}
