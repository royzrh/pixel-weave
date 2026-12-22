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
    println!("cargo:rerun-if-changed=src/media.c");
    let media = out.join(if msvc { "media.obj" } else { "media.o" });
    let compiler = if msvc {
        Command::new("cl.exe")
            .args(["/nologo", "/c", "/O2", "/MD", "/std:c11", "src/media.c"])
            .arg(format!("/Fo{}", media.display()))
            .status()
    } else {
        Command::new("gcc")
            .args(["-std=c11", "-O2", "-Wall", "-c", "src/media.c", "-o"])
            .arg(&media)
            .status()
    };
    assert!(
        compiler.expect("Windows C compiler missing").success(),
        "Failed to compile media.c"
    );
    println!("cargo:rustc-link-arg={}", media.display());
    // Only the GUID constants are linked. The media DLLs are optional at run time.
    for lib in ["mfuuid", "ole32", "kernel32"] {
        if msvc {
            println!("cargo:rustc-link-arg={lib}.lib");
        } else {
            println!("cargo:rustc-link-arg=-l{lib}");
        }
    }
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
