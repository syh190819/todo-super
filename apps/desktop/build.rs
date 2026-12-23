// Embed the multi-size TodoSuper icon as the executable's Win32 icon group.
//
// Windows Explorer, taskbar pins, shortcuts and Add/Remove Programs read the
// icon from the PE resources of todo-super.exe; a Rust binary without a
// resource object has none.  We compile a tiny .rc with the MinGW windres
// compatible assembler and pass the resulting COFF object to the linker.
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    for key in ["WINDRES", "RC_WINDRES"] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let icon = manifest_dir.join("../../assets/icon.ico");
    let rc = out_dir.join("todo-super-icon.rc");
    let obj = out_dir.join("todo-super-icon.o");
    let icon_rc = icon.to_string_lossy().replace('\\', "/");
    fs::write(&rc, format!("1 ICON \"{icon_rc}\"\n")).expect("write icon resource script");

    let target = env::var("TARGET").unwrap_or_default();
    let bfd = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "pe-x86-64",
        Ok("x86") => "pe-i386",
        Ok("aarch64") => "pe-aarch64",
        other => panic!("unsupported Windows target architecture for icon resource: {other:?} ({target})"),
    };

    let configured = env::var("WINDRES")
        .ok()
        .or_else(|| env::var("RC_WINDRES").ok())
        .filter(|s| !s.trim().is_empty());
    let candidates: Vec<String> = configured
        .into_iter()
        .chain(["windres", "windres.exe", "llvm-windres", "llvm-windres.exe", "x86_64-w64-mingw32-windres.exe"].into_iter().map(String::from))
        .collect();

    let mut last_err = None;
    for tool in candidates {
        let result = Command::new(&tool)
            .arg("--input-format=rc")
            .arg("--output-format=coff")
            .arg(format!("--target={bfd}"))
            .arg(format!("--input={}", rc.display()))
            .arg(format!("--output={}", obj.display()))
            .stdin(Stdio::null())
            .output();
        match result {
            Ok(output) if output.status.success() && obj.is_file() => {
                println!("cargo:rustc-link-arg={}", obj.display());
                return;
            }
            Ok(output) => {
                panic!(
                    "icon resource compiler {tool} failed for {target}: {}\n{}",
                    String::from_utf8_lossy(&output.stderr),
                    String::from_utf8_lossy(&output.stdout)
                );
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => last_err = Some(err),
            Err(err) => panic!("failed to run icon resource compiler {tool}: {err}"),
        }
    }
    panic!(
        "no windres-compatible resource compiler found for {target}; install MinGW windres/LLVM windres or set WINDRES (last error: {last_err:?})"
    );
}
