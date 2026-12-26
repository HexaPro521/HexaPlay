#[path = "vendor/hexa-ui/build/exe.rs"]
mod exe;

use std::fmt::Write;

fn main() {
    exe::describe("HexaPlay", "HexaPlay, games to play together");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        site();
    }
}

/// Packs the built website into the program, whose relay hands it to phones and other computers.
fn site() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("dist").join("web");
    println!("cargo::rerun-if-changed={}", dir.display());
    let mut list = String::from("pub const SITE: &[(&str, &[u8])] = &[\n");
    let mut found = false;
    let mut todo = vec![(dir, String::new())];
    while let Some((d, before)) = todo.pop() {
        for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let name = format!("{before}{}", f.file_name().into_string().unwrap_or_default());
            if f.path().is_dir() {
                todo.push((f.path(), format!("{name}/")));
            // The offline copy would only get in the way of a newer relay.
            } else if !["sw.js", "pwa.js", "_headers"].contains(&name.as_str()) {
                writeln!(list, "    ({name:?}, include_bytes!({:?})),", f.path()).unwrap();
                found |= name == "index.html";
            }
        }
    }
    list.push_str("];\n");
    if !found {
        println!("cargo::warning=dist/web is missing, so this relay has no website. Run web/build.sh first.");
    }
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("site.rs"), list).unwrap();
}
