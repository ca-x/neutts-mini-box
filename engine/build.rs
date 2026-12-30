fn main() {
    println!("cargo:rerun-if-env-changed=NETTS_BUNDLE");
    if let Ok(file) = std::env::var("NETTS_BUNDLE") {
        println!("cargo:rerun-if-changed={file}");
        println!("cargo:rustc-env=ARCHIVE={file}");
    } else {
        let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("empty");
        std::fs::write(&path, []).unwrap();
        println!("cargo:rustc-env=ARCHIVE={}", path.display());
    }
}
