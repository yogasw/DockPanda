import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const load = (name) => import(`data:text/javascript;base64,${Buffer.from(readFileSync(new URL(`../shells/default/${name}`, import.meta.url), "utf8")).toString("base64")}`);
const { scopeAsks, scopeSummary } = await load("scopes.js");

test("a known scope reads as a plain sentence", () => {
  assert.deepEqual(scopeAsks(["apps.launch"]), ["Start the apps installed on this computer"]);
  assert.equal(scopeSummary(["apps.launch"]), "Can start installed apps");
});

test("no scopes means no extra lines", () => {
  assert.deepEqual(scopeAsks([]), []);
  assert.deepEqual(scopeAsks(undefined), []);
  assert.equal(scopeSummary([]), "");
  assert.equal(scopeSummary(undefined), "");
});

test("an unknown scope is still shown, never hidden", () => {
  assert.deepEqual(scopeAsks(["future.thing"]), ["Use the future.thing permission"]);
  assert.equal(scopeSummary(["apps.launch", "future.thing"]), "Can start installed apps, future.thing");
});
