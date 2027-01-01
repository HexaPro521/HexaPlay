//! Takes the port and the version from the app, so that they are written in one place only.
fn main() {
    println!("cargo::rerun-if-changed=../src/net.rs");
    let all = std::fs::read_to_string("../src/net.rs").unwrap();
    let pick = |name: &str| all.lines().find(|l| l.starts_with(&format!("pub const {name}:"))).unwrap_or_else(|| panic!("net.rs has no {name}")).to_string();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("net.rs"), format!("{}\n{}\n", pick("PORT"), pick("VERSION"))).unwrap();
    std::fs::write(out.join("site.rs"), "pub use crate::SITE;\n").unwrap();
}
