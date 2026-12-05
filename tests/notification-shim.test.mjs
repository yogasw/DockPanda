import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const script = readFileSync(new URL("../crates/dockpanda-api/src/notification-shim.js", import.meta.url), "utf8");

function pageWith(Notification) {
  const opened = [];
  const window = { Notification, open: (...args) => { opened.push(args); return null; } };
  window.window = window;
  const context = vm.createContext({ window, Proxy, Reflect, Object, Date, String, encodeURIComponent });
  return { window, opened, run: () => vm.runInContext(script, context) };
}

class FakeNotification {
  static permission = "granted";
  static requestPermission() { return Promise.resolve("granted"); }
  constructor(title, options) { this.title = title; this.options = options; }
}

test("the page still gets its own Notification and the report goes through window.open", () => {
  const page = pageWith(FakeNotification);
  page.run();
  const shown = new page.window.Notification("New DM", { body: "Hi there" });
  assert.equal(shown.title, "New DM");
  assert.equal(shown.options.body, "Hi there");
  assert.ok(shown instanceof FakeNotification);
  assert.equal(page.window.Notification.permission, "granted");
  assert.equal(page.opened.length, 1);
  const [url, target, features] = page.opened[0];
  assert.equal(url, "dockpanda-notification:?title=New%20DM&body=Hi%20there");
  assert.equal(target, "_blank");
  assert.equal(features, "noopener");
});

test("a page that overrides window.open later cannot see or break the report", () => {
  const page = pageWith(FakeNotification);
  page.run();
  const original = page.opened;
  page.window.open = () => { throw new Error("page override"); };
  new page.window.Notification("x");
  assert.equal(original.length, 1);
});

test("reports are limited and long text is cut", () => {
  const page = pageWith(FakeNotification);
  page.run();
  for (let i = 0; i < 30; i++) new page.window.Notification("n" + i, { body: "b".repeat(1000) });
  assert.equal(page.opened.length, 20);
  assert.ok(page.opened[0][0].length < 600);
});

test("a failing report never breaks the page, and the shim installs once", () => {
  const page = pageWith(FakeNotification);
  page.window.open = () => { throw new Error("blocked"); };
  page.run();
  const wrapped = page.window.Notification;
  assert.equal(new wrapped("ok").title, "ok");
  page.run();
  assert.equal(page.window.Notification, wrapped);
});

test("nothing happens when the page has no Notification", () => {
  const page = pageWith(undefined);
  page.run();
  assert.equal(page.window.Notification, undefined);
});
