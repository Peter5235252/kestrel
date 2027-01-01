fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let lib_dir = format!("{}/vendor/sherpa-onnx/lib", manifest);
    println!("cargo:rustc-link-search=native={}", lib_dir);
    println!("cargo:rustc-link-lib=dylib=sherpa-onnx-c-api");
    println!("cargo:rustc-link-lib=dylib=onnxruntime");
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/lib");
    if std::env::var("KESTREL_DEV_RPATH").unwrap_or_else(|_| "1".to_string()) != "0" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib_dir);
    }
    println!("cargo:rerun-if-env-changed=KESTREL_DEV_RPATH");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=vendor/sherpa-onnx/lib");
}
