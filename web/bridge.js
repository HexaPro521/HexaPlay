// What the web version of HexaPlay needs from the browser. Called from src/web.rs.

export const less_motion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export function get_setting(key) {
  try { return localStorage.getItem(key) ?? undefined; } catch { return undefined; }
}
export function set_setting(key, value) {
  try { localStorage.setItem(key, value); } catch { /* private window or full */ }
}

// The right button sets flags.
addEventListener("contextmenu", (e) => e.preventDefault());

// Keys only count while the canvas has the focus. After a pause or another app it may have lost it.
const awake = () => {
  const on = document.activeElement;
  if (!on || on === document.body || on === document.documentElement) document.getElementById("app")?.focus({ preventScroll: true });
};
addEventListener("keydown", awake, true);
addEventListener("focus", awake);

// ---------- HexaPlay ----------
const droid = globalThis.Droid;
export const is_tv = () => !!droid?.tv?.();
export const can_search = () => !!droid?.findRelay;
// The first call starts looking; a later one has the answer.
export const find_relay = (port) => droid?.findRelay?.(port) || undefined;
// The Android app can be the server itself.
export const relay_can = () => !!droid?.relayCan?.();
export const relay_start = (port) => droid?.relayStart?.(port) ?? "This device cannot be the server.";
export const relay_stop = () => droid?.relayStop?.();
export const relay_people = () => droid?.relayPeople?.() ?? -1;
export const relay_home = () => droid?.relayHome?.() ?? "";
export const can_back = (on) => { globalThis.hexaCanBack = on };
export const secure = () => location.protocol === "https:" && !droid;
// A page that came from a relay belongs to that relay. The public website has none.
export const page_server = () => droid || location.hostname.endsWith("github.io") || !location.protocol.startsWith("http") ? undefined : location.origin;
export const page_room = () => /^\?([A-Za-z]{4})$/.exec(location.search)?.[1].toUpperCase();

// ---------- Sound ----------
let ac, music, tune = -1;
const sounds = [];
const audio = () => {
  try { ac ??= new AudioContext(); } catch { return }
  if (ac.state === "suspended" && !document.hidden) ac.resume().catch(() => {});
  return ac;
};
// Browsers allow sound only after the first touch or key.
for (const e of ["pointerdown", "pointerup", "touchend", "keydown"]) addEventListener(e, () => ac && audio(), true);
document.addEventListener("visibilitychange", () => { if (ac) document.hidden ? ac.suspend().catch(() => {}) : audio(); });
const start = (id, loud, fast, loop) => {
  const a = audio(), b = sounds[id];
  if (!a || !b) return;
  const s = a.createBufferSource(), g = a.createGain();
  s.buffer = b; s.loop = loop; s.playbackRate.value = fast; g.gain.value = loud;
  s.connect(g).connect(a.destination);
  s.start();
  return s;
};
export function sound_load(id, rate, data) {
  const a = audio();
  if (!a) return;
  const b = a.createBuffer(1, data.length, rate);
  b.copyToChannel(new Float32Array(data), 0);
  sounds[id] = b;
}
// Before the first touch nothing is kept for later.
export function sound_play(id, loud, fast) { if (audio()?.state === "running") start(id, loud * 0.8, fast, false); }
export function sound_music(id, fast) {
  if (music && id === tune) { music.playbackRate.value = fast; return; }
  try { music?.stop(); } catch { /* never began */ }
  music = id < 0 ? undefined : start(id, 0.24, fast, true);
  tune = id;
}
export function buzz(ms) { try { navigator.vibrate?.(ms); } catch { /* not here */ } }

// ---------- Turning the phone to steer ----------
// How far it leans to the right, in degrees, whichever way it is held. NaN until the sensor says something.
let leaning = NaN, listening = false, asked = false, awake_lock;
const leans = (e) => {
  if (e.beta == null || e.gamma == null) return;
  const b = e.beta * Math.PI / 180, g = e.gamma * Math.PI / 180;
  // Where "up" is, seen from the phone, and which way the right side of the picture is.
  const up = [-Math.cos(b) * Math.sin(g), Math.sin(b)];
  const a = (screen.orientation?.angle ?? globalThis.orientation ?? 0) * Math.PI / 180;
  const side = -(up[0] * Math.cos(a) - up[1] * Math.sin(a));
  leaning = Math.asin(Math.max(-1, Math.min(1, side))) * 180 / Math.PI;
};
export const tilt_lean = () => leaning;
export const tilt_can = () => navigator.maxTouchPoints > 0 && "DeviceOrientationEvent" in globalThis;
// iPhones only let a touch ask for the sensor.
const ask = () => {
  if (!listening || asked) return;
  asked = true;
  globalThis.DeviceOrientationEvent?.requestPermission?.().then((a) => {
    asked = a !== "default";
    // Who listened before the permission hears nothing.
    removeEventListener("deviceorientation", leans);
    if (listening) addEventListener("deviceorientation", leans);
  }).catch(() => { asked = false });
};
addEventListener("touchend", ask, true);
addEventListener("click", ask, true);
const stay = () => {
  globalThis.Droid?.awake?.(listening);
  if (!listening || document.hidden) return;
  // Nobody touches the screen all the time, and it must not go dark.
  navigator.wakeLock?.request("screen").then((l) => { listening ? awake_lock = l : l.release() }).catch(() => {});
};
document.addEventListener("visibilitychange", stay);
export function tilt_want(on) {
  if (on === listening) return;
  listening = on;
  (on ? addEventListener : removeEventListener)("deviceorientation", leans);
  if (on) { stay(); return }
  leaning = NaN;
  stay();
  awake_lock?.release().catch(() => {});
  awake_lock = undefined;
}
