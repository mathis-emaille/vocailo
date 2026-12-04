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
