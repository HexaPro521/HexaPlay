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
