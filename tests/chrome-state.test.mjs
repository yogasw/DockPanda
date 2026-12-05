import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// The shell modules have no package.json, so they load as ES modules through data: URLs (see edge-reveal.test.mjs).
const load = (name) => import(`data:text/javascript;base64,${Buffer.from(readFileSync(new URL(`../shells/default/${name}`, import.meta.url), "utf8")).toString("base64")}`);
const { chromeState, f11Action, HINT_TEXT } = await load("chrome-state.js");
const { createEdgeReveal, HOVER_INTENT_MS } = await load("edge-reveal.js");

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
  };
}

const bool = [false, true];
/** Every combination of the four manifest flags. */
const flagSets = bool.flatMap((autoHideHeader) => bool.flatMap((autoHideSidebar) => bool.flatMap((hideWindowControls) => bool.map((hidePanelIcons) => ({ autoHideHeader, autoHideSidebar, hideWindowControls, hidePanelIcons })))));

/** The rule, written out once more, independent of the implementation. */
function expected(declared, { fullscreen, revealed, restored }) {
  const header = declared.autoHideHeader && !restored && !revealed.header;
  const sidebar = declared.autoHideSidebar && !restored && !revealed.sidebar;
  const together = restored || revealed.header;
  return {
    header,
    sidebar,
    windowControls: !restored && !together && (declared.hideWindowControls || fullscreen),
    panelIcons: !restored && !together && declared.hidePanelIcons,
  };
}
const hiddenOf = (view) => ({ header: view.header.hidden, sidebar: view.sidebar.hidden, windowControls: view.windowControls.hidden, panelIcons: view.panelIcons.hidden });

test("state matrix: every flag set x fullscreen x revealed parts x escape hatch", () => {
  let cases = 0;
  for (const declared of flagSets) {
    for (const fullscreen of bool) {
      for (const headerRevealed of bool) {
        for (const sidebarRevealed of bool) {
          for (const restored of bool) {
            const revealed = { header: headerRevealed, sidebar: sidebarRevealed };
            const view = chromeState({ declared, reveal: revealed, restored, fullscreen, frameless: true });
            assert.deepEqual(hiddenOf(view), expected(declared, { fullscreen, revealed, restored }), JSON.stringify({ declared, fullscreen, revealed, restored }));
            assert.equal(view.anyHidden, Object.values(hiddenOf(view)).some(Boolean));
            cases += 1;
          }
        }
      }
    }
  }
  assert.equal(cases, 16 * 2 * 2 * 2 * 2);
});

test("nothing hidden is a trap: restoring always shows every part, in fullscreen and with every flag on", () => {
  for (const declared of flagSets) {
    for (const fullscreen of bool) {
      const view = chromeState({ declared, override: { header: true, sidebar: true }, restored: true, fullscreen, frameless: true });
      assert.equal(view.anyHidden, false, JSON.stringify({ declared, fullscreen }));
      assert.equal(view.header.wanted || view.sidebar.wanted, false, "the auto-hide classes are off while restored");
    }
  }
});

test("an explicit toggle beats the manifest, in both directions", () => {
  const declared = { autoHideHeader: true, autoHideSidebar: false };
  assert.equal(chromeState({ declared, override: { header: false } }).header.hidden, false);
  assert.equal(chromeState({ declared, override: { sidebar: true } }).sidebar.hidden, true);
  assert.equal(chromeState({ declared, override: { sidebar: true }, reveal: { sidebar: true } }).sidebar.hidden, false);
});

test("window controls only exist with a custom title bar; fullscreen hides them like the flag does", () => {
  const declared = { hideWindowControls: false };
  assert.equal(chromeState({ declared, frameless: false, fullscreen: true }).windowControls.present, false);
  assert.equal(chromeState({ declared, frameless: false, fullscreen: true }).windowControls.hidden, false, "native decorations are not ours to hide");
  assert.equal(chromeState({ declared, frameless: true }).windowControls.hidden, false);
  assert.equal(chromeState({ declared, frameless: true, fullscreen: true }).windowControls.hidden, true);
  assert.equal(chromeState({ declared, frameless: true, fullscreen: true, reveal: { header: true } }).windowControls.hidden, false, "the header reveal brings them back");
});

test("a phone keeps its panel icons: there is no keyboard to bring them back", () => {
  assert.equal(chromeState({ declared: { hidePanelIcons: true }, mobile: true }).panelIcons.hidden, false);
  assert.equal(chromeState({ declared: { hidePanelIcons: true } }).panelIcons.hidden, true);
});

test("F11: the escape hatch when something can be hidden, fullscreen when nothing can", () => {
  assert.equal(f11Action({ declared: { autoHideHeader: true } }), "restore");
  assert.equal(f11Action({ declared: { hidePanelIcons: true } }), "restore");
  assert.equal(f11Action({ declared: { hideWindowControls: true }, frameless: true }), "restore");
  assert.equal(f11Action({ declared: { hideWindowControls: true }, frameless: false }), "fullscreen", "no custom window controls, nothing to restore");
  assert.equal(f11Action({ declared: {}, frameless: true, fullscreen: true }), "restore", "fullscreen hides the window controls");
  assert.equal(f11Action({ declared: {} }), "fullscreen");
  assert.equal(f11Action({ declared: { autoHideHeader: true }, restored: true }), "rehide");
  assert.equal(f11Action({ declared: { autoHideHeader: true }, override: { header: false } }), "fullscreen", "the user already showed the header");
  assert.match(HINT_TEXT, /F11/);
});

/** Feeds the real edge-reveal machine and reads its answer back into chromeState, like main.js does. */
function scenario(declared, { revealOnEdge, fullscreen = false }) {
  const clock = fakeClock();
  const reveal = { header: false, sidebar: false };
  const edge = createEdgeReveal({ timers: clock, enabled: revealOnEdge, onChange: (part, shown) => { reveal[part] = shown; } });
  const view = () => chromeState({ declared, reveal, fullscreen, frameless: true });
  return { edge, clock, view };
}

test("revealOnEdge x pointer: the pointer brings the window controls and panel icons back with the header", () => {
  for (const declared of flagSets.filter((flags) => flags.hideWindowControls || flags.hidePanelIcons)) {
    for (const fullscreen of bool) {
      const on = scenario(declared, { revealOnEdge: true, fullscreen });
      assert.equal(on.view().windowControls.hidden, declared.hideWindowControls || fullscreen);
      on.edge.pointer("header", "zone", true);
      on.clock.tick(HOVER_INTENT_MS + 1);
      assert.equal(on.view().windowControls.hidden, false, "revealed together with the header");
      assert.equal(on.view().panelIcons.hidden, false);
      on.edge.pointer("header", "zone", false);
      on.clock.tick(5000);
      assert.equal(on.view().panelIcons.hidden, declared.hidePanelIcons, "and gone again with it");

      const off = scenario(declared, { revealOnEdge: false, fullscreen });
      off.edge.pointer("header", "zone", true);
      off.clock.tick(5000);
      assert.equal(off.view().panelIcons.hidden, declared.hidePanelIcons, "revealOnEdge off: the pointer changes nothing");
      assert.equal(off.view().windowControls.hidden, declared.hideWindowControls || fullscreen);
    }
  }
});

test("revealOnEdge off: the keyboard still brings everything back", () => {
  for (const revealOnEdge of bool) {
    const declared = { autoHideHeader: true, autoHideSidebar: true, hideWindowControls: true, hidePanelIcons: true };
    const run = scenario(declared, { revealOnEdge, fullscreen: true });
    assert.equal(run.view().anyHidden, true);
    run.edge.reveal("header");
    run.edge.reveal("sidebar");
    assert.equal(run.view().anyHidden, false, `keyboard reveal, revealOnEdge ${revealOnEdge}`);
    // With nobody on it, the reveal times out again.
    run.clock.tick(5000);
    assert.equal(run.view().anyHidden, true);
    // The escape hatch holds whatever the pointer does.
    assert.equal(chromeState({ declared, restored: true, fullscreen: true, frameless: true }).anyHidden, false);
  }
});
