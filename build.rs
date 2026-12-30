use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/uce.ico");
    println!("cargo:rerun-if-changed=assets/uce.rc");
    println!("cargo:rerun-if-env-changed=RC");
    if !env::var("TARGET").unwrap().ends_with("windows-msvc") {
        return;
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("uce.res");
    let rc = env::var_os("RC").map(PathBuf::from).unwrap_or_else(|| {
        // Cargo may run outside a Visual Studio developer shell.
        let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
            .join("Windows Kits/10/bin");
        std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path().join("x64/rc.exe"))
            .filter(|path| path.is_file())
            .max()
            .unwrap_or_else(|| "rc.exe".into())
    });
    let version = format!(
        "{}.{}.{}.0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let status = Command::new(rc)
        .arg(format!("/dUCE_VERSION={}", version.replace('.', ",")))
        .arg(format!(
            "/dUCE_STRING_VERSION=\"{}\"",
            env!("CARGO_PKG_VERSION")
        ))
        .args(["/nologo", "/fo"])
        .arg(&output)
        .arg("assets/uce.rc")
        .status()
        .expect("Set RC to the Windows SDK resource compiler path");
    assert!(status.success(), "Failed to compile the UCE icon");
    println!("cargo:rustc-link-arg-bin=UCE-Atlas={}", output.display());
}
