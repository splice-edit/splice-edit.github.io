use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/splice.ico");
    println!("cargo:rerun-if-changed=src/splice.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("splice.res");
    let version = env!("CARGO_PKG_VERSION");
    let resource = out.with_extension("rc");
    let template = std::fs::read_to_string("src/splice.rc").unwrap();
    std::fs::write(
        &resource,
        template
            .replace("@VERSION@", version)
            .replace("@NUMERIC@", &version.replace('.', ",")),
    )
    .unwrap();
    let root = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    assert!(Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg(resource)
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", out.display());
}
