fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");

    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/system_ocr/macos_vision.m");
        println!("cargo:rerun-if-changed=src/print_macos.m");
        cc::Build::new()
            .file("src/system_ocr/macos_vision.m")
            .file("src/print_macos.m")
            .flag("-fobjc-arc")
            .compile("canpdf_macos_vision");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=framework=PDFKit");
        println!("cargo:rustc-link-lib=framework=Vision");
    }

    tauri_build::build()
}
