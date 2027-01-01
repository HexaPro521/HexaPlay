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
    let mut h = Harness::builder().with_step_dt(0.03).with_size(vec2(size.0, size.1)).wgpu().build_eframe(move |cc| App::new(&cc.egui_ctx, Some(&saved), None, Rng::new(seed), Device { tv, ..Default::default() }).on(cc));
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
    if games::FLAT.iter().any(|g| g.name == game) {
        click(a, "Board and puzzle (22)");
    }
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
        until(&mut [&mut a, &mut b], "the disc", |x| x.iter().all(|h| sees(h, "Four in a row. ")) || {
            let (moved, next) = if a_moves { (0, 1) } else { (1, 0) };
            sees(x[next], "Your turn") && !sees(x[moved], "Your turn")
        });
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
    // The arrows reach a party, then the kinds of games, then the pictures.
    let to = |h: &mut H, keys: &[Key], label: &str| {
        for _ in 0..12 {
            for k in keys {
                if h.get_by_label(label).is_focused() {
                    return;
                }
                press(h, *k);
            }
        }
        shot(h, "tv_lost");
        panic!("the arrows do not reach {label}");
    };
    press(&mut t, Key::ArrowRight);
    to(&mut t, &[Key::ArrowUp], "Party with 5 games");
    to(&mut t, &[Key::ArrowDown], "3D games (79)");
    to(&mut t, &[Key::ArrowDown], "Drift race");
    to(&mut t, &[Key::ArrowRight], "Ball bash");
    shot(&mut t, "tv_choose");
    to(&mut t, &[Key::ArrowLeft], "Drift race");
    to(&mut t, &[Key::ArrowUp], "3D games (79)");
    to(&mut t, &[Key::ArrowRight], "Board and puzzle (22)");
    press(&mut t, Key::Enter);
    // The list moves along.
    to(&mut t, &[Key::ArrowDown, Key::ArrowLeft], "Mine hunt");
    t.run_steps(25);
    let at = t.get_by_label("Mine hunt").rect();
    assert!(at.top() > 0.0 && at.bottom() < 540.0, "the chosen game is out of sight: {at:?}");
    shot(&mut t, "tv_choose_far");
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
    assert!(games::all().len() == 101);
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

/// Two people with keys, one of them on a phone, and a TV that watches: nobody gets stuck, and all see the same.
fn party(list: &[&str]) {
    let r = Relay::start(0).unwrap();
    let (mut a, mut b) = two(&r);
    let mut tv = player("TV", 5, (960.0, 540.0), true);
    connect(&mut tv, &r);
    let code = a.state().net.room.as_ref().unwrap().code.clone();
    tv.state_mut().net.join(&code, "TV", false);
    until(&mut [&mut a, &mut b, &mut tv], "the TV", |x| members(x[0]) == 3);
    let mut rng = Rng::new(7);
    for name in list {
        begin(&mut a, &mut b, name);
        let id = games::all().iter().find(|g| g.name == *name).unwrap().id;
        let mut steps = 0;
        for round in 0..90 {
            for h in [&mut a, &mut b] {
                for _ in 0..rng.below(3) {
                    h.key_press([Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight][rng.below(4)]);
                }
                h.step();
                h.key_press(Key::Enter);
                h.step();
            }
            until(&mut [&mut a, &mut b, &mut tv], "a step", |_| true);
            steps = a.state().steps();
            // No faster than people: the relay leaves out what is more than 60 messages a second.
            std::thread::sleep(Duration::from_millis(25));
            if round == 30 || a.state().game_over() && round < 30 {
                (0..12).for_each(|_| [&mut a, &mut b, &mut tv].into_iter().for_each(|h| h.step()));
                shot(&mut a, &format!("party_{id}"));
                shot(&mut b, &format!("party_{id}_phone"));
                shot(&mut tv, &format!("party_{id}_tv"));
            }
            if a.state().game_over() {
                break;
            }
        }
        assert!(steps > 4, "{name}: only {steps} steps");
        until(&mut [&mut a, &mut b, &mut tv], "the same game", |x| x.iter().all(|h| h.state().steps() == x[0].state().steps() && h.state().playing_points() == x[0].state().playing_points()));
        a.state_mut().net.stop();
        until(&mut [&mut a, &mut b, &mut tv], "the room", |x| x.iter().all(|h| h.query_by_label("I play").is_some()));
    }
}
#[test]
fn party_one() {
    party(&["Quick sums", "Guess the word", "Snakes and ladders", "Five dice", "Lucky fifty"]);
}
#[test]
fn party_two() {
    party(&["Pairs", "Dots and boxes", "Checkers", "Battleships", "Reversi"]);
}
#[test]
fn party_three() {
    party(&["Five in a row", "Hex", "Mancala", "Colour flood", "Noughts and crosses"]);
}
#[test]
fn trails_and_a_finger() {
    let r = Relay::start(0).unwrap();
    let (mut a, mut b) = two(&r);
    begin(&mut a, &mut b, "Light trails");
    until(&mut [&mut a, &mut b], "the start", |x| sees(x[1], "2 still drive"));
    let t = Instant::now();
    until(&mut [&mut a, &mut b], "a while", |_| t.elapsed() > Duration::from_millis(900));
    shot(&mut a, "party_trails");
    until(&mut [&mut a, &mut b], "the end", |x| x.iter().all(|h| h.state().game_over()));
    a.state_mut().net.stop();
    until(&mut [&mut a, &mut b], "the room", |x| x.iter().all(|h| h.query_by_label("I play").is_some()));
    // Checkers by touch: a piece, then a field. The second player sees the board turned.
    begin(&mut a, &mut b, "Checkers");
    let blue = if sees(&a, "Your turn") { &mut a } else { &mut b };
    click(blue, "a3 blue");
    click(blue, "b4");
    until(&mut [&mut a, &mut b], "the piece", |x| x.iter().all(|h| h.query_by_label("b4 blue").is_some()));
}

/// The 3D games as they are played: keys that are held, a finger, a TV that watches, and robots for the rest.
#[test]
fn three_d_together() {
    three_d("Paint");
}
#[test]
fn three_d_party() {
    three_d("");
}
fn three_d(one: &str) {
    use eframe::egui::{Event, Modifiers, TouchDeviceId, TouchId, TouchPhase, pos2};
    let r = Relay::start(0).unwrap();
    let (mut a, mut b) = two(&r);
    let mut tv = player("TV", 5, (960.0, 540.0), true);
    connect(&mut tv, &r);
    let code = a.state().net.room.as_ref().unwrap().code.clone();
    tv.state_mut().net.join(&code, "TV", false);
    until(&mut [&mut a, &mut b, &mut tv], "the TV", |x| members(x[0]) == 3);
    // Time for the small pictures in the list.
    for _ in 0..40 {
        [&mut a, &mut b, &mut tv].into_iter().for_each(|h| h.step());
        std::thread::sleep(Duration::from_millis(10));
    }
    shot(&mut a, "3d_room");
    shot(&mut b, "3d_room_phone");
    shot(&mut tv, "3d_room_tv");
    // Here the processor draws, for three windows at once.
    [&mut a, &mut b, &mut tv].into_iter().for_each(|h| h.state_mut().view.as_mut().unwrap().fine = 0.35);
    let name = if one.is_empty() { "Party with 5 games" } else { games::info("paint").unwrap().name };
    {
        begin(&mut a, &mut b, name);
        let key = |h: &mut H, key: Key, pressed: bool| h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        let touch = |h: &mut H, phase, x: f32, y: f32| h.event(Event::Touch { device_id: TouchDeviceId(1), id: TouchId(4), phase, pos: pos2(x, y), force: None });
        key(&mut a, Key::ArrowRight, true);
        touch(&mut b, TouchPhase::Start, 90.0, 600.0);
        touch(&mut b, TouchPhase::Move, 90.0, 550.0);
        let t = Instant::now();
        let mut same = 0;
        while t.elapsed() < Duration::from_secs(8) {
            // Not more pictures than a real screen shows, or the graphics card gets a queue of them.
            std::thread::sleep(Duration::from_millis(25));
            [&mut a, &mut b, &mut tv].into_iter().for_each(|h| h.step());
            for h in [&b, &tv] {
                if h.state().steps() == a.state().steps() && a.state().steps() > 0 {
                    assert_eq!(h.state().sum(), a.state().sum(), "{name} after {} steps", a.state().steps());
                    same += 1;
                }
            }
            if same % 40 == 0 {
                key(&mut a, Key::Space, same % 80 == 0);
            }
        }
        assert!(same > 20, "seldom at the same step: {same}");
        // As many steps as the clock says: eight seconds at thirty, less what a slow computer drops.
        assert!(a.state().steps() > 120, "only {} steps", a.state().steps());
        shot(&mut a, &format!("3d_{}", name.len()));
        shot(&mut b, &format!("3d_{}_phone", name.len()));
        shot(&mut tv, &format!("3d_{}_tv", name.len()));
        key(&mut a, Key::ArrowRight, false);
        touch(&mut b, TouchPhase::End, 90.0, 550.0);
        a.state_mut().net.stop();
        until(&mut [&mut a, &mut b, &mut tv], "the room", |x| x.iter().all(|h| h.query_by_label("I play").is_some()));
    }
}

/// How many play and how many robots there are can be chosen with a remote control, up to 32.
#[test]
fn players_and_robots() {
    let r = Relay::start(0).unwrap();
    let mut t = player("TV", 3, (960.0, 540.0), true);
    let press = |h: &mut H, k: Key| {
        h.key_press(k);
        h.run_steps(3);
    };
    connect(&mut t, &r);
    t.run_steps(3);
    press(&mut t, Key::Enter);
    until(&mut [&mut t], "the room", |x| members(x[0]) == 1);
    press(&mut t, Key::Enter);
    until(&mut [&mut t], "a player", |x| sees(x[0], "One player"));
    let to = |h: &mut H, keys: &[Key], label: &str| {
        for _ in 0..12 {
            for k in keys {
                if h.get_by_label(label).is_focused() {
                    return;
                }
                press(h, *k);
            }
        }
        shot(h, "tv_lost_counts");
        panic!("the arrows do not reach {label}");
    };
    press(&mut t, Key::ArrowRight);
    to(&mut t, &[Key::ArrowUp], "Party with 5 games");
    press(&mut t, Key::ArrowDown);
    assert!(t.get_by_label("Players and robots").is_focused());
    press(&mut t, Key::Enter);
    t.run_steps(5);
    assert!(sees(&t, "1 + 3 = 4 of 32"));
    to(&mut t, &[Key::ArrowUp, Key::ArrowRight], "Robots +5");
    for _ in 0..9 {
        press(&mut t, Key::Enter);
    }
    assert!(sees(&t, "1 + 31 = 32 of 32"), "more than 32, or fewer");
    shot(&mut t, "tv_counts");
    press(&mut t, Key::ArrowDown);
    to(&mut t, &[Key::ArrowLeft], "Hard");
    press(&mut t, Key::Enter);
    shot(&mut t, "tv_levels");
    to(&mut t, &[Key::ArrowDown, Key::ArrowRight], "Done");
    press(&mut t, Key::Enter);
    t.run_steps(5);
    assert!(!sees(&t, "of 32"));
    assert_eq!(t.state().save_level(), "Hard");

    // By touch at the size of a phone; two people, of whom only one may play, and no robots.
    let (mut a, mut b) = two(&r);
    let mut p = player("Pia", 9, (390.0, 760.0), false);
    connect(&mut p, &r);
    p.state_mut().net.make("Pia", true);
    until(&mut [&mut p], "a room", |x| members(x[0]) == 1);
    p.run_steps(3);
    click(&mut p, "Players and robots");
    p.run_steps(5);
    shot(&mut p, "phone_counts");
    assert!(p.get_by_label("Robots +5").rect().right() < 390.0 && p.get_by_label("Players −5").rect().left() > 0.0);
    click(&mut a, "Players and robots");
    a.run_steps(5);
    for _ in 0..8 {
        click(&mut a, "Players −5");
        a.run_steps(2);
    }
    for _ in 0..5 {
        click(&mut a, "Robots −1");
        a.run_steps(2);
    }
    assert!(sees(&a, "1 + 1 = 2 of 32"), "nobody can win alone");
    for _ in 0..4 {
        click(&mut a, "Robots +5");
        a.run_steps(2);
    }
    assert!(sees(&a, "1 + 20 = 21 of 32"));
    click(&mut a, "Done");
    a.run_steps(5);
    begin(&mut a, &mut b, "Ball bash");
    a.run_steps(20);
    shot(&mut a, "counts_game");
}

/// A race on a computer and a phone, with a television that watches: the same on all three. Pictures of all that can be seen.
#[test]
fn drift_race_together() {
    use eframe::egui::{Event, Modifiers, TouchDeviceId, TouchId, TouchPhase, pos2};
    let r = Relay::start(0).unwrap();
    let (mut a, mut b) = two(&r);
    let mut tv = player("TV", 5, (960.0, 540.0), true);
    connect(&mut tv, &r);
    let code = a.state().net.room.as_ref().unwrap().code.clone();
    tv.state_mut().net.join(&code, "TV", false);
    until(&mut [&mut a, &mut b, &mut tv], "the TV", |x| members(x[0]) == 3);
    a.state_mut().save.robots = Some(10);
    shot(&mut a, "drift_list");
    click(&mut a, "Drift race");
    a.run_steps(6);
    for l in ["Next", "Next", "Obstacles", "Fewer laps", "Fewer laps"] {
        click(&mut a, l);
    }
    a.run_steps(4);
    shot(&mut a, "drift_choose");
    assert!(sees(&a, "3. Dune run") && sees(&a, "1 lap"));
    click(&mut a, "Start");
    until(&mut [&mut a, &mut b, &mut tv], "the race", |x| x.iter().all(|h| h.query_by_label("I play").is_none() && sees(h, "Dune run: 1 lap")));
    let key = |h: &mut H, key: Key, pressed: bool| h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    let touch = |h: &mut H, id, phase, x: f32, y: f32| h.event(Event::Touch { device_id: TouchDeviceId(1), id: TouchId(id), phase, pos: pos2(x, y), force: None });
    let (mut same, mut shots, t) = (0, 0, Instant::now());
    while t.elapsed() < Duration::from_secs(19) {
        std::thread::sleep(Duration::from_millis(15));
        [&mut a, &mut b, &mut tv].into_iter().for_each(|h| h.step());
        for h in [&b, &tv] {
            if h.state().steps() == a.state().steps() && a.state().steps() > 0 {
                assert_eq!(h.state().sum(), a.state().sum(), "after {} steps", a.state().steps());
                same += 1;
            }
        }
        let now = t.elapsed().as_secs_f32();
        let next = [1.0, 2.0, 13.0, 15.0, 17.5].iter().filter(|s| now > **s).count();
        if next > shots {
            shots = next;
            match next {
                1 => key(&mut a, Key::ArrowRight, true),
                2 => key(&mut a, Key::ArrowRight, false),
                4 => {
                    key(&mut a, Key::ArrowRight, true);
                    key(&mut a, Key::Space, true);
                    touch(&mut b, 1, TouchPhase::Start, 60.0, 785.0);
                    touch(&mut b, 2, TouchPhase::Start, 335.0, 785.0);
                }
                _ => {}
            }
            shot(&mut a, &format!("drift_{next}"));
            shot(&mut b, &format!("drift_{next}_phone"));
            shot(&mut tv, &format!("drift_{next}_tv"));
        }
    }
    // Nobody has to press anything to drive.
    println!("{same} times at the same step of {}", a.state().steps());
    assert!(same > 20 && a.state().steps() > 200);
    key(&mut a, Key::ArrowRight, false);
    key(&mut a, Key::Space, false);
    a.state_mut().net.stop();
    until(&mut [&mut a, &mut b, &mut tv], "the room", |x| x.iter().all(|h| h.query_by_label("I play").is_some()));
}
/// The track is chosen with a remote control.
#[test]
fn drift_race_with_a_remote_control() {
    let r = Relay::start(0).unwrap();
    let mut t = player("TV", 5, (960.0, 540.0), true);
    connect(&mut t, &r);
    click(&mut t, "New room");
    until(&mut [&mut t], "the room", |x| members(x[0]) == 1);
    if t.state().net.room.as_ref().unwrap().me().is_some_and(|m| !m.play) {
        t.state_mut().net.play(true);
        until(&mut [&mut t], "playing", |x| x[0].state().net.room.as_ref().unwrap().me().unwrap().play);
    }
    click(&mut t, "Drift race");
    t.run_steps(4);
    let press = |t: &mut H, all: &[Key]| all.iter().for_each(|k| { t.key_press(*k); t.run_steps(3) });
    assert!(t.get_by_label("Start").is_focused());
    shot(&mut t, "drift_choose_tv");
    // Up over the eight switches and the laps to the tracks.
    press(&mut t, &[Key::ArrowUp; 6]);
    assert!(["Previous", "Next", "Any track"].iter().any(|l| t.get_by_label(l).is_focused()), "not at the tracks");
    while !t.get_by_label("Next").is_focused() {
        let way = if t.get_by_label("Previous").is_focused() { Key::ArrowRight } else { Key::ArrowLeft };
        press(&mut t, &[way]);
    }
    press(&mut t, &[Key::Enter]);
    assert!(sees(&t, "2. Golden woods"));
    press(&mut t, &[Key::ArrowDown; 6]);
    assert!(t.get_by_label("Start").is_focused() || t.get_by_label("Back").is_focused());
    while !t.get_by_label("Start").is_focused() { press(&mut t, &[Key::ArrowLeft]) }
    press(&mut t, &[Key::Enter]);
    until(&mut [&mut t], "the race", |x| sees(x[0], "Golden woods: 3 laps"));
}

/// A map is made on a phone, with a ramp, and both drive on it.
#[test]
fn a_map_of_their_own() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    let r = Relay::start(0).unwrap();
    let mut a = player("Ann", 1, (390.0, 844.0), false);
    let mut b = player("Bob", 2, (1000.0, 700.0), false);
    connect(&mut a, &r);
    connect(&mut b, &r);
    click(&mut a, "New room");
    until(&mut [&mut a, &mut b], "the room", |x| members(x[0]) == 1);
    let code = a.state().net.room.as_ref().unwrap().code.clone();
    b.state_mut().net.join(&code, "Bob", true);
    until(&mut [&mut a, &mut b], "two", |x| members(x[0]) == 2);
    click(&mut a, "Drift race");
    a.run_steps(6);
    click(&mut a, "New map");
    a.run_steps(6);
    let press = |h: &mut H, at, pressed| h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    let map = a.get_by_label("Map").rect();
    assert!(map.width() > 300.0 && map.bottom() < 844.0, "{map:?}");
    let at = |p: (f32, f32)| hexaplay::drift::make::spot(map, 28.0, p);
    // A point is dragged, and it is one step back.
    let (from, to) = (at((11.0, 1.0)), at((17.0, 2.0)));
    a.hover_at(from);
    a.step();
    press(&mut a, from, true);
    a.step();
    for i in 1..8 {
        a.hover_at(from + (to - from) * i as f32 / 7.0);
        a.step();
    }
    press(&mut a, to, false);
    a.run_steps(3);
    let way = a.state().save.maps[0].way.clone();
    assert!((way[4].0 - 17.0).abs() < 1.0 && way.len() == 7, "{way:?}");
    shot(&mut a, "map_phone");
    click(&mut a, "Undo");
    assert!((a.state().save.maps[0].way[4].0 - 11.0).abs() < 0.1);
    click(&mut a, "Ramps");
    click(&mut a, "5");
    let tap = |h: &mut H, p| {
        h.hover_at(p);
        h.step();
        press(h, p, true);
        h.step();
        press(h, p, false);
        h.run_steps(3);
    };
    tap(&mut a, at((-10.0, 0.0)));
    assert!(a.state().save.maps[0].ramps.len() == 1 && a.state().save.maps[0].ramps[0].size == 4);
    shot(&mut a, "map_ramps");
    click(&mut a, "Boosts");
    click(&mut a, "Strip");
    click(&mut a, "Gate");
    tap(&mut a, at((11.0, 1.0)));
    assert!(a.state().save.maps[0].boosts.len() == 1 && a.state().save.maps[0].boosts[0].kind == 2);
    shot(&mut a, "map_boosts");
    for l in ["Meadow", "Autumn forest", "Size: Normal"] {
        click(&mut a, l);
    }
    assert!(a.state().save.maps[0].size == 50.0 && a.state().save.maps[0].biome == 2);
    // A road through itself cannot be driven.
    click(&mut a, "Road");
    let old = a.state().save.maps[0].way.clone();
    a.state_mut().save.maps[0].way.swap(1, 4);
    a.run_steps(4);
    shot(&mut a, "map_bad");
    click(&mut a, "Drive");
    assert!(a.state().steps() == 0 && a.query_by_label("Map").is_some());
    click(&mut a, "Tracks");
    a.run_steps(6);
    shot(&mut a, "map_bad_tracks");
    click(&mut a, "Start");
    assert!(sees(&a, "Drift race") && a.query_by_label("Change map").is_some());
    a.state_mut().save.maps[0].way = old;
    click(&mut a, "Change map");
    a.run_steps(6);
    shot(&mut a, "map_large");
    click(&mut a, "Drive");
    until(&mut [&mut a, &mut b], "the race", |x| x.iter().all(|h| sees(h, "My track 1: 3 laps")));
    until(&mut [&mut a, &mut b], "some steps", |x| {
        let same = x[0].state().steps() > 30 && x[0].state().steps() == x[1].state().steps();
        assert!(!same || x[0].state().sum() == x[1].state().sum());
        same
    });
    // The map is kept for the next time.
    assert_eq!(a.state().save.maps.len(), 1);
}
/// The same with nothing but a remote control.
#[test]
fn a_map_with_a_remote_control() {
    let r = Relay::start(0).unwrap();
    let mut t = player("TV", 5, (960.0, 540.0), true);
    connect(&mut t, &r);
    click(&mut t, "New room");
    until(&mut [&mut t], "the room", |x| members(x[0]) == 1);
    t.state_mut().net.play(true);
    until(&mut [&mut t], "playing", |x| x[0].state().net.room.as_ref().unwrap().me().is_some_and(|m| m.play));
    click(&mut t, "Drift race");
    t.run_steps(5);
    let press = |t: &mut H, k: Key| {
        t.key_press(k);
        t.run_steps(3);
    };
    let to = |t: &mut H, keys: &[Key], label: &str| {
        for k in keys.iter().cycle().take(40) {
            if t.query_by_label(label).is_some_and(|n| n.is_focused()) {
                return;
            }
            press(t, *k);
        }
        shot(t, "map_lost");
        panic!("the arrows do not reach {label}");
    };
    to(&mut t, &[Key::ArrowUp, Key::ArrowLeft], "New map");
    press(&mut t, Key::Enter);
    t.run_steps(5);
    assert!(t.get_by_label("Drive").is_focused());
    shot(&mut t, "map_tv");
    // The cross gets to a point, carries it, and sets it down.
    to(&mut t, &[Key::ArrowRight], "Map");
    let way = t.state().save.maps[0].way.clone();
    (0..19).for_each(|_| press(&mut t, Key::ArrowRight));
    press(&mut t, Key::ArrowUp);
    press(&mut t, Key::Enter);
    (0..6).for_each(|_| press(&mut t, Key::ArrowRight));
    shot(&mut t, "map_tv_cross");
    press(&mut t, Key::Enter);
    (0..4).for_each(|_| press(&mut t, Key::ArrowUp));
    shot(&mut t, "map_tv_cross");
    let new = t.state().save.maps[0].way.clone();
    assert!(new.len() == way.len() && new[4].0 > way[4].0 + 2.0 && (new[4].1 - way[4].1).abs() < 1.5, "{way:?} {new:?}");
    // Back leaves the map, then the builder, and never the room.
    press(&mut t, Key::Escape);
    t.run_steps(3);
    assert!(!t.get_by_label("Map").is_focused() && t.query_by_label("Leave the room").is_none());
    to(&mut t, &[Key::ArrowDown, Key::ArrowLeft], "Name: My track 1");
    press(&mut t, Key::Enter);
    t.run_steps(3);
    press(&mut t, Key::Enter);
    shot(&mut t, "map_tv_name");
    click(&mut t, "Done");
    t.run_steps(3);
    assert_eq!(t.state().save.maps[0].name, "My track 1A");
    press(&mut t, Key::Escape);
    t.run_steps(4);
    assert!(t.query_by_label("Map").is_none() && t.get_by_label("Start").is_focused() && sees(&t, "25. My track 1A"));
    shot(&mut t, "map_tv_tracks");
    press(&mut t, Key::Enter);
    until(&mut [&mut t], "the race", |x| sees(x[0], "My track 1A: 3 laps"));
}

/// Two ways to drive with a phone: turning it with two large buttons, or arrows, and with or without a button for the gas.
#[test]
fn drift_race_by_turning_the_phone() {
    use eframe::egui::{Event, TouchDeviceId, TouchId, TouchPhase, pos2};
    use hexaplay::hands;
    let r = Relay::start(0).unwrap();
    let mut a = player("Ann", 1, (390.0, 844.0), false);
    hands::pretend(None);
    // Nobody may push the car around while its steering is measured.
    a.state_mut().save.race.crash = false;
    a.state_mut().save.robots = Some(1);
    connect(&mut a, &r);
    click(&mut a, "New room");
    until(&mut [&mut a], "the room", |x| members(x[0]) == 1);
    let start = |a: &mut H| {
        click(a, "Drift race");
        a.run_steps(6);
        click(a, "Start");
        until(&mut [a], "the race", |x| sees(x[0], "Green ring: 3 laps"));
        a.run_steps(4);
    };
    let drive = |a: &mut H, secs: f32| {
        let t = Instant::now();
        while t.elapsed().as_secs_f32() < secs {
            std::thread::sleep(Duration::from_millis(12));
            a.step();
        }
    };
    let touch = |h: &mut H, phase, x: f32, y: f32| h.event(Event::Touch { device_id: TouchDeviceId(1), id: TouchId(1), phase, pos: pos2(x, y), force: None });
    start(&mut a);
    shot(&mut a, "turn_before");
    click(&mut a, "Steer: arrows");
    a.run_steps(2);
    // No answer yet: the arrows stay.
    shot(&mut a, "turn_no_answer");
    assert!(a.state().save.hands.tilt && a.query_by_label("Steer: turn phone").is_some());
    hands::pretend(Some(0.0));
    a.run_steps(2);
    shot(&mut a, "turn_ready");
    let yaw = |a: &H| a.state().turned().unwrap();
    // Right after the start, where the road is straight and the rail far away.
    (0..200).for_each(|_| if yaw(&a).1 < 9.0 { drive(&mut a, 0.1) });
    let turn = |from: f32, to: f32| (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let old = yaw(&a);
    hands::pretend(Some(18.0));
    drive(&mut a, 0.3);
    shot(&mut a, "turn_right");
    let right = yaw(&a);
    hands::pretend(Some(-25.0));
    drive(&mut a, 0.45);
    let left = yaw(&a);
    println!("{old:?} {right:?} {left:?}");
    assert!(turn(old.0, right.0) > 0.1 && turn(right.0, left.0) < -0.1, "{old:?} {right:?} {left:?}");
    a.state_mut().net.stop();
    until(&mut [&mut a], "the room again", |x| x[0].query_by_label("I play").is_some());
    // With a button for the gas, nothing moves without it.
    hands::pretend(Some(0.0));
    start(&mut a);
    click(&mut a, "Gas: automatic");
    a.run_steps(2);
    shot(&mut a, "turn_gas");
    drive(&mut a, 10.3);
    assert!(yaw(&a).1 < 1.0, "{:?}", yaw(&a));
    touch(&mut a, TouchPhase::Start, 325.0, 785.0);
    drive(&mut a, 1.5);
    shot(&mut a, "turn_gas_held");
    assert!(yaw(&a).1 > 8.0, "{:?}", yaw(&a));
    touch(&mut a, TouchPhase::End, 325.0, 785.0);
}
