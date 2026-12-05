import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// shells/default has no package.json, so Node would load edge-reveal.js as CommonJS. The shell loads it as a
// browser module, so the test loads the same source as an ES module through a data: URL.
const source = readFileSync(new URL("../shells/default/edge-reveal.js", import.meta.url), "utf8");
const { createEdgeReveal, HIDE_DELAY_MS, HOVER_INTENT_MS, ZONE_LEFT, ZONE_TOP } = await import(`data:text/javascript;base64,${Buffer.from(source).toString("base64")}`);

/** A clock the test moves by hand. */
function fakeClock() {
  let now = 0;
  let next = 1;
  const pending = new Map();
  return {
    setTimeout(fn, delay) { const id = next++; pending.set(id, { at: now + delay, fn }); return id; },
    clearTimeout(id) { pending.delete(id); },
    tick(ms) {
      const end = now + ms;
      for (;;) {
        const due = [...pending.entries()].filter(([, timer]) => timer.at <= end).sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0];
        if (!due) break;
        pending.delete(due[0]);
        now = due[1].at;
        due[1].fn();
      }
      now = end;
    },
    get count() { return pending.size; },
  };
}

function setup(options = {}) {
  const clock = fakeClock();
  const log = [];
  const state = { blocked: false };
  const edge = createEdgeReveal({ timers: clock, onChange: (part, shown) => log.push(`${part}:${shown ? "show" : "hide"}`), isBlocked: () => state.blocked, ...options });
  return { clock, log, state, edge };
}

test("the constants match the documented hot zones and timings", () => {
  assert.deepEqual([ZONE_LEFT, ZONE_TOP, HOVER_INTENT_MS, HIDE_DELAY_MS], [16, 24, 120, 600]);
});

test("a bar is revealed only after the pointer stays for the hover intent", () => {
  const { clock, log, edge } = setup();
  edge.pointer("sidebar", "zone", true);
  clock.tick(HOVER_INTENT_MS - 1);
  assert.deepEqual(log, [], "not yet");
  clock.tick(1);
  assert.deepEqual(log, ["sidebar:show"]);
  assert.equal(edge.isShown("sidebar"), true);
});

test("a pointer that only grazes the zone never reveals the bar", () => {
  const { clock, log, edge } = setup();
  edge.pointer("header", "zone", true);
  clock.tick(60);
  edge.pointer("header", "zone", false);
  clock.tick(5000);
  assert.deepEqual(log, []);
  assert.equal(clock.count, 0, "no timer is left behind");
});

test("a shown bar hides 600ms after the pointer leaves it and its zone", () => {
  const { clock, log, edge } = setup();
  edge.pointer("sidebar", "zone", true);
  clock.tick(HOVER_INTENT_MS);
  edge.pointer("sidebar", "zone", false);
  edge.pointer("sidebar", "bar", true); // the pointer moved from the zone onto the bar that slid in
  clock.tick(10_000);
  assert.deepEqual(log, ["sidebar:show"], "still on the bar: stays");
  edge.pointer("sidebar", "bar", false);
  clock.tick(HIDE_DELAY_MS - 1);
  assert.deepEqual(log, ["sidebar:show"]);
  clock.tick(1);
  assert.deepEqual(log, ["sidebar:show", "sidebar:hide"]);
});

test("coming back before the hide delay keeps the bar and cancels the hide", () => {
  const { clock, log, edge } = setup();
  edge.pointer("header", "zone", true);
  clock.tick(HOVER_INTENT_MS);
  edge.pointer("header", "zone", false);
  clock.tick(HIDE_DELAY_MS - 100);
  edge.pointer("header", "bar", true);
  clock.tick(5000);
  assert.deepEqual(log, ["header:show"]);
});

test("keyboard focus inside the bar keeps it open", () => {
  const { clock, log, edge } = setup();
  edge.pointer("header", "bar", true);
  clock.tick(HOVER_INTENT_MS);
  edge.focus("header", true);
  edge.pointer("header", "bar", false);
  clock.tick(10_000);
  assert.deepEqual(log, ["header:show"]);
  edge.focus("header", false);
  clock.tick(HIDE_DELAY_MS);
  assert.deepEqual(log, ["header:show", "header:hide"]);
});

test("an open menu or dialog blocks both revealing and hiding", () => {
  const { clock, log, state, edge } = setup();
  state.blocked = true;
  edge.pointer("sidebar", "zone", true);
  clock.tick(2000);
  assert.deepEqual(log, [], "nothing is revealed while blocked");
  state.blocked = false;
  clock.tick(500);
  assert.deepEqual(log, ["sidebar:show"], "the pointer is still there once the block ends");

  edge.pointer("sidebar", "zone", false);
  state.blocked = true;
  clock.tick(5000);
  assert.deepEqual(log, ["sidebar:show"], "nothing is hidden while blocked");
  state.blocked = false;
  clock.tick(500);
  assert.deepEqual(log, ["sidebar:show", "sidebar:hide"]);
});

test("with reveal on edge off the pointer reveals nothing, only the keyboard does", () => {
  const { clock, log, edge } = setup({ enabled: false });
  edge.pointer("sidebar", "zone", true);
  edge.pointer("header", "bar", true);
  clock.tick(10_000);
  assert.deepEqual(log, [], "the pointer on the edge does nothing");
  edge.pointer("header", "bar", false);

  edge.reveal("header");
  assert.deepEqual(log, ["header:show"], "the keyboard brings the header back at once");
  clock.tick(HIDE_DELAY_MS);
  assert.deepEqual(log, ["header:show", "header:hide"], "and it goes away again when nothing holds it");

  edge.reveal("header");
  edge.focus("header", true);
  clock.tick(10_000);
  assert.equal(edge.isShown("header"), true, "focus holds it open");
});

test("turning reveal on edge on or off at run time takes effect", () => {
  const { clock, log, edge } = setup({ enabled: false });
  edge.pointer("sidebar", "zone", true);
  clock.tick(1000);
  edge.setEnabled(true);
  clock.tick(HOVER_INTENT_MS);
  assert.deepEqual(log, ["sidebar:show"], "the pointer already on the zone counts");
  edge.pointer("sidebar", "zone", false);
  clock.tick(HIDE_DELAY_MS);
  edge.pointer("sidebar", "zone", true);
  edge.setEnabled(false);
  clock.tick(5000);
  assert.deepEqual(log, ["sidebar:show", "sidebar:hide"], "no new reveal once it is off");
});

test("the two bars are independent", () => {
  const { clock, log, edge } = setup();
  edge.pointer("sidebar", "zone", true);
  clock.tick(HOVER_INTENT_MS);
  edge.pointer("header", "zone", true);
  clock.tick(HOVER_INTENT_MS);
  edge.pointer("sidebar", "zone", false);
  clock.tick(HIDE_DELAY_MS);
  assert.deepEqual(log, ["sidebar:show", "header:show", "sidebar:hide"]);
  assert.equal(edge.isShown("header"), true);
});

test("an explicit hide and a reset leave no timers behind", () => {
  const { clock, log, edge } = setup();
  edge.pointer("sidebar", "zone", true);
  clock.tick(HOVER_INTENT_MS);
  edge.pointer("sidebar", "zone", false);
  edge.hide("sidebar");
  assert.deepEqual(log, ["sidebar:show", "sidebar:hide"]);
  assert.equal(clock.count, 0);
  edge.pointer("header", "zone", true);
  edge.reset();
  assert.equal(clock.count, 0);
  clock.tick(5000);
  assert.deepEqual(log, ["sidebar:show", "sidebar:hide"], "a reset is silent");
  assert.equal(edge.isShown("header"), false);
});
