import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// shells/default has no package.json: load the browser module as an ES module through a data: URL.
const source = readFileSync(new URL("../shells/default/autosave.js", import.meta.url), "utf8");
const { createAutosave } = await import(`data:text/javascript;base64,${Buffer.from(source).toString("base64")}`);

/** A clock the test moves by hand. */
function fakeClock() {
  let now = 0;
  let next = 1;
  const pending = new Map();
  return {
    setTimer(fn, delay) { const id = next++; pending.set(id, { at: now + delay, fn }); return id; },
    clearTimer(id) { pending.delete(id); },
    async tick(ms) {
      const end = now + ms;
      for (;;) {
        const due = [...pending.entries()].filter(([, timer]) => timer.at <= end).sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0];
        if (!due) break;
        pending.delete(due[0]);
        now = due[1].at;
        due[1].fn();
        await settle();
      }
      now = end;
    },
    get count() { return pending.size; },
  };
}
const settle = () => new Promise((resolve) => setImmediate(resolve));

function setup({ validate, save } = {}) {
  const clock = fakeClock();
  const saves = [];
  const states = [];
  const gates = [];
  const auto = createAutosave({
    setTimer: clock.setTimer, clearTimer: clock.clearTimer,
    save: save ?? ((value) => { saves.push(value); return Promise.resolve(); }),
    validate,
    onState: (event) => states.push(event.message ? `${event.state}:${event.message}` : event.state),
  });
  return { auto, clock, saves, states, gates };
}

test("an immediate change (toggle, select) saves right away", async () => {
  const { auto, saves, states } = setup();
  auto.change({ a: 1 }, 0);
  await auto.idle();
  assert.deepEqual(saves, [{ a: 1 }]);
  assert.deepEqual(states, ["saving", "saved"]);
});

test("text changes wait for the debounce and only the last value is saved", async () => {
  const { auto, clock, saves, states } = setup();
  auto.change({ n: "a" }, 400);
  await clock.tick(300);
  auto.change({ n: "ab" }, 400);
  await clock.tick(300);
  auto.change({ n: "abc" }, 400);
  await clock.tick(399);
  assert.deepEqual(saves, [], "nothing is saved while the user is still typing");
  assert.equal(auto.state, "typing");
  await clock.tick(1);
  await auto.idle();
  assert.deepEqual(saves, [{ n: "abc" }]);
  assert.equal(states.at(-1), "saved");
});

test("saves are serialized: one in flight, the latest change wins", async () => {
  const gates = [];
  const log = [];
  let active = 0;
  let overlap = 0;
  const save = (value) => new Promise((resolve) => {
    active += 1; overlap = Math.max(overlap, active); log.push(value.v);
    gates.push(() => { active -= 1; resolve(); });
  });
  const { auto } = setup({ save });
  auto.change({ v: 1 }, 0);
  await settle();
  auto.change({ v: 2 }, 0);
  auto.change({ v: 3 }, 0);
  await settle();
  assert.deepEqual(log, [1], "the second save waits for the first");
  gates.shift()();
  await settle();
  assert.deepEqual(log, [1, 3], "v2 was superseded by v3");
  gates.shift()();
  await auto.idle();
  assert.equal(overlap, 1);
  assert.equal(auto.state, "saved");
});

test("a value that fails validation is never saved and reports the first problem", async () => {
  const { auto, clock, saves, states } = setup({ validate: (value) => (value.ok ? null : "/name: name is required") });
  auto.change({ ok: false }, 800);
  await clock.tick(800);
  await auto.idle();
  assert.deepEqual(saves, []);
  assert.equal(states.at(-1), "invalid:/name: name is required");
  auto.change({ ok: true }, 0);
  await auto.idle();
  assert.deepEqual(saves, [{ ok: true }]);
  assert.equal(states.at(-1), "saved");
});

test("half-typed text shows typing, then invalid after the delay, and never saves", async () => {
  const { auto, clock, saves, states } = setup();
  auto.invalid("Not valid JSON", 800);
  assert.deepEqual(states, ["typing"]);
  await clock.tick(799);
  assert.deepEqual(states, ["typing"], "no red flash while the text is still being typed");
  await clock.tick(1);
  assert.deepEqual(states, ["typing", "invalid:Not valid JSON"]);
  assert.deepEqual(saves, []);
});

test("typing invalid text drops a pending valid save", async () => {
  const { auto, clock, saves } = setup();
  auto.change({ a: 1 }, 800);
  await clock.tick(400);
  auto.invalid("Not valid JSON", 800);
  await clock.tick(2000);
  assert.deepEqual(saves, [], "the text on screen is the invalid one, so the old value is not written");
});

test("flush saves a pending valid change now, and shows a pending problem now", async () => {
  const { auto, clock, saves, states } = setup();
  auto.change({ a: 1 }, 800);
  await auto.flush();
  assert.deepEqual(saves, [{ a: 1 }]);
  assert.equal(clock.count, 0, "the debounce timer is gone");
  auto.invalid("Not valid JSON", 800);
  await auto.flush();
  assert.equal(states.at(-1), "invalid:Not valid JSON");
  assert.deepEqual(saves, [{ a: 1 }]);
});

test("a value equal to what is stored is not written again, and a baseline starts clean", async () => {
  const { auto, saves } = setup();
  auto.baseline({ a: 1 });
  auto.change({ a: 1 }, 0);
  await auto.idle();
  assert.deepEqual(saves, [], "unchanged since it was loaded");
  auto.change({ a: 2 }, 0);
  await auto.idle();
  auto.change({ a: 2 }, 0);
  await auto.idle();
  assert.deepEqual(saves, [{ a: 2 }]);
});

test("a failing save reports the error and the next change tries again", async () => {
  let fail = true;
  const saves = [];
  const { auto, states } = setup({ save: async (value) => { if (fail) throw new Error("disk full"); saves.push(value); } });
  auto.change({ a: 1 }, 0);
  await auto.idle();
  assert.equal(states.at(-1), "error:disk full");
  fail = false;
  auto.change({ a: 1 }, 0);
  await auto.idle();
  assert.deepEqual(saves, [{ a: 1 }], "the failed value was not remembered as stored");
  assert.equal(states.at(-1), "saved");
});

test("cancel forgets pending work (another document was loaded)", async () => {
  const { auto, clock, saves } = setup();
  auto.change({ a: 1 }, 400);
  auto.cancel();
  await clock.tick(1000);
  assert.deepEqual(saves, []);
  assert.equal(auto.pending, false);
});
