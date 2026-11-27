fn main() {
    // Pre-generated bindings are used and WebView2Loader.dll is dynamically loaded at runtime.
    println!("cargo:rerun-if-changed=build.rs");
}
