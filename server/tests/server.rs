use std::io::{Read, Write};
use std::net::TcpStream;

fn get(port: u16, path: &str) -> String {
    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(c, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut all = vec![];
    c.read_to_end(&mut all).unwrap();
    String::from_utf8_lossy(&all).into()
}

#[test]
fn starts_stops_and_hands_out_the_website() {
    let d = std::env::temp_dir().join(format!("hexaplay-site-{}", std::process::id()));
    std::fs::create_dir_all(d.join("in")).unwrap();
    std::fs::write(d.join("index.html"), "the page").unwrap();
    std::fs::write(d.join("in/a.js"), "a script").unwrap();
    // No other thread of this test runs yet.
    unsafe { std::env::set_var("HEXAPLAY_SITE", &d) };
    use hexaplay_server::{people, start, stop};
    assert_eq!(people(), -1);
    for _ in 0..3 {
        assert_eq!((start(47951), start(47951), people()), (0, 0, 0));
        assert!(get(47951, "/").ends_with("the page"));
        assert!(get(47951, "/in/a.js?1").ends_with("a script"));
        assert!(get(47951, "/../Cargo.toml").starts_with("HTTP/1.1 404"));
        stop();
        assert_eq!(people(), -1);
    }
    std::fs::remove_dir_all(d).unwrap();
}
