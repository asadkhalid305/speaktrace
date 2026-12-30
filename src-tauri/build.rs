fn main() {
    println!("cargo:rerun-if-changed=native/Transcribe.swift");
    println!("cargo:rerun-if-changed=native/Info.plist");
    println!("cargo:rerun-if-changed=native/AutomaticCapture.swift");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("speaktrace-transcriber");
        let status = std::process::Command::new("xcrun")
            .env("CLANG_MODULE_CACHE_PATH", std::env::temp_dir().join("speaktrace-clang-cache"))
            .env("SWIFT_MODULECACHE_PATH", std::env::temp_dir().join("speaktrace-swift-cache"))
            .args(["swiftc", "native/Transcribe.swift", "native/AutomaticCapture.swift", "-o"])
            .arg(&output)
            .args(["-Xlinker", "-sectcreate", "-Xlinker", "__TEXT", "-Xlinker", "__info_plist", "-Xlinker", "native/Info.plist"])
            .status().expect("Swift compiler is required to build the transcription helper");
        assert!(status.success(), "Failed to compile transcription helper");
    }
    tauri_build::build()
}
