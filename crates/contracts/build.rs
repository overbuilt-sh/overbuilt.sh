use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=../../gen/rust");
    let generated = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gen/rust/mod.rs");
    if !generated.exists() {
        panic!("the generated contracts are missing (gen/rust/mod.rs): run `make contracts` from the repository root");
    }
}
