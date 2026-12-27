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
