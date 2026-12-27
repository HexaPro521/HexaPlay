//! Draws simple bodies on the graphics card, with a sky and shadows, into a picture for the window.

use super::math::{O, V3, v};
use eframe::egui::{Color32, Pos2, Rect, TextureId, pos2};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Cube,
    Ball,
    Tube,
    Cone,
    Hex,
    Ring,
}
const SHAPES: usize = 6;

/// One body. Those with a key glide from step to step, those with key 0 do not.
#[derive(Clone, Copy, Debug)]
pub struct Obj {
    pub key: u32,
    pub s: Shape,
    pub p: V3,
    /// The whole width, height and depth.
    pub d: V3,
    pub q: [f32; 4],
    pub c: Color32,
}
/// Turned around its height, then leaning forwards and to the side.
pub fn turn(yaw: f32, pitch: f32, roll: f32) -> [f32; 4] {
    let ((sy, cy), (sp, cp), (sr, cr)) = ((yaw / 2.0).sin_cos(), (pitch / 2.0).sin_cos(), (roll / 2.0).sin_cos());
    [cy * sp * cr + sy * cp * sr, sy * cp * cr - cy * sp * sr, cy * cp * sr - sy * sp * cr, cy * cp * cr + sy * sp * sr]
}
pub const FLAT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

#[derive(Default)]
pub struct Scene {
    pub all: Vec<Obj>,
}
impl Scene {
    pub fn put(&mut self, key: u32, s: Shape, p: V3, d: V3, q: [f32; 4], c: Color32) {
        self.all.push(Obj { key, s, p, d, q, c });
    }
    pub fn cube(&mut self, p: V3, d: V3, c: Color32) {
        self.put(0, Shape::Cube, p, d, FLAT, c);
    }
    pub fn ball(&mut self, key: u32, p: V3, r: f32, c: Color32) {
        self.put(key, Shape::Ball, p, v(r, r, r) * 2.0, FLAT, c);
    }
    pub fn tube(&mut self, p: V3, r: f32, h: f32, c: Color32) {
        self.put(0, Shape::Tube, p, v(r * 2.0, h, r * 2.0), FLAT, c);
    }
    /// A flat ring on the floor.
    pub fn ring(&mut self, key: u32, p: V3, r: f32, c: Color32) {
        self.put(key, Shape::Ring, p, v(r * 2.0, 0.6, r * 2.0), FLAT, c);
    }
    /// A round bar from one point to another.
    pub fn bar(&mut self, a: V3, b: V3, r: f32, c: Color32) {
        let d = b - a;
        let l = d.len().max(1e-4);
        let yaw = d.x.atan2(d.z);
        let pitch = (d.y / l).clamp(-1.0, 1.0).acos();
        self.put(0, Shape::Tube, (a + b) * 0.5, v(r * 2.0, l, r * 2.0), turn(yaw, pitch, 0.0), c);
    }
    /// The picture between two steps.
    pub fn between(a: &Scene, b: &Scene, k: f32) -> Vec<Obj> {
        let old: HashMap<u32, &Obj> = a.all.iter().filter(|o| o.key != 0).map(|o| (o.key, o)).collect();
        b.all
            .iter()
            .map(|n| match old.get(&n.key).filter(|o| n.key != 0 && o.s == n.s && (o.p - n.p).len() < 2.5) {
                Some(o) => {
                    let near = (0..4).map(|i| o.q[i] * n.q[i]).sum::<f32>() < 0.0;
                    let mut q = [0.0; 4];
                    (0..4).for_each(|i| q[i] = o.q[i] * (1.0 - k) * if near { -1.0 } else { 1.0 } + n.q[i] * k);
                    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                    Obj { p: o.p.mix(n.p, k), d: o.d.mix(n.d, k), q: q.map(|x| x / l), ..*n }
                }
                None => *n,
            })
            .collect()
    }
}

/// What has to fit into the picture: a box around `c`, seen from above at an angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub c: V3,
    pub half: V3,
    pub pitch: f32,
}
const OPEN: f32 = 0.34;
impl Cam {
    fn axes(&self) -> [V3; 3] {
        let (s, c) = self.pitch.sin_cos();
        let back = v(0.0, s, c);
        [v(1.0, 0.0, 0.0), back.cross(v(1.0, 0.0, 0.0)), back]
    }
    fn far(&self, aspect: f32) -> f32 {
        let [_, y, z] = self.axes();
        let mut d = 1.0f32;
        for i in 0..8 {
            let s = |b: i32| if i >> b & 1 == 1 { 1.0 } else { -1.0 };
            let q = v(self.half.x * s(0), self.half.y * s(1), self.half.z * s(2));
            d = d.max(q.dot(z) + (q.x.abs() / (OPEN * aspect)).max(q.dot(y).abs() / OPEN));
        }
        d * 1.03
    }
    pub fn project(&self, p: V3, r: Rect) -> Option<Pos2> {
        let [x, y, z] = self.axes();
        let a = r.aspect_ratio();
        let q = p - self.c;
        let w = self.far(a) - q.dot(z);
        (w > 0.1).then(|| pos2(r.center().x + q.dot(x) / (w * OPEN * a) * r.width() / 2.0, r.center().y - q.dot(y) / (w * OPEN) * r.height() / 2.0))
    }
    fn matrix(&self, aspect: f32) -> [[f32; 4]; 4] {
        let [x, y, z] = self.axes();
        let far = self.far(aspect);
        let eye = self.c + z * far;
        let (n, f) = ((far * 0.05).max(0.2), far * 4.0 + 60.0);
        let k = f / (n - f);
        let (sx, sy) = (1.0 / (OPEN * aspect), 1.0 / OPEN);
        let col = |i: fn(V3) -> f32| [i(x) * sx, i(y) * sy, i(z) * k, -i(z)];
        [col(|a| a.x), col(|a| a.y), col(|a| a.z), [-eye.dot(x) * sx, -eye.dot(y) * sy, -eye.dot(z) * k + n * k, eye.dot(z)]]
    }
}

const SHADER: &str = "
struct View { m: mat4x4f, l: mat4x4f, light: vec4f, eye: vec4f, top: vec4f, low: vec4f }
@group(0) @binding(0) var<uniform> u: View;
@group(1) @binding(0) var dark: texture_depth_2d;
@group(1) @binding(1) var near: sampler_comparison;
struct In { @location(0) at: vec3f, @location(1) normal: vec3f, @location(2) p: vec3f, @location(3) d: vec3f, @location(4) q: vec4f, @location(5) c: vec4f }
struct Out { @builtin(position) at: vec4f, @location(0) c: vec4f, @location(1) n: vec3f, @location(2) w: vec3f }
fn spin(q: vec4f, a: vec3f) -> vec3f { return a + 2.0 * cross(q.xyz, cross(q.xyz, a) + q.w * a); }
@vertex fn body(i: In) -> Out {
    let w = i.p + spin(i.q, i.at * i.d);
    return Out(u.m * vec4f(w, 1.0), i.c, spin(i.q, i.normal / max(i.d, vec3f(0.001))), w);
}
@vertex fn shadow_at(i: In) -> @builtin(position) vec4f { return u.l * vec4f(i.p + spin(i.q, i.at * i.d), 1.0); }
@fragment fn shade(i: Out) -> @location(0) vec4f {
    let n = normalize(i.n);
    let s = u.l * vec4f(i.w + n * 0.06, 1.0);
    let uv = vec2f(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5);
    var lit = 0.0;
    let px = 1.0 / 1024.0;
    lit += textureSampleCompareLevel(dark, near, uv + vec2f(-px, -px), s.z - 0.002);
    lit += textureSampleCompareLevel(dark, near, uv + vec2f(px, -px), s.z - 0.002);
    lit += textureSampleCompareLevel(dark, near, uv + vec2f(-px, px), s.z - 0.002);
    lit += textureSampleCompareLevel(dark, near, uv + vec2f(px, px), s.z - 0.002);
    let inside = all(uv > vec2f(0.0)) && all(uv < vec2f(1.0));
    let sun = max(dot(n, u.light.xyz), 0.0) * select(1.0, lit * 0.25, inside);
    let sky = 0.5 + 0.5 * n.y;
    let toward = normalize(u.eye.xyz - i.w);
    let edge = pow(1.0 - max(dot(n, toward), 0.0), 3.0) * 0.12;
    let shine = pow(max(dot(n, normalize(toward + u.light.xyz)), 0.0), 40.0) * 0.16 * sun;
    let c = i.c.rgb * (0.34 + 0.24 * sky + 0.52 * sun) + edge + shine;
    return vec4f(min(c, vec3f(1.0)) * i.c.a, i.c.a);
}
struct Sky { @builtin(position) at: vec4f, @location(0) y: f32 }
@vertex fn sky(@builtin(vertex_index) i: u32) -> Sky {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return Sky(vec4f(p, 1.0, 1.0), p.y * 0.5 + 0.5);
}
@fragment fn air(i: Sky) -> @location(0) vec4f { return vec4f(mix(u.low.rgb, u.top.rgb, clamp(i.y, 0.0, 1.0)), 1.0); }
";
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const SHADOW: u32 = 1024;

/// The bodies as triangles, each one unit large around the middle: position and normal.
fn meshes() -> (Vec<[f32; 6]>, [std::ops::Range<u32>; SHAPES]) {
    let mut m: Vec<[f32; 6]> = vec![];
    let mut at = vec![0];
    let p = |a: V3, n: V3| [a.x, a.y, a.z, n.x, n.y, n.z];
    let quad = |m: &mut Vec<[f32; 6]>, q: [[f32; 6]; 4]| [0, 1, 2, 0, 2, 3].iter().for_each(|i| m.push(q[*i]));
    for (n, a) in [(v(1., 0., 0.), v(0., 1., 0.)), (v(0., 1., 0.), v(0., 0., 1.)), (v(0., 0., 1.), v(1., 0., 0.))] {
        for s in [1.0, -1.0] {
            let (n, b) = (n * s, (n * s).cross(a));
            quad(&mut m, [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(i, j)| p((n + a * i + b * j) * 0.5, n)));
        }
    }
    at.push(m.len() as u32);
    let circle = |i: usize, n: usize| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
    // Ball
    let on = |i: usize, j: usize| {
        let ((s, c), (h, r)) = (circle(i, 20), (std::f32::consts::PI * (j as f32 / 12.0 - 0.5)).sin_cos());
        let n = v(s * r, h, c * r);
        p(n * 0.5, n)
    };
    (0..12).for_each(|j| (0..20).for_each(|i| quad(&mut m, [on(i, j), on(i + 1, j), on(i + 1, j + 1), on(i, j + 1)])));
    at.push(m.len() as u32);
    // Tube, cone and the six-sided body: walls between circles, and lids.
    for (n, smooth, rings) in [
        (24, true, &[(0.0, -0.5), (0.5, -0.5), (0.5, 0.5), (0.0, 0.5)][..]),
        (20, true, &[(0.0, -0.5), (0.5, -0.5), (0.0, 0.5)][..]),
        (6, false, &[(0.0, -0.5), (0.42, -0.5), (0.5, -0.4), (0.5, 0.28), (0.4, 0.44), (0.0, 0.5)][..]),
    ] {
        for w in rings.windows(2) {
            let ((r1, y1), (r2, y2)) = (w[0], w[1]);
            let up = v(y2 - y1, r1 - r2, 0.0).unit();
            for i in 0..n {
                let c = |k: usize, r: f32, y: f32| {
                    let (s, c) = circle(k, n);
                    let (ns, nc) = if smooth { (s, c) } else { ((i as f32 + 0.5) / n as f32 * std::f32::consts::TAU).sin_cos() };
                    p(v(s * r, y, c * r), v(ns * up.x, up.y, nc * up.x).unit())
                };
                quad(&mut m, [c(i, r1, y1), c(i + 1, r1, y1), c(i + 1, r2, y2), c(i, r2, y2)]);
            }
        }
        at.push(m.len() as u32);
    }
    // Ring: its height is that of the tube, relative to 0.12 of the width.
    let on = |i: usize, j: usize| {
        let ((s, c), (h, r)) = (circle(i, 36), circle(j, 8));
        p(v(s * (0.46 + 0.04 * r), h * 0.06, c * (0.46 + 0.04 * r)), v(s * r, h, c * r))
    };
    (0..36).for_each(|i| (0..8).for_each(|j| quad(&mut m, [on(i, j), on(i + 1, j), on(i + 1, j + 1), on(i, j + 1)])));
    at.push(m.len() as u32);
    (m, std::array::from_fn(|i| at[i]..at[i + 1]))
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Item {
    p: [f32; 3],
    d: [f32; 3],
    q: [f32; 4],
    c: [u8; 4],
}
struct Buffers {
    px: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    gpu: RenderState,
    solid: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
    cast: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    view: wgpu::BindGroup,
    dark: wgpu::TextureView,
    shadow: wgpu::BindGroup,
    mesh: wgpu::Buffer,
    parts: [std::ops::Range<u32>; SHAPES],
    items: Option<(u64, wgpu::Buffer)>,
    /// The large picture and the small ones have their own.
    buffers: [Option<Buffers>; 2],
    pictures: HashMap<usize, ([u32; 2], wgpu::TextureView, TextureId)>,
    /// Fewer points on a device that is too slow: 1 down to 0.4 of the width.
    pub fine: f32,
    pace: (f64, f64, u32),
}

impl Renderer {
    /// Once per picture of a game: looks whether this device keeps up.
    pub fn watch(&mut self, now: f64) {
        let (last, sum, n) = self.pace;
        let d = now - last;
        self.pace = if d > 0.5 { (now, 0.0, 0) } else { (now, sum + d, n + 1) };
        if self.pace.2 >= 40 {
            if self.pace.1 / 40.0 > 0.036 {
                self.fine = (self.fine * 0.8).max(0.4);
            }
            (self.pace.1, self.pace.2) = (0.0, 0);
        }
    }
    pub fn new(gpu: &RenderState) -> Renderer {
        use wgpu::*;
        let d = &gpu.device;
        let module = d.create_shader_module(ShaderModuleDescriptor { label: Some("arena"), source: ShaderSource::Wgsl(SHADER.into()) });
        let entry = |binding, visibility, ty| BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let one = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("view"), entries: &[entry(0, ShaderStages::VERTEX_FRAGMENT, BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })] });
        let two = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                entry(0, ShaderStages::FRAGMENT, BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: false }),
                entry(1, ShaderStages::FRAGMENT, BindingType::Sampler(SamplerBindingType::Comparison)),
            ],
        });
        let small = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some("shadow"), bind_group_layouts: &[Some(&one)], immediate_size: 0 });
        let whole = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some("arena"), bind_group_layouts: &[Some(&one), Some(&two)], immediate_size: 0 });
        let place = vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let item = vertex_attr_array![2 => Float32x3, 3 => Float32x3, 4 => Float32x4, 5 => Unorm8x4];
        let make = |vs: &str, fs: Option<&str>, bodies: bool, write: bool| {
            let all = [Some(VertexBufferLayout { array_stride: 24, step_mode: VertexStepMode::Vertex, attributes: &place }), Some(VertexBufferLayout { array_stride: 44, step_mode: VertexStepMode::Instance, attributes: &item })];
            let target = [Some(ColorTargetState { format: COLOR, blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::ALL })];
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(if fs.is_some() { &whole } else { &small }),
                vertex: VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: if bodies { &all } else { &[] } },
                primitive: Default::default(),
                depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }),
                multisample: MultisampleState { count: if fs.is_some() { SAMPLES } else { 1 }, ..Default::default() },
                fragment: fs.map(|f| FragmentState { module: &module, entry_point: Some(f), compilation_options: Default::default(), targets: &target }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (points, parts) = meshes();
        let mesh = d.create_buffer(&BufferDescriptor { label: Some("bodies"), size: points.len() as u64 * 24, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false });
        gpu.queue.write_buffer(&mesh, 0, bytemuck::cast_slice(&points));
        let uniform = d.create_buffer(&BufferDescriptor { label: Some("view"), size: 192, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let dark = Self::texture(d, [SHADOW; 2], DEPTH, 1, TextureUsages::TEXTURE_BINDING);
        let near = d.create_sampler(&SamplerDescriptor { compare: Some(CompareFunction::LessEqual), mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        Renderer {
            solid: make("body", Some("shade"), true, true),
            clear: make("body", Some("shade"), true, false),
            cast: make("shadow_at", None, true, true),
            sky: make("sky", Some("air"), false, false),
            view: d.create_bind_group(&BindGroupDescriptor { label: Some("view"), layout: &one, entries: &[BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }] }),
            shadow: d.create_bind_group(&BindGroupDescriptor { label: Some("shadow"), layout: &two, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&dark) }, BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&near) }] }),
            gpu: gpu.clone(),
            uniform,
            dark,
            mesh,
            parts,
            items: None,
            buffers: [None, None],
            pictures: HashMap::new(), fine: 1.0, pace: (0.0, 0.0, 0),
        }
    }
    fn texture(d: &wgpu::Device, px: [u32; 2], format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages) -> wgpu::TextureView {
        d.create_texture(&wgpu::TextureDescriptor { label: Some("arena"), size: wgpu::Extent3d { width: px[0], height: px[1], depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage, view_formats: &[] })
            .create_view(&Default::default())
    }
    /// A picture that was drawn before.
    pub fn have(&self, slot: usize) -> Option<TextureId> {
        self.pictures.get(&slot).map(|p| p.2)
    }

    /// Draws into the picture with this number; 0 is the large one.
    pub fn draw(&mut self, slot: usize, px: [u32; 2], cam: &Cam, all: &[Obj], sky: [Color32; 2]) -> TextureId {
        let d = &self.gpu.device;
        let none = wgpu::TextureUsages::empty();
        let px = px.map(|x| x.clamp(1, d.limits().max_texture_dimension_2d));
        if self.pictures.get(&slot).is_none_or(|p| p.0 != px) {
            let view = Self::texture(d, px, COLOR, 1, wgpu::TextureUsages::TEXTURE_BINDING);
            let mut r = self.gpu.renderer.write();
            let id = match self.pictures.get(&slot) {
                Some(p) => {
                    r.update_egui_texture_from_wgpu_texture(d, &view, wgpu::FilterMode::Linear, p.2);
                    p.2
                }
                None => r.register_native_texture(d, &view, wgpu::FilterMode::Linear),
            };
            self.pictures.insert(slot, (px, view, id));
        }
        let b = &mut self.buffers[slot.min(1)];
        if b.as_ref().is_none_or(|b| b.px != px) {
            *b = Some(Buffers { px, color: Self::texture(d, px, COLOR, SAMPLES, none), depth: Self::texture(d, px, DEPTH, SAMPLES, none) });
        }

        // Clear bodies come last, the farthest first.
        let back = cam.axes()[2];
        let (mut solid, mut clear): (Vec<&Obj>, Vec<&Obj>) = all.iter().partition(|o| o.c.a() == 255);
        solid.sort_by_key(|o| o.s as u8);
        clear.sort_by(|a, b| a.p.dot(back).total_cmp(&b.p.dot(back)));
        let items: Vec<Item> = solid.iter().chain(&clear).map(|o| Item { p: [o.p.x, o.p.y, o.p.z], d: [o.d.x, o.d.y, o.d.z], q: o.q, c: o.c.to_srgba_unmultiplied() }).collect();
        let bytes: &[u8] = bytemuck::cast_slice(&items);
        if self.items.as_ref().is_none_or(|i| i.0 < bytes.len() as u64) {
            let room = (bytes.len() as u64 * 3 / 2).max(44 * 512) / 44 * 44;
            self.items = Some((room, d.create_buffer(&wgpu::BufferDescriptor { label: Some("items"), size: room, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })));
        }
        let list = &self.items.as_ref().unwrap().1;
        if !bytes.is_empty() {
            self.gpu.queue.write_buffer(list, 0, bytes);
        }

        let light = v(-0.32, 1.0, 0.38).unit();
        let aspect = px[0] as f32 / px[1] as f32;
        let reach = cam.half.len() + 3.0;
        let (lx, ly) = (v(1.0, 0.0, 0.0).cross(light).unit(), O);
        let (lx, _) = (light.cross(lx).unit(), ly);
        let ly = light.cross(lx);
        let col = |i: fn(V3) -> f32| [i(lx) / reach, i(ly) / reach, -i(light) / (reach * 4.0), 0.0];
        let lm = [col(|a| a.x), col(|a| a.y), col(|a| a.z), [-cam.c.dot(lx) / reach, -cam.c.dot(ly) / reach, 0.5 + cam.c.dot(light) / (reach * 4.0), 1.0]];
        let eye = cam.c + back * cam.far(aspect);
        let four = |a: V3| [a.x, a.y, a.z, 0.0];
        let paint = |c: Color32| [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0];
        let m = cam.matrix(aspect);
        let u: [[f32; 4]; 12] = [m[0], m[1], m[2], m[3], lm[0], lm[1], lm[2], lm[3], four(light), four(eye), paint(sky[0]), paint(sky[1])];
        self.gpu.queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));

        // Not all graphics cards can start in the middle of a list, so every shape gets its own piece of it.
        let bodies = |p: &mut wgpu::RenderPass, from: usize, all: &[&Obj]| {
            let mut i = 0;
            while i < all.len() {
                let n = all[i..].iter().take_while(|o| o.s == all[i].s).count();
                p.set_vertex_buffer(1, list.slice((from + i) as u64 * 44..(from + i + n) as u64 * 44));
                p.draw(self.parts[all[i].s as usize].clone(), 0..n as u32);
                i += n;
            }
        };
        let mut e = d.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.dark, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_pipeline(&self.cast);
            p.set_bind_group(0, &self.view, &[]);
            p.set_vertex_buffer(0, self.mesh.slice(..));
            bodies(&mut p, 0, &solid);
        }
        {
            let b = self.buffers[slot.min(1)].as_ref().unwrap();
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("arena"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &b.color, depth_slice: None, resolve_target: Some(&self.pictures[&slot].1), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &b.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.view, &[]);
            p.set_bind_group(1, &self.shadow, &[]);
            p.set_pipeline(&self.sky);
            p.draw(0..3, 0..1);
            p.set_vertex_buffer(0, self.mesh.slice(..));
            p.set_pipeline(&self.solid);
            bodies(&mut p, 0, &solid);
            p.set_pipeline(&self.clear);
            bodies(&mut p, solid.len(), &clear);
        }
        self.gpu.queue.submit([e.finish()]);
        self.pictures[&slot].2
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        let mut r = self.gpu.renderer.write();
        self.pictures.values().for_each(|p| r.free_texture(&p.2));
    }
}
