//! Every 3D game drawn off-screen, as a watcher sees it and on a phone. Pictures are left in target/tmp/shots.

use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use hexaplay::arena::{self, render::Renderer, world::{Level, READY}};
use hexaplay::art::Art;
use hexaplay::games::{Cx, Table};
use serde_json::json;

struct Show {
    art: Art,
    view: Option<Renderer>,
    table: Box<dyn Table>,
    now: f64,
    heard: Vec<hexaplay::sound::Sfx>,
    music: usize,
}
impl eframe::App for Show {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let p = hexa_ui::Palette::new(&hexa_ui::PLAY, true);
        let names = ["Ann".to_string(), "Bob".to_string()];
        let mut cx = Cx { p, art: &self.art, view: self.view.as_mut(), now: self.now, moving: true, tv: false, seat: Some(0), names: &names, here: &[true, true], leads: false, act: vec![], say: vec![], hands: Default::default(), ear: Default::default() };
        self.table.show(ui, &mut cx);
        self.heard.extend(cx.ear.list.iter().map(|s| s.0));
        self.music += cx.ear.music.is_some() as usize;
    }
}
fn harness(size: (f32, f32)) -> Harness<'static, Show> {
    Harness::builder().with_size(vec2(size.0, size.1)).wgpu().build_eframe(|cc| {
        cc.egui_ctx.set_fonts(hexa_ui::fonts());
        hexa_ui::install(&cc.egui_ctx, &hexa_ui::PLAY);
        Show { art: Art::new(&cc.egui_ctx), view: cc.wgpu_render_state.as_ref().map(Renderer::new), table: arena::make("coins", 2, None, Level::Normal, 1).unwrap(), now: 0.0, heard: vec![], music: 0 }
    })
}
/// The drift race in every biome, in the rain, with many, and its end.
#[test]
fn drift_race_pictures() {
    use hexaplay::drift::{self, Pick};
    let mut h = harness((640.0, 400.0));
    let rain = Pick { rain: true, things: true, laps: 1, ..Pick::default() };
    for (name, track, pick, robots, steps) in [("meadow", 0, rain, 30, 430), ("snow", 3, rain, 8, 480), ("night", 12, Pick::default(), 20, 500), ("giant", 23, Pick::default(), 6, 700), ("end", 10, rain, 9, 1900), ("slides", 7, Pick { once: true, slide: true, things: true, laps: 1, ..Pick::default() }, 30, 560)] {
        let mut t = drift::make(Pick { track, ..pick }, None, 2, Some(robots), if name == "slides" { Level::Extreme } else { Level::Mixed }, 4);
        t.apply(None, &json!({"away": 1}), 0.0);
        if name == "end" { t.apply(None, &json!({"away": 0}), 0.0) }
        (0..steps).for_each(|_| t.apply(None, &json!({"t": 1}), 0.0));
        assert_eq!(t.over(), name == "end", "{name}");
        h.state_mut().table = t;
        h.state_mut().now += 1.0;
        h.run_steps(3);
        let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots").join("3d");
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("drift-{name}.png"))).unwrap();
    }
}
/// Draws the game after so many steps; the picture must not be empty.
fn shot(h: &mut Harness<'static, Show>, id: &str, steps: i32, name: &str) {
    crowd(h, id, None, steps, name);
}
fn crowd(h: &mut Harness<'static, Show>, id: &str, robots: Option<usize>, steps: i32, name: &str) {
    let mut t = arena::make(id, 2, robots, Level::Normal, 11).unwrap();
    // Robots play for both.
    t.apply(None, &json!({"away": 0}), 0.0);
    t.apply(None, &json!({"away": 1}), 0.0);
    (0..steps).for_each(|_| t.apply(None, &json!({"t": 1}), 0.0));
    h.state_mut().table = t;
    h.state_mut().now += 1.0;
    h.run_steps(2);
    let i = h.render().unwrap();
    let mut colors: Vec<_> = i.pixels().step_by(97).map(|p| [p[0] / 24, p[1] / 24, p[2] / 24]).collect();
    colors.sort();
    colors.dedup();
    assert!(colors.len() > 12, "{id} shows nearly nothing: {}", colors.len());
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots").join("3d");
    std::fs::create_dir_all(&d).unwrap();
    i.save(d.join(format!("{name}.png"))).unwrap();
}
fn some(part: usize) {
    let mut h = harness((640.0, 400.0));
    for m in arena::all().skip(part).step_by(3) {
        shot(&mut h, m.id, READY + 190, m.id);
    }
}
#[test]
fn a_third_of_all_games() {
    some(0);
}
#[test]
fn another_third() {
    some(1);
}
#[test]
fn the_last_third() {
    some(2);
}
/// The same with 32 in a game.
fn full(part: usize) {
    let mut h = harness((640.0, 400.0));
    for m in arena::all().skip(part).step_by(3) {
        crowd(&mut h, m.id, Some(30), READY + 100, &format!("32-{}", m.id));
    }
}
#[test]
fn a_third_with_everybody() {
    full(0);
}
#[test]
fn another_third_with_everybody() {
    full(1);
}
#[test]
fn the_last_third_with_everybody() {
    full(2);
    let mut h = harness((390.0, 760.0));
    crowd(&mut h, "paint", Some(30), READY + 100, "32-phone");
    crowd(&mut h, "coins", Some(30), READY + 45 * 30 + 50, "32-phone-end");
    let mut h = harness((960.0, 540.0));
    crowd(&mut h, "coins", Some(30), READY + 45 * 30 + 50, "32-wide-end");
}
#[test]
fn on_a_phone_and_around_the_game() {
    let mut h = harness((390.0, 760.0));
    for id in ["paint", "obstacles", "goals", "beat", "karts", "gallery"] {
        shot(&mut h, id, READY + 190, &format!("phone-{id}"));
    }
    shot(&mut h, "sumo", 40, "phone-intro");
    shot(&mut h, "coins", READY + 45 * 30 + 50, "phone-end");
    let mut h = harness((960.0, 600.0));
    shot(&mut h, "bridge", READY + 40, "wide-bridge");
    shot(&mut h, "party5", 40, "wide-intro");
    // Far enough for the ranking after the first game.
    let mut t = arena::make("party5", 2, None, Level::Normal, 11).unwrap();
    let mut n = 0;
    while t.points().unwrap().iter().all(|p| *p == 0) {
        t.apply(None, &json!({"t": 1}), 0.0);
        n += 1;
    }
    shot(&mut h, "party5", n + 20, "wide-ranking");
}

/// Games played picture by picture, as people see them: they can be heard, and the moments that count are shown.
fn alive(id: &str, robots: usize, shots: &[i32], sounds: &[hexaplay::sound::Sfx]) {
    let mut h = harness((640.0, 400.0));
    let mut t = arena::make(id, 2, Some(robots), Level::Normal, 11).unwrap();
    t.apply(None, &json!({"away": 0}), 0.0);
    t.apply(None, &json!({"away": 1}), 0.0);
    h.state_mut().table = t;
    let mut n = 0;
    while !h.state().table.over() {
        n += 1;
        let now = n as f64 / 30.0;
        h.state_mut().now = now;
        h.state_mut().table.apply(None, &json!({"t": 1}), now);
        // Every second step is enough, and now and then the graphics card has to catch up.
        if n % 2 == 0 || shots.contains(&n) {
            h.step();
        }
        if n % 40 == 0 {
            h.render().unwrap();
        }
        if shots.contains(&n) {
            let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots").join("3d");
            h.render().unwrap().save(d.join(format!("feel-{id}-{n}.png"))).unwrap();
        }
    }
    let all = h.state().heard.clone();
    let mut each: Vec<(String, usize)> = vec![];
    all.iter().map(|s| format!("{s:?}")).for_each(|s| match each.iter_mut().find(|e| e.0 == s) { Some(e) => e.1 += 1, None => each.push((s, 1)) });
    println!("{id}: {n} steps, music {}, {each:?}", h.state().music);
    assert!(h.state().music > 100, "{id} has no music");
    sounds.iter().for_each(|s| assert!(all.contains(s), "{id}: {s:?} is never heard"));
}
#[test]
fn alive_bumpers() {
    use hexaplay::sound::Sfx::*;
    alive("bumpers", 4, &[80, 150, 200, 250, 300, 350, 400, 450, 500, 550, 600, 640, 680, 720], &[Count, Go, Bump, Out, Punch]);
}
#[test]
fn alive_coins_and_races() {
    use hexaplay::sound::Sfx::*;
    alive("coins", 2, &[140, 300, 500, 900, 1480, 1500, 1520], &[Count, Go, Coin, Tick]);
    alive("hurdles", 2, &[200, 300, 400, 460, 500], &[Jump, Land, Fin]);
}

/// Who is out sees somebody who still drives.
#[test]
fn out_of_the_drift_race() {
    use hexaplay::drift::{self, Pick};
    let mut h = harness((390.0, 760.0));
    let names = ["Ann".to_string(), "Bob".to_string()];
    let mut found = false;
    for seed in 0..40 {
        let mut t = drift::make(Pick { track: seed as usize % 20, once: true, slide: true, things: true, ..Pick::default() }, None, 2, Some(30), Level::Extreme, seed);
        let out = |t: &dyn Table| t.line(&names, Some(0)).starts_with("You are out");
        let way = 6 + seed as i64 % 2;
        for k in 0..2400 {
            // Left and right over the road, until something is in the way.
            if k % 25 == 0 { t.apply(Some(0), &json!(68 + if k % 50 == 0 { way } else { 16 - way }), 0.0) }
            t.apply(None, &json!({"t": 1}), 0.0);
            if t.over() || out(&*t) { break }
        }
        println!("{seed}: {} {}", t.over(), t.line(&names, Some(0)));
        if t.over() || !out(&*t) { continue }
        (0..60).for_each(|_| t.apply(None, &json!({"t": 1}), 0.0));
        if t.over() { continue }
        h.state_mut().table = t;
        h.state_mut().now += 1.0;
        h.run_steps(4);
        h.render().unwrap().save(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots").join("3d").join("drift-out.png")).unwrap();
        found = true;
        break;
    }
    assert!(found);
}
