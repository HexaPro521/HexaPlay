//! The web version, also inside the Android app.

use crate::{motion, rng::Rng, ui::{App, Device}};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/web/bridge.js")]
extern "C" {
    pub fn less_motion() -> bool;
    pub fn tilt_want(on: bool);
    pub fn tilt_lean() -> f64;
    pub fn tilt_can() -> bool;
    fn get_setting(key: &str) -> Option<String>;
    fn set_setting(key: &str, value: &str);
    fn is_tv() -> bool;
    fn can_search() -> bool;
    fn find_relay(port: u16) -> Option<String>;
    pub fn can_back(on: bool);
    fn relay_can() -> bool;
    pub fn relay_start(port: u16) -> String;
    pub fn relay_stop();
    pub fn relay_people() -> i32;
    pub fn relay_home() -> String;
    fn secure() -> bool;
    fn page_server() -> Option<String>;
    fn page_room() -> Option<String>;
}
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = hexaplayReady)]
    fn ready();
    #[wasm_bindgen(js_name = hexaplayFailed)]
    fn failed(why: &str);
}

pub fn find(port: u16) -> Option<String> {
    find_relay(port)
}

pub fn start() {
    motion::detect();
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("app"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("the page has a canvas");
        let make = |cc: &eframe::CreationContext| {
            let write = Box::new(|t: &str| set_setting("hexaplay", t));
            let device = Device { tv: is_tv(), server: page_server(), room: page_room(), search: can_search(), secure: secure(), serve: relay_can(), sound: true };
            Ok(Box::new(App::new(&cc.egui_ctx, get_setting("hexaplay").as_deref(), Some(write), Rng::from_time(), device).on(cc)) as Box<dyn eframe::App>)
        };
        match eframe::WebRunner::new().start(canvas, eframe::WebOptions { wgpu_options: crate::gpu::modest(), ..Default::default() }, Box::new(make)).await {
            Ok(()) => ready(),
            Err(e) => {
                web_sys::console::error_1(&e);
                failed("HexaPlay cannot draw here. It needs WebGPU or WebGL 2; turn on hardware acceleration in the browser's settings.");
            }
        }
    });
}
