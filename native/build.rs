fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let sources = [
        "src/platform/windows/picker.cpp",
        "src/platform/windows/desktop.cpp",
        "src/platform/windows/clipboard.cpp",
    ];
    for source in sources {
        println!("cargo:rerun-if-changed={source}");
    }
    cc::Build::new()
        .cpp(true)
        .std("c++20")
        .flag_if_supported("/EHsc")
        .files(sources)
        .compile("domleaf_windows");

    for library in ["ole32", "shell32", "uuid", "user32", "advapi32"] {
        println!("cargo:rustc-link-lib={library}");
    }
}
