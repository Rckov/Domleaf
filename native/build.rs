fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let source = "src/platform/windows/picker.cpp";
    println!("cargo:rerun-if-changed={source}");
    let desktop = "src/platform/windows/desktop.cpp";
    println!("cargo:rerun-if-changed={desktop}");
    let clipboard = "src/platform/windows/clipboard.cpp";
    println!("cargo:rerun-if-changed={clipboard}");
    cc::Build::new().cpp(true).std("c++20").flag_if_supported("/EHsc").files([source, desktop, clipboard]).compile("domleaf_windows");
    for library in ["ole32", "shell32", "uuid", "user32", "advapi32"] {
        println!("cargo:rustc-link-lib={library}");
    }
}
