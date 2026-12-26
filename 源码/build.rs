use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=PIXEL_WEAVE_MISANS_FONT");
    let font = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("misans.ttf");
    if let Some(source) = env::var_os("PIXEL_WEAVE_MISANS_FONT") {
        let source = PathBuf::from(source);
        println!("cargo:rerun-if-changed={}", source.display());
        std::fs::copy(source, &font).expect("Cannot embed the MiSans font");
    } else {
        std::fs::write(&font, []).expect("Cannot create the font placeholder");
    }

    println!("cargo:rerun-if-changed=assets/pixel-weave.ico");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if os == "macos" {
        build_macos();
        return;
    }
    if os != "windows" {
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

fn build_macos() {
    println!("cargo:rerun-if-changed=src/media_macos.m");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("media_macos.o");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        _ => panic!("unsupported macOS architecture"),
    };
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-arch",
            arch,
            "-fobjc-arc",
            "-O2",
            "-c",
            "src/media_macos.m",
            "-o",
        ])
        .arg(&out)
        .status()
        .expect("macOS Command Line Tools missing");
    assert!(status.success(), "Failed to compile media_macos.m");
    println!("cargo:rustc-link-arg={}", out.display());
    for framework in ["AVFoundation", "CoreVideo", "CoreMedia", "Foundation"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
