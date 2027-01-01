//! The tracks of the race, from HexaGames.

use super::rules::{ROOM, Track};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::sync::Arc;

/// The names of the biomes. The first six are those of the rolling rock.
pub const BIOMES: [&str; 12] = ["Meadow", "Autumn forest", "Desert", "Snow", "Jungle", "Volcano", "Cherry blossom", "Savanna", "Night", "Red planet", "Swamp", "Beach"];

/// Something that is put on the road: where, as a part of the whole way, how large or fast it is from 0, and what kind it is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Saved", into = "(f32, u8, u8)")]
pub struct Put {
    pub at: f32,
    pub size: u8,
    pub kind: u8,
}
/// Maps from before sizes only know the place.
#[derive(Deserialize)]
#[serde(untagged)]
enum Saved {
    Old(f32),
    New(f32, u8, u8),
}
impl From<Saved> for Put {
    fn from(s: Saved) -> Put {
        match s {
            Saved::Old(at) => at.into(),
            Saved::New(at, size, kind) => Put { at, size, kind },
        }
    }
}
impl From<f32> for Put {
    fn from(at: f32) -> Put {
        Put { at, size: 1, kind: 0 }
    }
}
impl From<Put> for (f32, u8, u8) {
    fn from(p: Put) -> (f32, u8, u8) {
        (p.at, p.size, p.kind)
    }
}
/// What gives a boost: a strip on the road, a gate over all of it, and a pad that throws a car up.
pub const BOOSTERS: [&str; 3] = ["Strip", "Gate", "Jump"];

/// How much higher the land is because the road goes up there. Only for the eyes.
#[derive(Debug)]
pub struct Lift {
    from: [f32; 2],
    wide: usize,
    all: Vec<f32>,
}
impl Lift {
    const CELL: f32 = 8.0;
    /// So far beside the road, the land is as it was.
    const FAR: f32 = 110.0;
    pub fn new(t: &Track) -> Option<Arc<Lift>> {
        if t.up.iter().all(|u| *u == 0.0) {
            return None;
        }
        let edge = |j: usize, f: fn(f32, f32) -> f32| t.at.iter().map(|a| a[j]).reduce(f).unwrap_or(0.0);
        let from = [0, 1].map(|j| edge(j, f32::min) - Lift::FAR - Lift::CELL);
        let size = [0, 1].map(|j| ((edge(j, f32::max) + Lift::FAR + Lift::CELL - from[j]) / Lift::CELL) as usize + 2);
        let (wide, n) = (size[0], size[0] * size[1]);
        // The sum of heights, of their weights, and the largest weight.
        let mut sum = vec![[0.0f32; 3]; n];
        let reach = (Lift::FAR / Lift::CELL) as i32;
        for (a, up) in t.at.iter().zip(&t.up).step_by(3) {
            let c = [0, 1].map(|j| ((a[j] - from[j]) / Lift::CELL).round() as i32);
            for z in (c[1] - reach).max(0)..=(c[1] + reach).min(size[1] as i32 - 1) {
                for x in (c[0] - reach).max(0)..=(c[0] + reach).min(wide as i32 - 1) {
                    let d = (from[0] + x as f32 * Lift::CELL - a[0]).powi(2) + (from[1] + z as f32 * Lift::CELL - a[1]).powi(2);
                    let w = 1.0 / ((d + 9.0) * (d + 9.0));
                    let s = &mut sum[z as usize * wide + x as usize];
                    *s = [s[0] + w * up, s[1] + w, s[2].max(w)];
                }
            }
        }
        let all = sum
            .iter()
            .map(|s| {
                if s[1] == 0.0 {
                    return 0.0;
                }
                let d = (1.0 / s[2].sqrt() - 9.0).max(0.0).sqrt();
                let k = ((Lift::FAR - d) / (Lift::FAR - 20.0)).clamp(0.0, 1.0);
                s[0] / s[1] * k * k * (3.0 - 2.0 * k)
            })
            .collect();
        Some(Arc::new(Lift { from, wide, all }))
    }
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let (x, z) = ((x - self.from[0]) / Lift::CELL, (z - self.from[1]) / Lift::CELL);
        let (i, k) = (x.floor(), z.floor());
        if i < 0.0 || k < 0.0 || i as usize + 1 >= self.wide || (k as usize + 2) * self.wide > self.all.len() {
            return 0.0;
        }
        let (u, v, n) = (x - i, z - k, k as usize * self.wide + i as usize);
        let row = |n: usize| self.all[n] + (self.all[n + 1] - self.all[n]) * u;
        row(n) + (row(n + self.wide) - row(n)) * v
    }
}

#[derive(Clone, Debug)]
pub struct Level {
    pub name: Cow<'static, str>,
    pub biome: usize,
    /// Half of the width of the road.
    pub half: f32,
    /// How high its hills are, and how well the tyres hold.
    pub hills: f32,
    pub grip: f32,
    /// In tens of metres, round and round. The start is at the first one, towards the second.
    pub way: Cow<'static, [(f32, f32)]>,
    /// Where the ramps are, as parts of the whole way. Without this, they go where the road is straight.
    pub ramps: Option<Vec<Put>>,
    /// The same for the strips that give a boost.
    pub pads: Option<Vec<Put>>,
    /// How high the road is at each point of `way`, in metres. Empty where it is flat.
    pub ups: Vec<f32>,
    /// The land that belongs to it, once the race has begun.
    pub lift: Option<Arc<Lift>>,
}
impl Level {
    /// The same track the other way round.
    pub fn back(&self) -> Level {
        let mut way = self.way.to_vec();
        way[1..].reverse();
        let mut ups = self.ups.clone();
        ups.resize(way.len(), 0.0);
        ups[1..].reverse();
        let turn = |v: &Option<Vec<Put>>| v.as_ref().map(|v| v.iter().rev().map(|r| Put { at: (1.0 - r.at).rem_euclid(1.0), ..*r }).collect());
        Level { way: way.into(), ramps: turn(&self.ramps), pads: turn(&self.pads), ups, ..self.clone() }
    }
}
const fn level(name: &'static str, biome: usize, half: f32, hills: f32, grip: f32, way: &'static [(f32, f32)]) -> Level {
    Level { name: Cow::Borrowed(name), biome, half, hills, grip, way: Cow::Borrowed(way), ramps: None, pads: None, ups: Vec::new(), lift: None }
}
/// The leader sends the number of a track, so raise `net::VERSION` when they change.
pub static LEVELS: [Level; 24] = [
    level("Green ring", 0, 7.5, 5.0, 1.0, &[(0.0, 0.0), (0.0, 12.0), (4.0, 20.0), (12.0, 22.0), (19.0, 17.0), (18.0, 9.0), (22.0, 2.0), (17.0, -6.0), (7.0, -9.0), (1.0, -7.0)]),
    level("Golden woods", 1, 7.0, 8.0, 1.0, &[(0.0, 0.0), (0.0, 10.0), (-5.0, 17.0), (-1.0, 25.0), (9.0, 24.0), (12.0, 16.0), (19.0, 14.0), (24.0, 6.0), (20.0, -4.0), (11.0, -5.0), (3.0, -8.0)]),
    level("Dune run", 2, 8.0, 11.0, 0.9, &[(0.0, 0.0), (0.0, 14.0), (7.0, 22.0), (18.0, 20.0), (21.0, 11.0), (30.0, 9.0), (36.0, 1.0), (31.0, -9.0), (20.0, -8.0), (12.0, -13.0), (3.0, -10.0)]),
    level("Frozen bay", 3, 8.0, 5.0, 0.62, &[(0.0, 0.0), (0.0, 11.0), (6.0, 17.0), (13.0, 13.0), (20.0, 17.0), (28.0, 13.0), (27.0, 3.0), (18.0, 1.0), (17.0, -8.0), (8.0, -12.0), (1.0, -8.0)]),
    level("Palm coast", 4, 7.0, 7.0, 1.0, &[(0.0, 0.0), (0.0, 9.0), (-6.0, 15.0), (-4.0, 24.0), (5.0, 26.0), (9.0, 18.0), (16.0, 18.0), (20.0, 26.0), (29.0, 24.0), (30.0, 14.0), (22.0, 9.0), (24.0, 0.0), (16.0, -7.0), (5.0, -8.0)]),
    level("Lava fields", 5, 7.0, 9.0, 0.95, &[(0.0, 0.0), (0.0, 13.0), (8.0, 15.0), (10.0, 24.0), (19.0, 27.0), (26.0, 20.0), (20.0, 12.0), (25.0, 4.0), (21.0, -6.0), (12.0, -2.0), (6.0, -9.0)]),
    level("Hairpin hill", 0, 7.0, 12.0, 1.0, &[(0.0, 0.0), (0.0, 16.0), (5.0, 22.0), (10.0, 16.0), (10.0, 5.0), (15.0, -1.0), (20.0, 5.0), (20.0, 16.0), (25.0, 22.0), (30.0, 16.0), (30.0, -2.0), (24.0, -11.0), (10.0, -11.0), (2.0, -8.0)]),
    level("Canyon", 2, 6.5, 14.0, 0.95, &[(0.0, 0.0), (0.0, 12.0), (-8.0, 16.0), (-10.0, 25.0), (-2.0, 30.0), (8.0, 27.0), (12.0, 19.0), (21.0, 22.0), (29.0, 17.0), (26.0, 8.0), (16.0, 7.0), (14.0, -2.0), (21.0, -9.0), (14.0, -16.0), (4.0, -11.0)]),
    level("Snow pass", 3, 7.0, 15.0, 0.68, &[(0.0, 0.0), (0.0, 15.0), (7.0, 21.0), (5.0, 31.0), (14.0, 35.0), (21.0, 28.0), (16.0, 19.0), (24.0, 13.0), (33.0, 17.0), (38.0, 8.0), (30.0, 1.0), (20.0, 3.0), (13.0, -4.0), (6.0, -10.0)]),
    level("Grand tour", 1, 7.0, 12.0, 1.0, &[(0.0, 0.0), (0.0, 18.0), (-8.0, 24.0), (-6.0, 34.0), (5.0, 36.0), (10.0, 28.0), (19.0, 29.0), (24.0, 37.0), (34.0, 35.0), (35.0, 25.0), (26.0, 19.0), (30.0, 10.0), (40.0, 7.0), (40.0, -4.0), (30.0, -9.0), (20.0, -4.0), (12.0, -12.0), (3.0, -11.0)]),
    level("Cherry lane", 6, 7.0, 8.0, 1.0, &[(0.0, 0.0), (0.0, 13.0), (6.0, 20.0), (15.0, 18.0), (17.0, 9.0), (25.0, 5.0), (25.0, -5.0), (14.0, -8.0), (4.0, -8.0)]),
    level("Savanna sprint", 7, 8.5, 6.0, 0.95, &[(0.0, 0.0), (0.0, 20.0), (6.0, 30.0), (17.0, 31.0), (24.0, 24.0), (22.0, 14.0), (28.0, 5.0), (26.0, -7.0), (14.0, -11.0), (3.0, -9.0)]),
    level("Moonlight", 8, 7.5, 7.0, 1.0, &[(0.0, 0.0), (0.0, 12.0), (-7.0, 17.0), (-7.0, 26.0), (2.0, 30.0), (10.0, 25.0), (12.0, 15.0), (21.0, 13.0), (25.0, 4.0), (19.0, -5.0), (9.0, -6.0), (2.0, -7.0)]),
    level("Red planet", 9, 8.0, 15.0, 0.82, &[(0.0, 0.0), (0.0, 15.0), (8.0, 21.0), (6.0, 31.0), (16.0, 36.0), (26.0, 31.0), (24.0, 20.0), (33.0, 14.0), (32.0, 2.0), (21.0, -3.0), (14.0, -11.0), (3.0, -9.0)]),
    level("Misty swamp", 10, 7.0, 4.0, 0.85, &[(0.0, 0.0), (0.0, 10.0), (7.0, 15.0), (15.0, 11.0), (22.0, 16.0), (30.0, 12.0), (29.0, 2.0), (21.0, -2.0), (22.0, -11.0), (12.0, -14.0), (3.0, -9.0)]),
    level("Sunset beach", 11, 8.0, 5.0, 0.92, &[(0.0, 0.0), (0.0, 22.0), (5.0, 30.0), (13.0, 27.0), (13.0, 15.0), (20.0, 9.0), (28.0, 13.0), (35.0, 7.0), (33.0, -5.0), (22.0, -9.0), (10.0, -8.0), (3.0, -7.0)]),
    level("Great meadow", 0, 8.5, 8.0, 1.0, &[(26.2, 27.0), (9.7, 27.1), (-2.2, 27.6), (-16.1, 27.0), (-27.7, 24.8), (-39.7, 24.2), (-40.0, 15.4), (-26.3, 12.0), (-14.5, 11.2), (-2.0, 12.0), (11.8, 11.2), (13.2, -2.4), (-2.0, 0.3), (-12.8, 1.5), (-12.8, -12.3), (-13.0, -27.6), (-2.5, -26.7), (-2.6, -11.4), (11.0, -14.5), (23.7, -13.8), (38.0, -12.8), (40.0, -0.6), (23.9, -0.2), (27.0, 15.0), (39.0, 12.4), (38.1, 23.6)]),
    level("Endless dunes", 2, 9.0, 12.0, 0.92, &[(26.0, 37.5), (14.1, 34.5), (-3.5, 35.2), (-18.4, 37.0), (-32.0, 34.5), (-44.8, 35.7), (-44.1, 21.2), (-30.6, 20.5), (-17.2, 24.0), (-4.1, 21.0), (-0.1, 3.7), (-1.1, -10.4), (-2.2, -26.0), (1.2, -38.8), (15.4, -36.9), (28.8, -37.7), (26.7, -21.7), (14.4, -26.8), (12.1, -8.6), (27.3, -9.4), (43.5, -11.5), (42.7, 6.7), (26.2, 5.2), (11.6, 4.3), (15.3, 22.4), (31.1, 24.1), (43.3, 21.3), (44.8, 38.8)]),
    level("Jungle river", 4, 7.5, 9.0, 1.0, &[(28.2, -25.3), (28.3, -13.6), (28.4, -0.2), (32.2, 11.3), (27.9, 22.8), (29.5, 34.1), (16.9, 37.7), (18.5, 24.9), (15.9, 13.5), (7.3, 11.6), (4.4, 22.5), (7.6, 35.3), (-6.2, 35.0), (-7.3, 23.5), (-5.0, 10.4), (-16.8, 10.8), (-29.3, 11.0), (-27.9, -1.3), (-32.2, -13.6), (-17.2, -14.0), (-16.5, 0.3), (-4.4, -2.1), (4.6, 0.8), (16.6, 1.7), (15.6, -13.3), (7.1, -12.6), (-7.2, -10.5), (-6.6, -24.7), (4.1, -24.5), (20.2, -24.9), (18.1, -37.7), (31.7, -35.0)]),
    level("Ice road", 3, 9.0, 9.0, 0.66, &[(46.5, -30.9), (43.6, -17.3), (46.3, -2.0), (43.9, 17.6), (45.7, 31.1), (43.1, 43.9), (31.5, 45.8), (29.8, 32.3), (31.8, 15.2), (14.5, 17.4), (14.4, 29.9), (15.9, 47.3), (-3.5, 43.0), (-2.6, 31.7), (0.9, 14.6), (-14.7, 13.4), (-33.1, 16.5), (-47.1, 13.4), (-44.9, -1.6), (-31.5, -1.7), (-13.8, 2.4), (-3.2, 3.3), (-1.7, -13.0), (12.4, -13.2), (16.8, -2.1), (31.3, -1.3), (27.4, -14.5), (27.9, -27.6), (31.1, -44.0), (47.1, -47.3)]),
    level("Volcano rim", 5, 8.0, 14.0, 0.95, &[(39.3, -24.7), (35.6, -11.5), (36.1, -2.1), (36.5, 14.1), (40.1, 25.8), (38.8, 40.9), (22.6, 36.4), (22.4, 26.0), (23.4, 10.5), (10.7, 14.9), (9.6, 24.3), (-1.7, 26.7), (1.0, 12.0), (-14.5, 13.9), (-15.2, 28.0), (-29.3, 24.8), (-29.4, 10.8), (-40.1, 12.6), (-39.0, -0.2), (-39.0, -14.6), (-27.6, -13.5), (-28.0, -0.1), (-15.7, 0.3), (-3.5, -2.5), (-3.5, -13.1), (-12.2, -10.9), (-14.7, -25.6), (-1.3, -27.2), (12.1, -25.3), (9.5, -12.6), (12.6, 2.2), (23.3, -1.7), (23.3, -15.5), (26.7, -23.8), (22.7, -40.9), (35.5, -39.4)]),
    level("Night highway", 8, 9.0, 7.0, 1.0, &[(42.3, -34.6), (41.7, -16.2), (39.9, 2.2), (41.3, 16.0), (40.4, 32.9), (39.9, 47.9), (22.8, 49.3), (23.5, 33.1), (23.7, 13.0), (5.4, 18.6), (6.9, 34.6), (10.0, 44.5), (-10.3, 50.8), (-10.8, 31.7), (-24.6, 32.1), (-22.5, 13.1), (-6.5, 16.1), (-5.5, -0.6), (-8.1, -14.2), (-24.0, -13.3), (-40.7, -19.2), (-42.3, -34.5), (-22.9, -33.7), (-9.9, -32.8), (9.4, -33.9), (10.0, -16.3), (7.7, -3.0), (25.9, 1.7), (26.7, -15.9), (26.4, -30.1), (24.3, -50.8), (39.7, -47.2)]),
    level("Mars express", 9, 9.0, 15.0, 0.82, &[(49.2, -31.6), (44.6, -19.0), (44.4, 1.4), (43.9, 16.3), (48.2, 30.9), (46.2, 47.0), (29.5, 47.3), (32.5, 33.9), (14.9, 30.0), (-0.8, 32.2), (-3.8, 17.4), (-0.4, 1.3), (-19.1, 1.0), (-16.3, 13.9), (-15.4, 33.1), (-18.1, 45.7), (-30.7, 49.6), (-31.6, 30.9), (-33.5, 12.7), (-48.1, 16.6), (-49.2, -2.7), (-36.4, -0.7), (-34.8, -19.8), (-20.0, -16.8), (-19.9, -35.0), (-4.2, -35.9), (-1.2, -17.4), (15.7, -19.8), (17.6, -1.3), (17.6, 16.9), (33.1, 16.7), (32.1, -2.9), (27.8, -18.7), (29.3, -34.5), (29.3, -47.4), (44.5, -49.6)]),
    level("World tour", 7, 8.5, 12.0, 0.95, &[(-35.2, -51.7), (-19.1, -50.0), (-6.4, -47.6), (8.2, -51.6), (22.1, -48.0), (36.1, -48.6), (46.7, -49.3), (51.1, -33.6), (49.3, -20.6), (36.9, -23.5), (37.1, -34.2), (18.5, -34.6), (8.0, -37.8), (6.5, -21.5), (5.6, -7.5), (5.5, 6.9), (20.9, 6.2), (35.6, 6.2), (32.7, 20.2), (21.9, 21.7), (18.8, 36.7), (36.3, 36.8), (32.6, 47.6), (21.1, 50.0), (9.6, 51.7), (8.2, 33.5), (8.9, 23.0), (-5.3, 23.6), (-8.4, 7.8), (-21.0, 7.0), (-23.3, 23.8), (-20.2, 35.9), (-23.1, 48.0), (-36.2, 49.2), (-33.3, 33.8), (-37.9, 19.9), (-32.7, 4.6), (-51.1, 6.1), (-49.8, -5.4), (-36.3, -5.2), (-23.0, -5.2), (-6.8, -9.5), (-7.8, -20.9), (-9.4, -35.8), (-20.0, -33.8), (-18.6, -22.5), (-34.7, -20.0), (-37.5, -32.7), (-49.7, -35.7), (-46.7, -46.4)]),
];

/// How well the tyres hold in each of them.
const GRIP: [f32; 12] = [1.0, 1.0, 0.92, 0.66, 1.0, 0.95, 1.0, 0.95, 1.0, 0.82, 0.85, 0.92];
/// A track that the player has made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnMap {
    /// No other map has this number.
    pub id: u32,
    pub name: String,
    pub biome: usize,
    pub half: f32,
    pub hills: f32,
    /// So far from the middle a point can be, in tens of metres.
    pub size: f32,
    pub way: Vec<(f32, f32)>,
    /// How high each point is. Those that are missing are at 0.
    pub ups: Vec<f32>,
    pub ramps: Vec<Put>,
    pub boosts: Vec<Put>,
}
impl Default for OwnMap {
    fn default() -> OwnMap {
        let way = vec![(-10.0, -6.0), (-10.0, 6.0), (-3.0, 13.0), (7.0, 11.0), (11.0, 1.0), (5.0, -10.0), (-5.0, -13.0)];
        OwnMap { id: 0, name: "My track".into(), biome: 0, half: 7.0, hills: 6.0, size: EDGE, way, ups: vec![], ramps: vec![], boosts: vec![] }
    }
}
/// The size of a map at first, and all that there are.
pub const EDGE: f32 = 28.0;
pub const SIZES: [(&str, f32); 5] = [("Small", 16.0), ("Normal", EDGE), ("Large", 50.0), ("Huge", 80.0), ("Giant", 120.0)];
pub const POINTS: std::ops::RangeInclusive<usize> = 4..=80;
/// So high and so low the road can go, in metres.
pub const HIGH: f32 = 40.0;
/// The steepest that a road can be.
const STEEP: f32 = 0.6;
/// Nobody sets that many by hand. It keeps nonsense from files out.
pub const MANY: usize = 1000;
impl OwnMap {
    /// Whether all in it makes sense, for maps from a file.
    pub fn whole(&self) -> bool {
        POINTS.contains(&self.way.len())
            && self.way.iter().all(|(x, z)| x.abs() <= self.size + 0.01 && z.abs() <= self.size + 0.01)
            && (SIZES[0].1..=SIZES[SIZES.len() - 1].1).contains(&self.size)
            && self.biome < BIOMES.len()
            && (5.0..=10.0).contains(&self.half)
            && (0.0..=16.0).contains(&self.hills)
            && [&self.ramps, &self.boosts].iter().all(|v| v.len() <= MANY && v.iter().all(|r| (0.0..1.0).contains(&r.at) && r.size < 5 && (r.kind as usize) < BOOSTERS.len()))
            && self.ups.len() <= self.way.len()
            && self.ups.iter().all(|u| u.abs() <= HIGH)
            && self.name.chars().count() <= 40
    }
    /// How high a point is.
    pub fn up(&self, i: usize) -> f32 {
        self.ups.get(i).copied().unwrap_or(0.0)
    }
    pub fn set_up(&mut self, i: usize, up: f32) {
        self.ups.resize(self.way.len(), 0.0);
        self.ups[i] = up.clamp(-HIGH, HIGH);
    }
    /// A new point of the road, before the one that is there now.
    pub fn insert(&mut self, i: usize, at: (f32, f32), up: f32) {
        self.ups.resize(self.way.len(), 0.0);
        self.ups.insert(i, up.round().clamp(-HIGH, HIGH));
        self.way.insert(i, at);
    }
    pub fn remove(&mut self, i: usize) {
        self.ups.resize(self.way.len(), 0.0);
        self.ups.remove(i);
        self.way.remove(i);
    }
    /// Sets a ramp or a booster, makes the one that is there like the new one, or takes it away when it is so already.
    /// `close` is a part of the whole way.
    pub fn put(list: &mut Vec<Put>, new: Put, close: f32) {
        let far = |p: &Put| {
            let d = (p.at - new.at).abs();
            d.min(1.0 - d)
        };
        match (0..list.len()).min_by(|a, b| far(&list[*a]).total_cmp(&far(&list[*b]))).filter(|i| far(&list[*i]) < close) {
            Some(i) if (list[i].size, list[i].kind) == (new.size, new.kind) => drop(list.remove(i)),
            Some(i) => list[i] = Put { at: list[i].at, ..new },
            None if list.len() < MANY => {
                list.push(new);
                list.sort_by(|a, b| a.at.total_cmp(&b.at));
            }
            None => {}
        }
    }
    /// The whole road becomes as much longer or shorter as the map.
    pub fn resize(&mut self, size: f32) {
        let k = size / self.size;
        self.way.iter_mut().for_each(|w| *w = (w.0 * k, w.1 * k));
        self.size = size;
    }
    pub fn level(&self) -> Level {
        Level { name: self.name.clone().into(), biome: self.biome, half: self.half, hills: self.hills, grip: GRIP[self.biome], way: self.way.clone().into(), ramps: Some(self.ramps.clone()), pads: Some(self.boosts.clone()), ups: self.ups.clone(), lift: None }
    }
    /// The points of the road that are too sharp or too close to another part, and what is wrong in words.
    pub fn trouble(&self, t: &Track) -> (Vec<usize>, Option<&'static str>) {
        let n = t.at.len();
        let sharp: Vec<usize> = (0..n).filter(|i| t.bend[*i].abs() * (self.half + ROOM - 0.5) > 1.0).collect();
        let room = ((self.half + ROOM) * 2.0 + 1.0).powi(2);
        let apart = (room.sqrt() * 1.7 / t.gap) as usize;
        // On a long road, not every metre is compared with every other one.
        let jump = (n / 700).max(1);
        let close: Vec<usize> = (0..n)
            .step_by(jump)
            .filter(|i| {
                (apart..n.saturating_sub(apart)).step_by(2.max(jump)).any(|k| {
                    let (a, b) = (t.at[*i], t.at[(i + k) % n]);
                    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) < room
                })
            })
            .collect();
        let steep: Vec<usize> = (0..n).filter(|i| t.slope(*i).abs() > STEEP).collect();
        let said = if !close.is_empty() {
            Some("The road comes too close to itself. Move the red parts away from each other.")
        } else if !sharp.is_empty() {
            Some("A curve is too sharp. Make the red part wider.")
        } else if !steep.is_empty() {
            Some("The road is too steep. Move the red points apart, or change how high they are.")
        // Not "shorter than": without any length it is no number at all.
        } else if !(t.long() >= 300.0) {
            Some("The track is too short. Move the points apart.")
        } else {
            None
        };
        ([close, sharp, steep].concat(), said)
    }
}

/// An own map as the leader sends it: whole numbers, so that it is short, and the same for everybody to the last digit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub n: String,
    pub b: usize,
    /// Half of the width, the hills and the size, in hundredths.
    pub h: [i32; 3],
    pub w: Vec<i32>,
    pub r: Vec<i32>,
    pub o: Vec<i32>,
    /// How high the points are, in tenths of a metre.
    #[serde(default)]
    pub u: Vec<i32>,
}
impl Pack {
    pub fn of(m: &OwnMap) -> Pack {
        let whole = |v: f32| (v * 100.0).round() as i32;
        // One number for the place, the kind and the size.
        let part = |v: &[Put]| v.iter().map(|r| ((r.at * 10_000.0).round() as i32).clamp(0, 9999) * 100 + r.kind as i32 * 10 + r.size as i32).collect();
        let u = if m.ups.iter().all(|u| *u == 0.0) { vec![] } else { m.ups.iter().map(|u| (u * 10.0).round() as i32).collect() };
        Pack { n: m.name.chars().take(16).collect(), b: m.biome, h: [m.half, m.hills, m.size].map(whole), w: m.way.iter().flat_map(|w| [whole(w.0), whole(w.1)]).collect(), r: part(&m.ramps), o: part(&m.boosts), u }
    }
    pub fn map(&self, id: u32) -> OwnMap {
        let v = |x: i32| x as f32 / 100.0;
        let part = |p: &[i32]| p.iter().map(|r| Put { at: r.div_euclid(100) as f32 / 10_000.0, size: (r.rem_euclid(100) % 10) as u8, kind: (r.rem_euclid(100) / 10) as u8 }).collect();
        OwnMap { id, name: self.n.clone(), biome: self.b, half: v(self.h[0]), hills: v(self.h[1]), size: v(self.h[2]), way: self.w.chunks_exact(2).map(|w| (v(w[0]), v(w[1]))).collect(), ups: self.u.iter().map(|u| *u as f32 / 10.0).collect(), ramps: part(&self.r), boosts: part(&self.o) }
    }
    /// The track, if one can drive on it. Others may send anything.
    pub fn level(&self) -> Option<Level> {
        let m = self.map(0);
        (m.whole() && m.trouble(&Track::new(&m.level())).1.is_none()).then(|| m.level())
    }
}
