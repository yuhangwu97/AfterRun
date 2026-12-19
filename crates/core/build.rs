fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("src/native.m")
            .flag("-fobjc-arc")
            .compile("afterrun_native");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=objc");
        println!("cargo:rerun-if-changed=src/native.m");
    }
}
