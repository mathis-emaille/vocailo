fn main() {
    #[cfg(target_os = "macos")]
    compile_macos_bridge();

    tauri_build::build();
}

#[cfg(target_os = "macos")]
fn compile_macos_bridge() {
    println!("cargo:rerun-if-changed=src/macos/bridge.m");
    cc::Build::new()
        .file("src/macos/bridge.m")
        .flag("-fobjc-arc")
        .flag("-mmacosx-version-min=14.2")
        .flag("-Wno-unused-parameter")
        .compile("vocailo_macos_bridge");

    // whisper.cpp (Metal) et onnxruntime (CoreML) utilisent `@available(...)` qui appelle
    // `___isPlatformVersionAtLeast` dans libclang_rt.osx.a : rustc en release (-nodefaultlibs)
    // ne le lie pas automatiquement.
    if let Ok(out) = std::process::Command::new("clang").arg("--print-resource-dir").output() {
        if out.status.success() {
            let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let darwin = std::path::Path::new(&dir).join("lib").join("darwin");
            if darwin.join("libclang_rt.osx.a").is_file() {
                println!("cargo:rustc-link-search=native={}", darwin.display());
                println!("cargo:rustc-link-lib=static=clang_rt.osx");
            }
        }
    }

    for fw in [
        "CoreAudio",
        "AudioToolbox",
        "CoreFoundation",
        "Foundation",
        "AppKit",
        "CoreGraphics",
        "ApplicationServices",
        "Metal",
    ] {
        println!("cargo:rustc-link-lib=framework={fw}");
    }
}
