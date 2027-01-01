//! Making an own track for the race: points that are dragged, a biome, hills, and ramps. With a remote control, a cross
//! takes the place of the finger.

use super::{color_of, length, tracks::{BIOMES, BOOSTERS, HIGH, OwnMap, POINTS, Pack, Put, SIZES}};
use super::rules::{Ramp, Track};
use crate::theme;
use eframe::egui::{self, Align2, Button, Color32, EventFilter, FontId, Key, Modifiers, Pos2, Rect, Response, RichText, Role, Sense, Shape, Slider, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use hexa_ui::{PLAY, Palette};

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Road,
    Ramps,
    Boosts,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Stay,
    /// Back to the tracks. The map is kept.
    Leave,
    Drive,
    /// Letters are needed for the name.
    Name,
}
pub struct Maker {
    /// The number of the map.
    pub id: u32,
    tool: Tool,
    picked: Option<usize>,
    dragging: bool,
    /// Where the cross of the remote control is, and whether it carries a point.
    cross: (f32, f32),
    carry: bool,
    /// What the next ramp or booster is like.
    size: u8,
    speed: u8,
    kind: u8,
    undo: Vec<OwnMap>,
    /// This press of the mouse is in there already.
    kept: bool,
    /// Deleting asks once more.
    sure: bool,
    /// Escape, or the back button of a remote control.
    pub esc: bool,
    /// The arrows belong to the cross now.
    pub holds: bool,
    /// The road as it is now, and what is wrong with it.
    road: Option<(OwnMap, Track, Vec<usize>, Option<&'static str>)>,
}

/// Where a place of the map is on the screen.
pub fn spot(r: Rect, size: f32, p: (f32, f32)) -> Pos2 {
    r.center() + vec2(p.0, -p.1) * scale(r, size)
}
/// So long ten metres are on the screen.
fn scale(r: Rect, size: f32) -> f32 {
    r.width() / 2.0 / (size * 1.054)
}
fn back(r: Rect, size: f32, p: Pos2) -> (f32, f32) {
    let d = (p - r.center()) / scale(r, size);
    (d.x.clamp(-size, size), (-d.y).clamp(-size, size))
}

impl Maker {
    pub fn new(id: u32) -> Maker {
        Maker { id, tool: Tool::Road, picked: None, dragging: false, cross: (0.0, 0.0), carry: false, size: 1, speed: 1, kind: 0, undo: vec![], kept: false, sure: false, esc: false, holds: false, road: None }
    }
    /// What is wrong with the road, if anything.
    fn look(&mut self, m: &OwnMap) -> Option<&'static str> {
        if self.road.as_ref().is_none_or(|r| r.0 != *m) {
            let t = Track::new(&m.level());
            let (bad, said) = m.trouble(&t);
            self.road = Some((m.clone(), t, bad, said));
        }
        self.road.as_ref().and_then(|r| r.3)
    }
    fn keep(&mut self, m: &OwnMap) {
        if self.undo.last() != Some(m) {
            self.undo.push(m.clone());
            if self.undo.len() > 60 {
                self.undo.remove(0);
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, p: &Palette, maps: &mut Vec<OwnMap>, tv: bool, first: &dyn Fn(&Response)) -> Out {
        let Some(at) = maps.iter().position(|m| m.id == self.id) else { return Out::Leave };
        let mut m = maps[at].clone();
        let was = m.clone();
        let all = ui.available_rect_before_wrap();
        // Beside the map where there is room, or above it.
        let wide = all.width() > all.height() * 1.15;
        let left = if wide { Rect::from_min_size(all.min, vec2(310.0, all.height())) } else { all };
        let mut out = Out::Stay;
        let used = ui.scope_builder(UiBuilder::new().max_rect(left), |ui| out = self.tools(ui, p, maps, at, &mut m, (wide, tv), first)).response.rect;
        if maps.get(at).is_none_or(|m| m.id != self.id) {
            return Out::Leave;
        }
        let area = Rect::from_min_max(if wide { pos2(left.right() + 14.0, all.top()) } else { pos2(all.left(), used.bottom() + 8.0) }, all.max);
        self.map(ui, p, area, &mut m, tv);
        ui.advance_cursor_after_rect(all);

        // Everybody gets the numbers of `Pack`, so nothing finer is kept.
        m = Pack::of(&m).map(m.id);
        let down = self.carry || ui.input(|i| i.pointer.any_down());
        if !down && !ui.input(|i| i.pointer.any_released()) {
            self.kept = false;
        }
        if m != was {
            self.sure = false;
            // One step back for each press, however long a slider or a point is dragged.
            if maps[at] == was && !(down && self.kept) {
                self.keep(&was);
                self.kept = down;
            }
            maps[at] = m;
        }
        out
    }

    fn tools(&mut self, ui: &mut Ui, p: &Palette, maps: &mut Vec<OwnMap>, at: usize, m: &mut OwnMap, (wide, tv): (bool, bool), first: &dyn Fn(&Response)) -> Out {
        let mut out = Out::Stay;
        let fine = self.look(m).is_none();
        let w = ui.available_width().min(520.0);
        let gap = 6.0;
        ui.spacing_mut().item_spacing = vec2(gap, if wide { 8.0 } else { 6.0 });
        let high = if tv { 38.0 } else { 34.0 };
        let part = |n: f32| vec2((w - gap * (n - 1.0)) / n, high);
        if wide {
            ui.label(RichText::new("Map builder").font(crate::games::bold(20.0)));
        }
        ui.horizontal(|ui| {
            let b = ui.add_enabled_ui(fine, |ui| hexa_ui::primary_sized(ui, &PLAY, "Drive", part(3.0))).inner;
            if b.clicked() && fine {
                out = Out::Drive;
            }
            let t = ui.add_sized(part(3.0), Button::new("Tracks")).on_hover_text("The map is kept");
            first(if fine { &b } else { &t });
            if t.clicked() {
                out = Out::Leave;
            }
            if ui.add_sized(part(3.0), Button::new(if self.sure { "Really delete?" } else { "Delete" })).clicked() {
                if self.sure {
                    maps.retain(|m| m.id != self.id);
                }
                self.sure = true;
            }
        });
        if maps.get(at).is_none_or(|m| m.id != self.id) {
            return Out::Leave;
        }
        let name = |ui: &mut Ui, m: &mut OwnMap, size: Vec2| {
            if tv {
                return ui.add_sized(size, Button::new(format!("Name: {}", m.name))).clicked();
            }
            ui.add_sized(size, TextEdit::singleline(&mut m.name).char_limit(16).hint_text("Name").align(Align2::LEFT_CENTER).background_color(p.raised));
            false
        };
        let biome = |ui: &mut Ui, m: &mut OwnMap, size: Vec2| {
            if ui.add_sized(size, Button::new(BIOMES[m.biome])).on_hover_text("What the land looks like").clicked() {
                m.biome = (m.biome + 1) % BIOMES.len();
            }
        };
        let large = |ui: &mut Ui, m: &mut OwnMap, size: Vec2| {
            let now = (0..SIZES.len()).min_by(|a, b| (SIZES[*a].1 - m.size).abs().total_cmp(&(SIZES[*b].1 - m.size).abs())).unwrap_or(1);
            if ui.add_sized(size, Button::new(format!("Size: {}", SIZES[now].0))).on_hover_text("How big the map is. The road grows with it").clicked() {
                m.resize(SIZES[(now + 1) % SIZES.len()].1);
            }
        };
        if wide {
            if name(ui, m, part(1.0)) {
                out = Out::Name;
            }
            ui.horizontal(|ui| {
                biome(ui, m, part(2.0));
                large(ui, m, part(2.0));
            });
        } else {
            ui.horizontal(|ui| {
                if name(ui, m, part(3.0)) {
                    out = Out::Name;
                }
                biome(ui, m, part(3.0));
                large(ui, m, part(3.0));
            });
        }
        // Sliders and the arrows of a remote control do not get along.
        if tv {
            ui.horizontal(|ui| {
                for (v, what, all) in [(&mut m.hills, "Hills", [("none", 0.0), ("low", 4.0), ("middle", 8.0), ("high", 14.0)]), (&mut m.half, "Width", [("narrow", 5.5), ("normal", 7.0), ("wide", 8.0), ("huge", 9.0)])] {
                    let now = (0..4).min_by(|a, b| (all[*a].1 - *v).abs().total_cmp(&(all[*b].1 - *v).abs())).unwrap_or(0);
                    if ui.add_sized(part(2.0), Button::new(format!("{what}: {}", all[now].0))).clicked() {
                        *v = all[(now + 1) % 4].1;
                    }
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = part(2.0).x - 58.0;
                ui.add(Slider::new(&mut m.hills, 0.0..=15.0).show_value(false).text("Hills"));
                ui.add(Slider::new(&mut m.half, 5.0..=9.0).show_value(false).text("Width"));
            });
        }
        ui.horizontal(|ui| {
            for (t, n) in [(Tool::Road, "Road"), (Tool::Ramps, "Ramps"), (Tool::Boosts, "Boosts")] {
                if ui.add_sized(part(3.0), Button::selectable(self.tool == t, n).frame_when_inactive(true)).clicked() {
                    (self.tool, self.carry) = (t, false);
                }
            }
        });
        ui.horizontal(|ui| {
            let can = self.picked.is_some() && m.way.len() > *POINTS.start();
            let typing = ui.ctx().text_edit_focused();
            let key = |ui: &Ui, mods: Modifiers, k: Key| !typing && ui.input_mut(|i| i.consume_key(mods, k));
            if (ui.add_enabled_ui(can, |ui| ui.add_sized(part(2.0), Button::new("Remove point"))).inner.clicked() || key(ui, Modifiers::NONE, Key::Delete)) && can
                && let Some(i) = self.picked.take()
            {
                self.carry = false;
                m.remove(i);
            }
            if (ui.add_enabled_ui(!self.undo.is_empty(), |ui| ui.add_sized(part(2.0), Button::new("Undo"))).inner.clicked() || key(ui, Modifiers::COMMAND, Key::Z))
                && let Some(old) = self.undo.pop()
            {
                (*m, self.picked, self.carry) = (old.clone(), None, false);
                maps[at] = old;
            }
        });
        ui.horizontal(|ui| match self.tool {
            Tool::Road => {
                let i = self.picked.filter(|i| *i < m.way.len());
                let mut up = i.map_or(0.0, |i| m.up(i));
                let old = up;
                if tv {
                    if ui.add_enabled_ui(i.is_some(), |ui| ui.add_sized(part(3.0), Button::new("Lower"))).inner.clicked() {
                        up -= 5.0;
                    }
                    ui.add_sized(part(3.0), egui::Label::new(format!("Height: {up:.0} m")));
                    if ui.add_enabled_ui(i.is_some(), |ui| ui.add_sized(part(3.0), Button::new("Higher"))).inner.clicked() {
                        up += 5.0;
                    }
                } else {
                    ui.spacing_mut().slider_width = (w - 130.0).max(80.0);
                    ui.add_enabled(i.is_some(), Slider::new(&mut up, -HIGH..=HIGH).step_by(1.0).suffix(" m").text("Height"));
                }
                if let Some(i) = i.filter(|_| up != old) {
                    m.set_up(i, up);
                }
            }
            _ => {
                let size = if self.tool == Tool::Ramps {
                    ui.add_sized(part(4.0), egui::Label::new("Size"));
                    &mut self.size
                } else {
                    if ui.add_sized(part(4.0), Button::new(BOOSTERS[self.kind as usize])).on_hover_text("What kind it is").clicked() {
                        self.kind = (self.kind + 1) % BOOSTERS.len() as u8;
                    }
                    &mut self.speed
                };
                let each = vec2((ui.available_width().min(w - part(4.0).x - gap) - gap * 4.0) / 5.0, high);
                for n in 0..5 {
                    if ui.add_sized(each, Button::selectable(*size == n, format!("{}", n + 1)).frame_when_inactive(true)).clicked() {
                        *size = n;
                    }
                }
            }
        });
        let trouble = self.look(m);
        let hint = match self.tool {
            _ if trouble.is_some() => trouble.unwrap_or_default(),
            Tool::Road if tv => "Press right to get to the map. There, the arrows move a cross, OK takes a point or sets it down, and the back button leaves the map. Lower and Higher change the last point.",
            Tool::Road => "Drag the points. Tap the road to add one. Choose a point to make it higher or lower.",
            Tool::Boosts => ["A strip on the road. Tap the road to set one, and again to take it away.", "A gate over the whole road, also for who flies. Tap the road to set one, and again to take it away.", "It throws cars up. Tap the road to set one, and again to take it away."][self.kind as usize],
            Tool::Ramps => "Tap the road to set a ramp, tap it again to take it away.",
        };
        ui.add(egui::Label::new(RichText::new(hint).size(14.0).color(if trouble.is_some() { p.error } else { p.dim })).wrap());
        out
    }

    fn map(&mut self, ui: &mut Ui, p: &Palette, area: Rect, m: &mut OwnMap, tv: bool) {
        let r = Rect::from_center_size(area.center(), Vec2::splat(area.width().min(area.height()).max(40.0)));
        let resp = ui.interact(r, ui.scope_id().with("map"), Sense::click_and_drag());
        resp.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Map"));
        let paint = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        paint.rect(r, 10.0, p.panel, Stroke::new(1.0, p.line), StrokeKind::Inside);
        // A line for every hundred metres.
        let (size, far) = (m.size, m.size * 1.5);
        let lines = (size / 10.0) as i32;
        for i in -lines..=lines {
            let a = i as f32 * 10.0;
            paint.line_segment([spot(r, size, (a, -far)), spot(r, size, (a, far))], Stroke::new(1.0, p.line.gamma_multiply(0.5)));
            paint.line_segment([spot(r, size, (-far, a)), spot(r, size, (far, a))], Stroke::new(1.0, p.line.gamma_multiply(0.5)));
        }

        // The cross, as long as the map is chosen with the keys.
        let mut pressed = false;
        let esc = std::mem::take(&mut self.esc);
        let keys = resp.has_focus() && !ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
        self.holds = keys;
        if keys {
            ui.memory_mut(|a| a.set_focus_lock_filter(resp.id, EventFilter { horizontal_arrows: true, vertical_arrows: true, escape: true, ..EventFilter::default() }));
            // The press that came here does nothing yet.
            let new = resp.gained_focus();
            let step = ui.input(|i| {
                let way = |k: Key| if i.key_pressed(k) && !new { 0.02 } else if i.key_down(k) && !new { i.stable_dt.min(0.1) * 0.45 } else { 0.0 };
                pressed = !new && (i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
                vec2(way(Key::ArrowRight) - way(Key::ArrowLeft), way(Key::ArrowUp) - way(Key::ArrowDown)) * size
            });
            self.cross = ((self.cross.0 + step.x).clamp(-size, size), (self.cross.1 + step.y).clamp(-size, size));
            if step != Vec2::ZERO {
                ui.ctx().request_repaint();
            }
            if esc {
                if !std::mem::take(&mut self.carry) {
                    resp.surrender_focus();
                }
            }
        } else {
            self.carry = false;
        }

        let reach = if tv || ui.input(|i| i.any_touches()) { 26.0 } else { 16.0 };
        let handle = |m: &OwnMap, at: Pos2| {
            let far = |i: &usize| (spot(r, size, m.way[*i]) - at).length();
            (0..m.way.len()).min_by(|a, b| far(a).total_cmp(&far(b))).filter(|i| far(i) < reach)
        };
        if self.tool == Tool::Road && resp.drag_started() {
            let from = ui.input(|i| i.pointer.press_origin()).unwrap_or_default();
            if let Some(i) = handle(m, from) {
                (self.picked, self.dragging) = (Some(i), true);
            }
        }
        if self.dragging {
            if let (Some(i), Some(at)) = (self.picked, resp.interact_pointer_pos())
                && i < m.way.len()
            {
                m.way[i] = back(r, size, at);
            }
            if !resp.dragged() {
                self.dragging = false;
            }
        }
        if self.carry {
            match self.picked.filter(|i| *i < m.way.len()) {
                Some(i) => m.way[i] = self.cross,
                None => self.carry = false,
            }
        }
        let tap = if keys { pressed.then(|| spot(r, size, self.cross)) } else { resp.interact_pointer_pos().filter(|_| resp.clicked()) };
        if pressed && self.carry {
            self.carry = false;
        } else if let (Some(at), Some((_, t, ..))) = (tap, &self.road) {
            let far = |i: &usize| (spot(r, size, (t.at[*i][0] / 10.0, t.at[*i][1] / 10.0)) - at).length();
            let near = (0..t.at.len()).min_by(|a, b| far(a).total_cmp(&far(b))).filter(|i| far(i) < reach);
            match (self.tool, handle(m, at), near) {
                (Tool::Road, Some(i), _) => {
                    (self.picked, self.carry) = (Some(i), keys);
                    if keys {
                        self.cross = m.way[i];
                    }
                }
                (Tool::Road, None, Some(i)) if m.way.len() < *POINTS.end() => {
                    // Between the two points that it lies between on the road.
                    let n = t.at.len();
                    let along: Vec<usize> = m.way.iter().map(|w| (0..n).min_by(|a, b| {
                        let far = |i: &usize| (t.at[*i][0] - w.0 * 10.0).hypot(t.at[*i][1] - w.1 * 10.0);
                        far(a).total_cmp(&far(b))
                    }).unwrap_or(0)).collect();
                    let first = along[0];
                    let way = |k: usize| (k + n - first) % n;
                    let after = (1..along.len()).filter(|k| way(along[*k]) <= way(i)).max().unwrap_or(0);
                    m.insert(after + 1, back(r, size, at), t.up[i]);
                    (self.picked, self.carry) = (Some(after + 1), keys);
                }
                (Tool::Ramps | Tool::Boosts, _, Some(i)) => {
                    let list = if self.tool == Tool::Ramps { &mut m.ramps } else { &mut m.boosts };
                    let (size_of, kind) = if self.tool == Tool::Ramps { (self.size, 0) } else { (self.speed, self.kind) };
                    // On a large map, a finger covers more of the road.
                    let close = (9.0 / scale(r, size) * 10.0).max(8.0);
                    OwnMap::put(list, Put { at: i as f32 / t.at.len() as f32, size: size_of, kind }, close / t.long());
                }
                _ => self.picked = None,
            }
        }

        self.look(m);
        if let Some((_, t, bad, _)) = &self.road {
            let k = scale(r, size) / 10.0;
            let line: Vec<Pos2> = t.at.iter().map(|q| spot(r, size, (q[0] / 10.0, q[1] / 10.0))).collect();
            paint.add(Shape::closed_line(line.clone(), Stroke::new((m.half + 7.0) * 2.0 * k, color_of(m.biome).gamma_multiply(0.45))));
            paint.add(Shape::closed_line(line.clone(), Stroke::new((m.half * 2.0 * k).max(2.0), p.dim)));
            // Where it is high it is light, where it is low it is blue.
            if t.up.iter().any(|u| *u != 0.0) {
                let step = (line.len() / 500).max(1);
                for i in (0..line.len()).step_by(step) {
                    let u = t.up[i] / HIGH;
                    let c = if u > 0.0 { p.dim.lerp_to_gamma(Color32::WHITE, u) } else { p.dim.lerp_to_gamma(theme::RACE_LOW, -u) };
                    paint.line_segment([line[i], line[(i + step) % line.len()]], Stroke::new((m.half * 2.0 * k).max(3.0), c));
                }
            }
            for i in bad {
                paint.circle_filled(line[*i], (m.half * k).max(2.0), p.error);
            }
            // The start, and which way it goes.
            let (a, d) = (line[0], vec2(t.dir[0][0], -t.dir[0][1]));
            let q = vec2(-d.y, d.x) * 9.0;
            paint.line_segment([a - q, a + q], Stroke::new(3.0, Color32::WHITE));
            let tip = a + d * 24.0;
            paint.add(Shape::convex_polygon(vec![tip, tip - d * 10.0 + q * 0.7, tip - d * 10.0 - q * 0.7], Color32::WHITE, Stroke::NONE));
            let (ramps, pads) = (t.ramps(&m.level()), t.pads(&m.level(), &[]));
            let of = |r: &Ramp| [theme::RACE_SMALL, theme::RACE_GATE, theme::RACE_JUMP][r.kind];
            for (at, own) in ramps.iter().map(|r| (r, theme::RACE_LARGE)).chain(pads.iter().map(|r| (r, of(r)))) {
                let i = (at.s / t.gap) as usize % line.len();
                let (a, d) = (line[i], vec2(t.dir[i][0], -t.dir[i][1]));
                let q = vec2(-d.y, d.x) * 7.0;
                paint.add(Shape::convex_polygon(vec![a - d * 7.0 - q, a - d * 7.0 + q, a + d * 10.0], own, Stroke::new(1.0, Color32::BLACK)));
                paint.text(a - d * 2.0, Align2::CENTER_CENTER, at.size + 1, FontId::proportional(10.0), Color32::BLACK);
            }
            if self.tool == Tool::Road {
                for (i, w) in m.way.iter().enumerate() {
                    let on = self.picked == Some(i);
                    paint.circle(spot(r, size, *w), if on { 9.0 } else { 7.0 }, if on { p.accent } else { p.raised }, Stroke::new(2.0, p.text));
                    if m.up(i) != 0.0 {
                        paint.text(spot(r, size, *w) + vec2(11.0, -9.0), Align2::LEFT_CENTER, format!("{:+.0}", m.up(i)), FontId::proportional(12.0), p.text);
                    }
                }
            }
            paint.text(r.left_bottom() + vec2(12.0, -10.0), Align2::LEFT_BOTTOM, length(t.long()), FontId::proportional(13.0), p.dim);
        }
        if keys {
            let c = spot(r, size, self.cross);
            for (from, to) in [(vec2(-20.0, 0.0), vec2(-8.0, 0.0)), (vec2(8.0, 0.0), vec2(20.0, 0.0)), (vec2(0.0, -20.0), vec2(0.0, -8.0)), (vec2(0.0, 8.0), vec2(0.0, 20.0))] {
                paint.line_segment([c + from, c + to], Stroke::new(3.0, Color32::WHITE));
            }
            paint.rect_stroke(r, 10.0, Stroke::new(2.0, p.accent), StrokeKind::Inside);
        } else if esc {
            // Nothing else was chosen: back to the tracks.
            self.esc = true;
        }
    }
}
