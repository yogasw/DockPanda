import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const script = readFileSync(new URL("../crates/dockpanda-api/src/offline-report.js", import.meta.url), "utf8");

function page({ protocol = "https:", top = true, entries = [], nodes = [], readyState = "complete" } = {}) {
  const opened = [];
  const timers = [];
  const listeners = {};
  const window = {
    open: (...args) => { opened.push(args); return null; },
    addEventListener: (name, fn) => { listeners[name] = fn; },
  };
  window.top = top ? window : {};
  const context = vm.createContext({
    window,
    location: { protocol },
    document: { readyState, querySelectorAll: () => nodes },
    performance: { getEntriesByType: () => entries },
    setTimeout: (fn) => timers.push(fn),
    Object, JSON, encodeURIComponent,
  });
  return { window, opened, timers, listeners, run: () => vm.runInContext(script, context) };
}

const reported = (call) => JSON.parse(new URL(call[0]).searchParams.get("urls"));

test("a loaded page reports its static files once, never its API calls", () => {
  const p = page({
    entries: [
      { name: "https://a.example.com/app.js", initiatorType: "script" },
      { name: "https://a.example.com/app.js", initiatorType: "script" },
      { name: "https://a.example.com/api/me", initiatorType: "fetch" },
      { name: "https://a.example.com/old", initiatorType: "xmlhttprequest" },
      { name: "https://a.example.com/font.woff2", initiatorType: "css" },
    ],
    nodes: [{ src: "https://a.example.com/logo.png" }, { href: "https://a.example.com/site.css" }],
  });
  p.run();
  assert.equal(p.timers.length, 1, "it waits a moment after load");
  p.timers[0]();
  assert.equal(p.opened.length, 1);
  assert.match(p.opened[0][0], /^dockpanda-offline:\?urls=/);
  assert.deepEqual(reported(p.opened[0]), [
    "https://a.example.com/app.js",
    "https://a.example.com/font.woff2",
    "https://a.example.com/logo.png",
    "https://a.example.com/site.css",
  ]);
});

test("it waits for the load event, runs once, and stays out of frames and non-web pages", () => {
  const loading = page({ readyState: "loading", entries: [{ name: "https://a.example.com/x.js", initiatorType: "script" }] });
  loading.run();
  assert.equal(loading.timers.length, 0);
  assert.equal(typeof loading.listeners.load, "function");
  loading.listeners.load();
  assert.equal(loading.timers.length, 1);

  const twice = page();
  twice.run(); twice.run();
  assert.equal(twice.timers.length, 1, "a second injection does nothing");

  for (const options of [{ top: false }, { protocol: "file:" }, { protocol: "dpcache:" }]) {
    const p = page(options);
    p.run();
    assert.equal(p.timers.length, 0, JSON.stringify(options));
  }
});

test("a page with nothing to report sends nothing", () => {
  const p = page();
  p.run();
  p.timers[0]();
  assert.equal(p.opened.length, 0);
});

test("it caps the list and drops very long URLs", () => {
  const entries = Array.from({ length: 400 }, (_, n) => ({ name: `https://a.example.com/f${n}.js`, initiatorType: "script" }));
  entries.push({ name: `https://a.example.com/${"x".repeat(2000)}`, initiatorType: "script" });
  const p = page({ entries });
  p.run();
  p.timers[0]();
  const urls = reported(p.opened[0]);
  assert.equal(urls.length, 150);
  assert.ok(urls.every((u) => u.length <= 1500));
});
