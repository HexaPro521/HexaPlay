//! The relay of HexaPlay inside the Android app. `Relay.java` in `Software\Shared\android` calls it.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

mod net {
    include!(concat!(env!("OUT_DIR"), "/net.rs"));
}
#[allow(dead_code, unused_imports)]
#[path = "../../src/relay.rs"]
mod relay;

/// The website, read once from the folder in HEXAPLAY_SITE. On computers it is part of the program instead.
pub static SITE: LazyLock<Vec<(&'static str, &'static [u8])>> = LazyLock::new(|| {
    let mut all = vec![];
    if let Ok(d) = std::env::var("HEXAPLAY_SITE") {
        read(Path::new(&d), "", &mut all);
    }
    all
});
fn read(dir: &Path, before: &str, all: &mut Vec<(&'static str, &'static [u8])>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{before}{}", f.file_name().to_string_lossy());
        if f.path().is_dir() {
            read(&f.path(), &format!("{name}/"), all);
        } else if let Ok(b) = std::fs::read(f.path()) {
            all.push((name.leak(), b.leak()));
        }
    }
}

static RUNS: Mutex<Option<relay::Relay>> = Mutex::new(None);

/// 0 when it runs, 1 when something else has the port, 2 for anything else.
pub fn start(port: u16) -> i32 {
    let mut r = RUNS.lock().unwrap_or_else(|e| e.into_inner());
    if r.is_some() {
        return 0;
    }
    LazyLock::force(&SITE);
    // One that was just stopped needs a moment to let go of the port.
    for again in (0..10).rev() {
        match relay::Relay::start(port) {
            Ok(new) => {
                *r = Some(new);
                return 0;
            }
            Err(e) if e.kind() != ErrorKind::AddrInUse => return 2,
            Err(_) if again > 0 => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => {}
        }
    }
    1
}
pub fn stop() {
    *RUNS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
pub fn people() -> i32 {
    RUNS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(-1, |r| r.people() as i32)
}

type Java = *mut std::ffi::c_void;

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_hexa_shell_Relay_start(_: Java, _: Java, port: i32) -> i32 {
    u16::try_from(port).map_or(2, start)
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_hexa_shell_Relay_stop(_: Java, _: Java) {
    stop();
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_hexa_shell_Relay_people(_: Java, _: Java) -> i32 {
    people()
}
