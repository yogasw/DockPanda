// Edge reveal: when an app auto-hides the rail ("sidebar") or the header, this decides when the hidden
// part comes back and when it goes away again. A pure state machine: no DOM, no clock of its own, so it
// is tested with fake timers (tests/edge-reveal.test.mjs). main.js feeds it pointer and focus events and
// draws the result.
//
//   hidden --pointer in a hot zone or on the strip for `hoverIntentMs`--> shown
//   shown  --pointer and focus gone for `hideDelayMs`--> hidden
//
// While `isBlocked()` is true (a menu or a dialog is open) nothing is revealed and nothing is hidden: the
// decision is retried every `retryMs` until the block is gone. With `enabled` off (the manifest's
// `revealOnEdge: false`) the pointer never reveals a part; only `reveal()` (a keyboard action) does, and
// the pointer and focus still decide when that part goes away again.

/** Hot zones: the pointer this close to the left (bottom, on narrow windows) or top edge reveals a bar. */
export const ZONE_LEFT = 16;
export const ZONE_TOP = 24;
export const HOVER_INTENT_MS = 120;
export const HIDE_DELAY_MS = 600;
export const BLOCKED_RETRY_MS = 150;
export const PARTS = ["sidebar", "header"];

/**
 * @param {object} options
 * @param {(part: string, shown: boolean) => void} options.onChange called when a part should be drawn shown or hidden
 * @param {() => boolean} [options.isBlocked] true while a menu or dialog is open
 * @param {boolean} [options.enabled] false: the pointer never reveals (keyboard only)
 * @param {{ setTimeout: Function, clearTimeout: Function }} [options.timers] injected clock, defaults to the global one
 */
export function createEdgeReveal({
  onChange,
  isBlocked = () => false,
  enabled = true,
  timers = { setTimeout: (...args) => globalThis.setTimeout(...args), clearTimeout: (...args) => globalThis.clearTimeout(...args) },
  hoverIntentMs = HOVER_INTENT_MS,
  hideDelayMs = HIDE_DELAY_MS,
  retryMs = BLOCKED_RETRY_MS,
} = {}) {
  let on = enabled;
  const parts = Object.fromEntries(PARTS.map((part) => [part, { shown: false, zone: false, bar: false, focus: false, intent: null, hide: null }]));
  const hovering = (p) => p.zone || p.bar;
  const engaged = (p) => hovering(p) || p.focus;
  const stop = (p, key) => { if (p[key] !== null) { timers.clearTimeout(p[key]); p[key] = null; } };

  function set(part, shown) {
    const p = parts[part];
    if (p.shown === shown) return;
    p.shown = shown;
    onChange(part, shown);
  }
  function armIntent(part, delay) {
    const p = parts[part];
    stop(p, "intent");
    p.intent = timers.setTimeout(() => {
      p.intent = null;
      if (!on || p.shown || !hovering(p)) return;
      if (isBlocked()) return armIntent(part, retryMs);
      set(part, true);
    }, delay);
  }
  function armHide(part, delay) {
    const p = parts[part];
    stop(p, "hide");
    p.hide = timers.setTimeout(() => {
      p.hide = null;
      if (!p.shown || engaged(p)) return;
      if (isBlocked()) return armHide(part, retryMs);
      set(part, false);
    }, delay);
  }
  function settle(part) {
    const p = parts[part];
    if (engaged(p)) { stop(p, "hide"); if (hovering(p) && on && !p.shown && p.intent === null) armIntent(part, hoverIntentMs); return; }
    stop(p, "intent");
    if (p.shown && p.hide === null) armHide(part, hideDelayMs);
  }

  return {
    /** The pointer entered or left the hot zone (`source` "zone") or the bar or its strip (`source` "bar"). */
    pointer(part, source, inside) { parts[part][source] = Boolean(inside); settle(part); },
    /** Keyboard focus moved into or out of the bar. */
    focus(part, inside) { parts[part].focus = Boolean(inside); settle(part); },
    /** A keyboard action brings the part back at once. It goes away again when pointer and focus are gone. */
    reveal(part) { stop(parts[part], "intent"); set(part, true); settle(part); },
    /** Hides the part at once (an explicit toggle took over). */
    hide(part) { const p = parts[part]; stop(p, "intent"); stop(p, "hide"); set(part, false); },
    /** `revealOnEdge`: false stops the pointer from revealing anything. */
    setEnabled(value) {
      on = Boolean(value);
      for (const part of PARTS) { if (on) settle(part); else stop(parts[part], "intent"); }
    },
    isShown(part) { return parts[part].shown; },
    /** Forgets everything without notifying (another app was opened). */
    reset() { for (const part of PARTS) { const p = parts[part]; stop(p, "intent"); stop(p, "hide"); Object.assign(p, { shown: false, zone: false, bar: false, focus: false }); } },
  };
}
