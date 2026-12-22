use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/pixel-weave.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = out.join("icon.rc");
    std::fs::write(&rc, "1 ICON \"assets/pixel-weave.ico\"\n").unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let resource = out.join(if msvc { "icon.res" } else { "icon.o" });
    let status = if msvc {
        Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&resource)
            .arg(&rc)
            .status()
    } else {
        Command::new("windres")
            .args(["-O", "coff", "-i"])
            .arg(&rc)
            .arg("-o")
            .arg(&resource)
            .status()
    };
    assert!(
        status.expect("Windows resource compiler missing").success(),
        "Failed to compile the application icon"
    );
    println!(
        "cargo:rustc-link-arg-bin=pixel-weave={}",
        resource.display()
    );
}
