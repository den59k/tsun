//! The commits of the engine and of chisel this tsun is built with, for `tsun --version`: read from
//! the `rev` of each in Cargo.toml, so that the text cannot fall behind the dependencies.

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let manifest = std::fs::read_to_string(std::path::Path::new(&dir).join("Cargo.toml")).expect("Cargo.toml");
    for (dependency, var) in [("tsundere-vm", "TSUN_ENGINE_REV"), ("chisel-core", "TSUN_CHISEL_REV")] {
        let rev = manifest
            .lines()
            .filter(|l| l.trim_start().starts_with(&format!("{dependency} = ")))
            .find_map(|l| l.split("rev = \"").nth(1)?.split('"').next())
            .unwrap_or_else(|| panic!("Cargo.toml names no rev of {dependency}"));
        println!("cargo:rustc-env={var}={}", &rev[..rev.len().min(7)]);
    }
}
