//! The engine's version and chisel's commit this tsun is built with, for `tsun --version`: the
//! engine's is read from Cargo.lock (the version cargo resolved Cargo.toml's requirement to),
//! chisel's from its `rev` in Cargo.toml, so that the text cannot fall behind the dependencies.

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let read = |name: &str| std::fs::read_to_string(std::path::Path::new(&dir).join(name)).unwrap_or_else(|_| panic!("{name}"));

    // Cargo.lock: `name = "tsundere-vm"`, then its `version = "..."` on the next line.
    let lock = read("Cargo.lock");
    let mut lines = lock.lines();
    let engine = loop {
        match lines.next() {
            Some(l) if l.trim() == "name = \"tsundere-vm\"" => {
                break lines.next().and_then(|v| v.trim().strip_prefix("version = \"")).and_then(|v| v.strip_suffix('"')).expect("Cargo.lock: a version after tsundere-vm's name");
            }
            Some(_) => {}
            None => panic!("Cargo.lock names no tsundere-vm"),
        }
    };
    println!("cargo:rustc-env=TSUN_ENGINE_VERSION={engine}");

    let manifest = read("Cargo.toml");
    let rev = manifest
        .lines()
        .filter(|l| l.trim_start().starts_with("chisel-core = "))
        .find_map(|l| l.split("rev = \"").nth(1)?.split('"').next())
        .unwrap_or_else(|| panic!("Cargo.toml names no rev of chisel-core"));
    println!("cargo:rustc-env=TSUN_CHISEL_REV={}", &rev[..rev.len().min(7)]);
}
