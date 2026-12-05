fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");

    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/system_ocr/macos_vision.m");
        cc::Build::new()
            .file("src/system_ocr/macos_vision.m")
            .flag("-fobjc-arc")
            .compile("canpdf_macos_vision");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=framework=Vision");
    }

    tauri_build::build()
}
