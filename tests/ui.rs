//! Several players on a real relay, each with a window off-screen. Pictures are left in target/tmp/shots.

use eframe::egui::{Key, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hexaplay::games;
use hexaplay::relay::Relay;
use hexaplay::rng::Rng;
use hexaplay::ui::{App, Device};
use std::path::Path;
use std::time::{Duration, Instant};

type H = Harness<'static, App>;

fn player(name: &str, seed: u64, size: (f32, f32), tv: bool) -> H {
    let saved = format!("{{\"name\":\"{name}\"}}");
    let mut h = Harness::builder().with_step_dt(0.03).with_size(vec2(size.0, size.1)).wgpu().build_eframe(move |cc| App::new(&cc.egui_ctx, Some(&saved), None, Rng::new(seed), Device { tv, ..Default::default() }));
    h.run_steps(2);
    h
}
fn until(all: &mut [&mut H], what: &str, ok: impl Fn(&[&mut H]) -> bool) {
    let t = Instant::now();
    loop {
        all.iter_mut().for_each(|h| h.step());
        if ok(all) {
            all.iter_mut().for_each(|h| h.run_steps(2));
            return;
        }
        assert!(t.elapsed() < Duration::from_secs(20), "waited for {what}");
        std::thread::sleep(Duration::from_millis(4));
    }
}
fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(2);
}
fn sees(h: &H, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}
fn shot(h: &mut H, name: &str) {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
}
fn connect(h: &mut H, r: &Relay) {
    let c = h.ctx.clone();
    h.state_mut().connect(&c, &format!("127.0.0.1:{}", r.port));
    until(&mut [h], "the server", |a| a[0].state().net.open);
}
fn members(h: &H) -> usize {
    h.state().net.room.as_ref().map_or(0, |r| r.members.iter().filter(|m| m.here).count())
}
/// Ann on a computer leads, Bob has a phone.
fn two(r: &Relay) -> (H, H) {
    let (mut a, mut b) = (player("Ann", 1, (1100.0, 760.0), false), player("Bob", 2, (390.0, 844.0), false));
    connect(&mut a, r);
    connect(&mut b, r);
    click(&mut a, "New room");
    until(&mut [&mut a], "the room", |a| members(a[0]) == 1);
    let code = a.state().net.room.as_ref().unwrap().code.clone();
    b.state_mut().net.join(&code, "Bob", true);
    until(&mut [&mut a, &mut b], "both", |a| a.iter().all(|h| members(h) == 2));
    (a, b)
}
fn begin(a: &mut H, b: &mut H, game: &str) {
    a.get_by_label(game).scroll_to_me();
    a.run_steps(4);
    click(a, game);
    until(&mut [a, b], game, |x| x.iter().all(|h| h.query_by_label("I play").is_none()));
}

#[test]
fn four_in_a_row_to_the_end_and_again() {
    let r = Relay::start(0).unwrap();
    let mut first = player("Ann", 9, (1000.0, 700.0), false);
    shot(&mut first, "home");
    let (mut a, mut b) = two(&r);
    shot(&mut a, "room");
    shot(&mut b, "room_phone");
    begin(&mut a, &mut b, "Four in a row");
    // Who begins is drawn by lot.
    let a_first = sees(&a, "Your turn");
    for n in 0..7 {
        let a_moves = (n % 2 == 0) == a_first;
        let col = if n % 2 == 0 { "Column 2" } else { "Column 5" };
        click(if a_moves { &mut a } else { &mut b }, col);
        until(&mut [&mut a, &mut b], "the disc", |x| x.iter().all(|h| sees(h, "Four in a row. ")) || sees(x[if a_moves { 1 } else { 0 }], "Your turn"));
    }
    assert!(sees(if a_first { &a } else { &b }, "You win!"));
    assert!(sees(if a_first { &b } else { &a }, " wins!"));
    (0..50).for_each(|_| a.step());
    shot(&mut a, "four_won");
    click(&mut a, "Play again");
    until(&mut [&mut a, &mut b], "another game", |x| !sees(x[0], "wins!") && !sees(x[0], "You win"));
    // Back to the room with the menu.
    a.key_press(Key::Escape);
    a.run_steps(4);
    shot(&mut a, "menu");
    click(&mut a, "Other game");
    until(&mut [&mut a, &mut b], "the room", |x| x.iter().all(|h| h.query_by_label("I play").is_some()));
}

#[test]
fn chess_with_mouse_and_keys_and_a_break() {
    let r = Relay::start(0).unwrap();
    let (mut a, mut b) = two(&r);
    begin(&mut a, &mut b, "Chess");
    let white_a = sees(&a, "Your turn");
    let code = a.state().net.room.as_ref().unwrap().code.clone();
    {
        let (w, k) = if white_a { (&mut a, &mut b) } else { (&mut b, &mut a) };
        click(w, "e2 white");
        click(w, "e4");
        until(&mut [k], "white's move", |x| sees(x[0], "Your turn"));
        // The keys begin at e4 as black sees it: d5. Two up is d7.
        for key in [Key::ArrowUp, Key::ArrowDown, Key::ArrowDown, Key::Enter, Key::ArrowUp, Key::ArrowUp, Key::Enter] {
            k.key_press(key);
            k.run_steps(2);
        }
        until(&mut [w, k], "black's move", |x| sees(x[0], "Your turn"));
        shot(w, "chess");
        shot(k, "chess_black");
    }
    // Bob's app is closed and opened again: the game is still there.
    let turn = sees(&b, "Your turn");
    drop(b);
    until(&mut [&mut a], "the break", |x| members(x[0]) == 1);
    let mut b = player("Bob", 77, (390.0, 844.0), false);
    connect(&mut b, &r);
    b.state_mut().net.join(&code, "Bob", true);
    until(&mut [&mut a, &mut b], "Bob again", |x| x[1].query_by_label_contains("e4").is_some());
    assert_eq!(turn, sees(&b, "Your turn"));
    assert!(b.query_by_label("e4 white").is_some());
}

#[test]
fn snakes_and_a_television_that_watches() {
    let r = Relay::start(0).unwrap();
    let (mut a, mut b) = two(&r);
    let mut tv = player("TV", 5, (960.0, 540.0), true);
    shot(&mut tv, "tv_home");
    connect(&mut tv, &r);
    let code = a.state().net.room.as_ref().unwrap().code.clone();
    tv.state_mut().net.join(&code, "TV", false);
    until(&mut [&mut a, &mut b, &mut tv], "the TV", |x| members(x[0]) == 3);
    shot(&mut tv, "tv_room");
    begin(&mut a, &mut b, "Snakes");
    until(&mut [&mut a, &mut b, &mut tv], "the start", |x| sees(x[2], "2 snakes left"));
    b.key_press(Key::ArrowUp);
    shot(&mut a, "snakes");
    shot(&mut b, "snakes_phone");
    shot(&mut tv, "tv_snakes");
    until(&mut [&mut a, &mut b, &mut tv], "the wall", |x| sees(x[2], "wins!") || sees(x[2], "draw"));
    until(&mut [&mut a, &mut b, &mut tv], "the same end", |x| sees(x[0], "You win!") == sees(x[2], "Ann wins!") && sees(x[1], "You win!") == sees(x[2], "Bob wins!"));
}

#[test]
fn blocks_mines_and_sudoku() {
    let r = Relay::start(0).unwrap();
    let (mut a, mut b) = two(&r);
    begin(&mut a, &mut b, "Blocks battle");
    for _ in 0..4 {
        a.key_press(Key::Enter);
        until(&mut [&mut a, &mut b], "pieces", |_| true);
        a.run_steps(6);
    }
    let t = Instant::now();
    until(&mut [&mut a, &mut b], "pictures", |_| t.elapsed() > Duration::from_millis(500));
    shot(&mut a, "blocks");
    shot(&mut b, "blocks_phone");
    // Without any move, the fields fill up.
    for _ in 0..30 {
        a.key_press(Key::Enter);
        until(&mut [&mut a, &mut b], "pieces", |_| true);
    }
    until(&mut [&mut a, &mut b], "the end", |x| sees(x[1], "You win!") && sees(x[0], "Bob wins!"));
    let back = |a: &mut H, b: &mut H| {
        a.state_mut().net.stop();
        until(&mut [a, b], "the room", |x| x.iter().all(|h| h.query_by_label("I play").is_some()));
    };
    back(&mut a, &mut b);
    begin(&mut a, &mut b, "Mine hunt");
    click(&mut b, "Field 100");
    until(&mut [&mut a, &mut b], "a field", |x| sees(x[0], "32 mines left"));
    a.run_steps(10);
    shot(&mut a, "mines");
    shot(&mut b, "mines_phone");
    back(&mut a, &mut b);
    begin(&mut a, &mut b, "Sudoku together");
    a.get_all_by_label_contains("empty").next().unwrap().click();
    a.run_steps(2);
    for k in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9] {
        a.key_press(k);
        until(&mut [&mut a, &mut b], "a number", |_| true);
    }
    let n = |h: &H| h.query_all_by_label_contains("empty").count();
    let before = n(&a);
    until(&mut [&mut a, &mut b], "the same on both", |x| n(x[0]) == n(x[1]) && n(x[0]) <= before && n(x[0]) < 48);
    shot(&mut a, "sudoku");
    shot(&mut b, "sudoku_phone");
}

#[test]
fn everything_with_a_remote_control() {
    let r = Relay::start(0).unwrap();
    let mut t = player("TV", 3, (960.0, 540.0), true);
    let press = |h: &mut H, k: Key| {
        h.key_press(k);
        h.run_steps(3);
    };
    connect(&mut t, &r);
    t.run_steps(3);
    // The main button is chosen by itself.
    press(&mut t, Key::Enter);
    until(&mut [&mut t], "the room", |x| members(x[0]) == 1);
    // A TV only shows the games at first. "I play" is chosen, as nothing else can be.
    press(&mut t, Key::Enter);
    until(&mut [&mut t], "a player", |x| sees(x[0], "One player"));
    press(&mut t, Key::ArrowRight);
    shot(&mut t, "tv_choose");
    press(&mut t, Key::Enter);
    until(&mut [&mut t], "mines", |x| sees(x[0], "32 mines left"));
    for k in [Key::ArrowDown, Key::ArrowLeft, Key::Enter] {
        press(&mut t, k);
    }
    t.run_steps(4);
    shot(&mut t, "tv_ask");
    press(&mut t, Key::Enter);
    until(&mut [&mut t], "an open field", |x| x[0].state().playing_points() == Some(vec![1]));
    t.run_steps(6);
    shot(&mut t, "tv_mines");

    press(&mut t, Key::Escape);
    t.run_steps(4);
    assert!(sees(&t, "Leave the room"));
    assert!(games::ALL.len() == 6);
}

/// A popup takes the selection, wherever that was, and keeps it: nothing under it can be reached.
#[test]
fn a_remote_control_stays_in_the_popup() {
    let r = Relay::start(0).unwrap();
    let mut t = player("TV", 3, (960.0, 540.0), true);
    let press = |h: &mut H, all: &[Key]| {
        for k in all {
            h.key_press(*k);
            h.run_steps(3);
        }
    };
    connect(&mut t, &r);
    t.run_steps(3);
    press(&mut t, &[Key::Enter]);
    until(&mut [&mut t], "the room", |x| members(x[0]) == 1);
    // Whatever is chosen in the room, the arrows find the way in the popup, and stop at its edges.
    for before in [&[][..], &[Key::ArrowDown], &[Key::Enter, Key::ArrowRight], &[Key::ArrowRight, Key::ArrowRight]] {
        press(&mut t, before);
        press(&mut t, &[Key::Escape, Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp]);
        assert!(sees(&t, "Stay"));
        press(&mut t, &[Key::Enter]);
        assert!(!sees(&t, "Stay") && members(&t) == 1, "after {before:?}");
    }
    press(&mut t, &[Key::Escape, Key::ArrowDown, Key::ArrowDown, Key::ArrowRight]);
    shot(&mut t, "tv_leave");
    press(&mut t, &[Key::Enter]);
    until(&mut [&mut t], "out of the room", |x| sees(x[0], "New room"));
    // Letters in a popup: the first one is chosen, and two presses at once are two steps.
    press(&mut t, &[Key::ArrowUp, Key::Enter]);
    t.key_press(Key::ArrowRight);
    t.key_press(Key::ArrowRight);
    t.run_steps(3);
    press(&mut t, &[Key::Enter]);
    assert!(sees(&t, "TVC"));
}
