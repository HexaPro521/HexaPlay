//! Sounds and music, all computed here: no files, no licences. The desktop mixes them itself, the browser does it for the web.

use std::collections::HashMap;

pub const RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Count, Go, Coin, Bad, Bump, Punch, Jump, Land, Pop, Out, Lose, Fin, Win, End, Call, Tick, Click, Skid, Boost,
    /// One of the tunes, to be repeated.
    Tune(u8),
}
pub const ALL: [Sfx; 19] = [Sfx::Count, Sfx::Go, Sfx::Coin, Sfx::Bad, Sfx::Bump, Sfx::Punch, Sfx::Jump, Sfx::Land, Sfx::Pop, Sfx::Out, Sfx::Lose, Sfx::Fin, Sfx::Win, Sfx::End, Sfx::Call, Sfx::Tick, Sfx::Click, Sfx::Skid, Sfx::Boost];
pub const TUNES: u8 = 3;

/// What a game wants to be heard and felt.
#[derive(Default)]
pub struct Ear {
    /// The sound, how loud, and how fast.
    pub list: Vec<(Sfx, f32, f32)>,
    pub music: Option<(u8, f32)>,
    /// Milliseconds that a phone shakes.
    pub buzz: u32,
}
impl Ear {
    pub fn play(&mut self, s: Sfx, loud: f32, fast: f32) {
        // The same sound many times at once is only noise.
        match self.list.iter_mut().find(|x| x.0 == s) {
            Some(x) => x.1 = x.1.max(loud),
            None => self.list.push((s, loud, fast)),
        }
    }
}

// Making them ----------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Triangle,
    /// How much of it is up.
    Pulse(f32),
}
struct Tape(Vec<f32>);
impl Tape {
    fn new(secs: f32) -> Tape {
        Tape(vec![0.0; (secs * RATE as f32) as usize])
    }
    /// Beyond the end it goes on at the start, so that music repeats without a gap.
    fn add(&mut self, at: usize, x: f32) {
        let n = self.0.len();
        self.0[at % n] += x;
    }
    /// A tone that slides from one pitch to another and fades away.
    fn tone(&mut self, at: f32, long: f32, (from, to): (f32, f32), wave: Wave, loud: f32) {
        let (start, n) = ((at * RATE as f32) as usize, (long * RATE as f32) as usize);
        let mut ph = 0.0f32;
        for i in 0..n {
            let k = i as f32 / n as f32;
            ph = (ph + from * (to / from).powf(k) / RATE as f32).fract();
            let x = match wave {
                Wave::Sine => (ph * std::f32::consts::TAU).sin(),
                Wave::Triangle => 1.0 - 4.0 * (ph - 0.5).abs(),
                Wave::Pulse(w) => if ph < w { 0.6 } else { -0.6 },
            };
            let env = (i as f32 / 60.0).min(1.0) * (1.0 - k) * (1.0 - k * 0.5);
            self.add(start + i, x * env * loud);
        }
    }
    /// Hiss; `dark` from 0 to 1 takes the high part away.
    fn hiss(&mut self, at: f32, long: f32, (from, to): (f32, f32), loud: f32) {
        let (start, n) = ((at * RATE as f32) as usize, (long * RATE as f32) as usize);
        let mut r = crate::rng::Rng::new(at.to_bits() as u64 + 7);
        let mut low = 0.0;
        for i in 0..n {
            let k = i as f32 / n as f32;
            let dark = from + (to - from) * k;
            low += (r.below(2001) as f32 / 1000.0 - 1.0 - low) * (1.0 - dark);
            self.add(start + i, low * (i as f32 / 40.0).min(1.0) * (1.0 - k) * (1.0 - k) * loud);
        }
    }
    /// As loud as asked for at its loudest point.
    fn level(mut self, to: f32) -> Vec<f32> {
        let top = self.0.iter().fold(1e-6f32, |a, x| a.max(x.abs()));
        self.0.iter_mut().for_each(|x| *x *= to / top);
        self.0
    }
}
fn note(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

pub fn make(s: Sfx) -> Vec<f32> {
    use Wave::*;
    let run = |notes: &[f32], step: f32, long: f32, w: Wave| {
        let mut t = Tape::new(step * notes.len() as f32 + long);
        notes.iter().enumerate().for_each(|(i, n)| {
            let last = i + 1 == notes.len();
            t.tone(i as f32 * step, if last { long } else { long * 0.6 }, (note(*n), note(*n)), w, 1.0);
        });
        t
    };
    match s {
        Sfx::Tune(k) => tune(k),
        Sfx::Count => run(&[69.0], 0.0, 0.22, Pulse(0.5)).level(0.45),
        Sfx::Go => {
            let mut t = Tape::new(0.7);
            [69.0, 73.0, 76.0, 81.0].iter().for_each(|n| t.tone(0.0, 0.65, (note(*n), note(*n)), Pulse(0.3), 1.0));
            t.hiss(0.0, 0.3, (0.2, 0.8), 1.5);
            t.level(0.6)
        }
        Sfx::Coin => run(&[83.0, 88.0], 0.06, 0.3, Pulse(0.25)).level(0.4),
        Sfx::Bad => {
            let mut t = Tape::new(0.4);
            t.tone(0.0, 0.38, (190.0, 90.0), Pulse(0.5), 1.0);
            t.tone(0.0, 0.38, (201.0, 95.0), Pulse(0.5), 1.0);
            t.level(0.5)
        }
        Sfx::Bump => {
            let mut t = Tape::new(0.25);
            t.tone(0.0, 0.22, (240.0, 55.0), Sine, 1.0);
            t.hiss(0.0, 0.07, (0.3, 0.9), 1.4);
            t.level(0.85)
        }
        Sfx::Skid => {
            let mut t = Tape::new(0.26);
            t.tone(0.0, 0.25, (980.0, 880.0), Triangle, 0.5);
            t.tone(0.02, 0.2, (1240.0, 1130.0), Sine, 0.3);
            t.hiss(0.0, 0.25, (0.4, 0.6), 0.8);
            t.level(0.35)
        }
        Sfx::Boost => {
            let mut t = Tape::new(0.6);
            t.hiss(0.0, 0.58, (0.95, 0.4), 1.2);
            t.tone(0.0, 0.5, (140.0, 520.0), Triangle, 0.6);
            t.level(0.55)
        }
        Sfx::Punch => {
            let mut t = Tape::new(0.18);
            t.hiss(0.0, 0.17, (0.9, 0.3), 1.0);
            t.level(0.45)
        }
        Sfx::Jump => {
            let mut t = Tape::new(0.2);
            t.tone(0.0, 0.19, (260.0, 640.0), Pulse(0.4), 1.0);
            t.level(0.35)
        }
        Sfx::Land => {
            let mut t = Tape::new(0.14);
            t.tone(0.0, 0.12, (150.0, 60.0), Sine, 1.0);
            t.hiss(0.0, 0.08, (0.8, 0.95), 1.5);
            t.level(0.5)
        }
        Sfx::Pop => {
            let mut t = Tape::new(0.3);
            t.hiss(0.0, 0.28, (0.1, 0.9), 1.6);
            t.tone(0.0, 0.12, (700.0, 180.0), Sine, 1.0);
            t.level(0.6)
        }
        Sfx::Out => {
            let mut t = Tape::new(0.55);
            t.tone(0.0, 0.5, (900.0, 110.0), Triangle, 1.0);
            t.hiss(0.36, 0.18, (0.5, 0.9), 0.9);
            t.level(0.55)
        }
        Sfx::Lose => {
            let mut t = run(&[67.0, 63.0, 60.0, 55.0], 0.13, 0.5, Pulse(0.35));
            t.tone(0.0, 0.3, (200.0, 40.0), Sine, 2.0);
            t.level(0.6)
        }
        Sfx::Fin => run(&[72.0, 76.0, 79.0, 84.0], 0.07, 0.4, Pulse(0.3)).level(0.5),
        Sfx::Win => {
            let mut t = Tape::new(1.9);
            for (n, (at, long)) in [(67.0, (0.0, 0.14)), (72.0, (0.13, 0.14)), (76.0, (0.26, 0.14)), (79.0, (0.39, 0.3)), (76.0, (0.62, 0.14)), (84.0, (0.76, 1.05))] {
                [0.0, 4.0, 7.0].iter().for_each(|k| t.tone(at, long * 1.15, (note(n - 12.0 + k), note(n - 12.0 + k)), Triangle, 0.6));
                t.tone(at, long, (note(n), note(n)), Pulse(0.3), 1.0);
            }
            t.hiss(0.76, 0.9, (0.0, 0.3), 0.7);
            t.level(0.75)
        }
        Sfx::End => run(&[72.0, 67.0, 64.0, 60.0], 0.12, 0.6, Triangle).level(0.55),
        Sfx::Call => run(&[76.0, 81.0], 0.08, 0.25, Triangle).level(0.55),
        Sfx::Tick => run(&[93.0], 0.0, 0.07, Triangle).level(0.4),
        Sfx::Click => run(&[86.0], 0.0, 0.05, Triangle).level(0.35),
    }
}

/// Eight bars of drums, bass, chords and a melody, eight letters to a bar: a dot is a pause, capitals are an octave higher.
fn tune(k: u8) -> Vec<f32> {
    use Wave::*;
    let (bpm, high, chords, melody) = match k % TUNES {
        0 => (138.0, 72.0, [(48.0, 4.0), (43.0, 4.0), (45.0, 3.0), (41.0, 4.0), (48.0, 4.0), (43.0, 4.0), (41.0, 4.0), (43.0, 4.0)], "e.g.age.d.g.bag.c.e.age.a.g.f.d.e.g.agC.b.g.d.g.f.a.C.a.g.a.b.D."),
        1 => (154.0, 72.0, [(45.0, 3.0), (41.0, 4.0), (48.0, 4.0), (43.0, 4.0), (45.0, 3.0), (41.0, 4.0), (38.0, 3.0), (40.0, 4.0)], "a.aC.a.ec.f.a.f.g.ge.g.Cb.g.d.b.a.aC.D.EC.a.f.a.d.df.a.fe.s.b.s."),
        _ => (124.0, 72.0, [(38.0, 3.0), (43.0, 4.0), (38.0, 3.0), (43.0, 4.0), (46.0, 4.0), (48.0, 4.0), (45.0, 4.0), (45.0, 4.0)], "d..f..a.g..b..D.d..fa.C.b.a.g.f.t.a.f.d.c.e.g.C.a..K..E.K.a.e.k."),
    };
    let step = 60.0 / bpm / 2.0;
    let mut t = Tape::new(step * 64.0);
    for bar in 0..8 {
        let (root, third) = chords[bar];
        for s in 0..8 {
            let at = (bar * 8 + s) as f32 * step;
            // Drums.
            if s % 4 == 0 || k == 2 && s == 3 || bar % 4 == 3 && s == 7 {
                t.tone(at, 0.16, (150.0, 42.0), Sine, 1.5);
            }
            if s % 4 == 2 {
                t.hiss(at, 0.13, (0.15, 0.4), 0.9);
                t.tone(at, 0.07, (260.0, 170.0), Triangle, 0.5);
            }
            t.hiss(at + if s % 2 == 1 { step * 0.06 } else { 0.0 }, 0.035, (0.0, 0.0), if s % 2 == 1 { 0.34 } else { 0.2 });
            // Bass: the root, sometimes an octave or a fifth higher.
            let up = [0.0, 0.0, 12.0, 0.0, 7.0, 0.0, 12.0, 7.0][s];
            if k != 2 || [0, 3, 4, 6].contains(&s) {
                t.tone(at, step * 0.95, (note(root + up), note(root + up)), Triangle, 1.05);
            }
            // Chords between the beats.
            if s % 2 == 1 {
                [0.0, third, 7.0].iter().for_each(|n| t.tone(at, step * 0.7, (note(root + 12.0 + n), note(root + 12.0 + n)), Pulse(0.5), 0.16));
            }
            let c = melody.as_bytes()[bar * 8 + s] as char;
            let n = match c.to_ascii_lowercase() { 'c' => 0.0, 'k' => 1.0, 'd' => 2.0, 'e' => 4.0, 'f' => 5.0, 'g' => 7.0, 's' => 8.0, 'a' => 9.0, 't' => 10.0, 'b' => 11.0, _ => continue };
            let f = note(high + n + if c.is_ascii_uppercase() { 12.0 } else { 0.0 });
            t.tone(at, step * 1.7, (f, f), Pulse(0.25), 0.42);
            // An echo.
            t.tone(at + step * 1.5, step, (f, f), Pulse(0.25), 0.12);
        }
    }
    t.level(0.8)
}

// Playing them ---------------------------------------------------------------------------

pub struct Sound {
    pub fx: bool,
    pub music: bool,
    /// This device may make sounds at all; tests may not.
    on: bool,
    now: Option<(u8, f32)>,
    out: out::Out,
}
impl Sound {
    pub fn new(on: bool) -> Sound {
        Sound { fx: true, music: true, on, now: None, out: Default::default() }
    }
    pub fn play(&mut self, s: Sfx, loud: f32, fast: f32) {
        if self.on && self.fx {
            self.out.play(s, loud.clamp(0.0, 1.0), fast);
        }
    }
    pub fn hear(&mut self, e: Ear) {
        for (s, loud, fast) in e.list {
            self.play(s, loud, fast);
        }
        if self.on && e.buzz > 0 {
            self.out.buzz(e.buzz);
        }
        let want = e.music.filter(|_| self.on && self.music);
        if want != self.now {
            self.now = want;
            self.out.music(want);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod out {
    use super::*;
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(module = "/web/bridge.js")]
    extern "C" {
        fn sound_load(id: u32, rate: u32, data: &[f32]);
        fn sound_play(id: u32, loud: f32, fast: f32);
        fn sound_music(id: i32, fast: f32);
        fn buzz(ms: u32);
    }
    #[derive(Default)]
    pub struct Out {
        have: HashMap<Sfx, u32>,
    }
    impl Out {
        fn id(&mut self, s: Sfx) -> u32 {
            let n = self.have.len() as u32;
            *self.have.entry(s).or_insert_with(|| {
                sound_load(n, RATE, &make(s));
                n
            })
        }
        pub fn play(&mut self, s: Sfx, loud: f32, fast: f32) {
            sound_play(self.id(s), loud, fast);
        }
        pub fn music(&mut self, m: Option<(u8, f32)>) {
            match m {
                Some((k, fast)) => sound_music(self.id(Sfx::Tune(k)) as i32, fast),
                None => sound_music(-1, 1.0),
            }
        }
        pub fn buzz(&mut self, ms: u32) {
            buzz(ms);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod out {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::{Arc, Mutex};

    struct Voice {
        data: Arc<Vec<f32>>,
        at: f64,
        fast: f64,
        loud: f32,
    }
    impl Voice {
        fn next(&mut self, step: f64, again: bool) -> Option<f32> {
            let n = self.data.len();
            if self.at as usize >= n {
                if !again { return None }
                self.at %= n as f64;
            }
            let i = self.at as usize;
            let (a, b) = (self.data[i], self.data.get(i + 1).copied().unwrap_or(if again { self.data[0] } else { 0.0 }));
            let k = self.at.fract() as f32;
            self.at += self.fast * step;
            Some((a + (b - a) * k) * self.loud)
        }
    }
    #[derive(Default)]
    pub struct Mix {
        voices: Vec<Voice>,
        music: Option<(u8, Voice)>,
    }
    impl Mix {
        /// `step`: how many samples of ours one of the device's is.
        pub fn fill(&mut self, out: &mut [f32], channels: usize, step: f64) {
            for f in out.chunks_mut(channels.max(1)) {
                let mut x = self.music.as_mut().and_then(|m| m.1.next(step, true)).unwrap_or(0.0);
                self.voices.retain_mut(|v| v.next(step, false).map(|y| x += y).is_some());
                // Never harder than the speaker can do.
                f.fill((x * 0.8).tanh());
            }
        }
    }
    #[derive(Default)]
    pub struct Out {
        have: HashMap<Sfx, Arc<Vec<f32>>>,
        mix: Arc<Mutex<Mix>>,
        stream: Option<cpal::Stream>,
        tried: bool,
    }
    impl Out {
        fn open(&self) -> Option<cpal::Stream> {
            let dev = cpal::default_host().default_output_device()?;
            let cfg = dev.default_output_config().ok()?;
            if cfg.sample_format() != cpal::SampleFormat::F32 {
                return None;
            }
            let config: cpal::StreamConfig = cfg.into();
            let (ch, step, mix) = (config.channels as usize, RATE as f64 / config.sample_rate as f64, self.mix.clone());
            let s = dev.build_output_stream(config, move |o: &mut [f32], _: &cpal::OutputCallbackInfo| if let Ok(mut m) = mix.lock() { m.fill(o, ch, step) }, |_| {}, None).ok()?;
            s.play().ok()?;
            Some(s)
        }
        fn voice(&mut self, s: Sfx, loud: f32, fast: f32) -> Option<Voice> {
            // Without a speaker, the games are silent.
            if !self.tried {
                self.tried = true;
                self.stream = self.open();
            }
            self.stream.as_ref()?;
            let data = self.have.entry(s).or_insert_with(|| Arc::new(make(s))).clone();
            Some(Voice { data, at: 0.0, fast: fast as f64, loud })
        }
        pub fn play(&mut self, s: Sfx, loud: f32, fast: f32) {
            if let Some(v) = self.voice(s, loud, fast) && let Ok(mut m) = self.mix.lock() && m.voices.len() < 24 {
                m.voices.push(v);
            }
        }
        pub fn music(&mut self, k: Option<(u8, f32)>) {
            // The same one, only faster, goes on where it is.
            if let Some((k, fast)) = k && let Ok(mut m) = self.mix.lock() && let Some((_, v)) = m.music.as_mut().filter(|m| m.0 == k) {
                v.fast = fast as f64;
                return;
            }
            let v = k.and_then(|(k, fast)| Some((k, self.voice(Sfx::Tune(k), 0.3, fast)?)));
            if let Ok(mut m) = self.mix.lock() {
                m.music = v;
            }
        }
        pub fn buzz(&mut self, _: u32) {}
    }
    /// Needs a computer with a speaker: `cargo test speaker -- --ignored`. Plays without being heard.
    #[cfg(test)]
    #[test]
    #[ignore]
    fn speaker() {
        let mut o = Out::default();
        o.play(Sfx::Win, 0.0, 1.0);
        assert!(o.stream.is_some(), "no sound device can be opened");
        std::thread::sleep(std::time::Duration::from_millis(2600));
        assert!(o.mix.lock().unwrap().voices.is_empty(), "the device does not ask for sound");
    }
    #[cfg(test)]
    #[test]
    fn mixing() {
        let mut m = Mix::default();
        for _ in 0..24 {
            m.voices.push(Voice { data: Arc::new(make(Sfx::Win)), at: 0.0, fast: 1.0, loud: 1.0 });
        }
        m.music = Some((0, Voice { data: Arc::new(make(Sfx::Tune(0))), at: 0.0, fast: 1.2, loud: 0.3 }));
        let mut out = vec![0.0; 48_000 * 2 * 3];
        m.fill(&mut out, 2, RATE as f64 / 48_000.0);
        assert!(m.voices.is_empty() && out.iter().all(|x| x.abs() <= 1.0) && out.iter().any(|x| x.abs() > 0.2));
        // The music goes on after everything else is over.
        assert!(out[out.len() - 9000..].iter().any(|x| x.abs() > 0.02));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sound_can_be_heard() {
        for s in ALL.into_iter().chain((0..TUNES).map(Sfx::Tune)) {
            let x = make(s);
            let top = x.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(x.iter().all(|x| x.is_finite()) && (0.3..0.9).contains(&top), "{s:?} {top}");
            let secs = x.len() as f32 / RATE as f32;
            let tune = matches!(s, Sfx::Tune(_));
            assert!(if tune { (12.0..16.0).contains(&secs) } else { secs < 2.0 }, "{s:?} takes {secs} s");
            // No click at the end of a sound.
            assert!(tune || x[x.len() - 20..].iter().all(|x| x.abs() < 0.05), "{s:?} stops too suddenly");
        }
    }
}
