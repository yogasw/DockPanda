import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { DockPandaClient } from "../src/index.js";

// Replays contracts/fixtures/*.json (the Rust API test replays the same files).
// For each step the SDK must send exactly `request` and turn `response` into the
// same status, error code and body.
const dir = new URL("../../contracts/fixtures/", import.meta.url);
// The bridge's operation table (a Rust test keeps it equal to the host's), used here to
// turn an SDK call back into the HTTP-shaped request the fixture describes.
const OPERATIONS = JSON.parse(readFileSync(new URL("../../contracts/bridge-operations.json", import.meta.url), "utf8"));
const files = readdirSync(dir).filter(name => name.endsWith(".json")).sort();
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function fill(value, vars) {
  if (typeof value === "string") return Object.entries(vars).reduce((text, [name, replacement]) => text.replaceAll(`\${${name}}`, replacement), value);
  if (Array.isArray(value)) return value.map(item => fill(item, vars));
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, fill(item, vars)]));
  return value;
}

// What a server would send for each matcher.
const SAMPLES = { $uuid: "7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10", $string: "sample text", $any: "sample" };
function materialise(value) {
  if (typeof value === "string") return SAMPLES[value] ?? value;
  if (Array.isArray(value)) return value.map(materialise);
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, materialise(item)]));
  return value;
}

function matches(expected, actual, path = "body") {
  if (expected === "$any") return;
  if (expected === "$uuid") return assert.match(String(actual), UUID, `${path} is not a UUID`);
  if (expected === "$string") return assert.ok(typeof actual === "string" && actual.length > 0, `${path} is not a non-empty string`);
  if (Array.isArray(expected)) {
    assert.ok(Array.isArray(actual) && actual.length === expected.length, `${path}: array length`);
    return expected.forEach((item, index) => matches(item, actual[index], `${path}[${index}]`));
  }
  if (expected && typeof expected === "object") {
    assert.ok(actual && typeof actual === "object", `${path}: expected an object`);
    assert.deepEqual(Object.keys(actual).sort(), Object.keys(expected).sort(), `${path}: keys`);
    return Object.keys(expected).forEach(key => matches(expected[key], actual[key], `${path}.${key}`));
  }
  assert.equal(actual, expected, path);
}

assert.ok(files.length >= 6, "expected the contract fixtures");

for (const file of files) {
  test(`fixture ${file} matches the SDK`, async () => {
    const scenario = JSON.parse(readFileSync(new URL(file, dir), "utf8"));
    const vars = {};
    for (const [index, step] of scenario.steps.entries()) {
      const label = `${file} step ${index}`;
      const request = fill(step.request, vars);
      let sent;
      const client = new DockPandaClient({
        bridge: {
          async call(op, args = {}) {
            const operation = OPERATIONS.find(candidate => candidate.name === op);
            assert.ok(operation, `${label}: unknown operation ${op}`);
            const path = operation.path.replace(/\{(\w+)\}/g, (_, key) => encodeURIComponent(args.path?.[key]));
            sent = { method: operation.method, path, body: args.body };
            if (step.response.status >= 400) {
              const { code, message, details } = materialise(step.response.body).error;
              throw Object.assign(new Error(message), { code, status: step.response.status, ...(details ? { details } : {}) });
            }
            return step.response.status === 204 ? undefined : materialise(step.response.body);
          },
        },
      });
      const method = fill(step.sdk, vars);
      const target = method.call.split(".").slice(0, -1).reduce((object, key) => object[key], client);
      const name = method.call.split(".").at(-1);
      const outcome = await target[name](...method.args).then(value => ({ value }), error => ({ error }));

      assert.ok(sent, `${label}: no bridge call (${outcome.error?.message})`);
      assert.equal(sent.path, request.path, `${label}: path`);
      assert.equal(sent.method, request.method, `${label}: method`);
      // A bridge call without a body sends `{}` for PUT and PATCH, like the HTTP client did.
      assert.deepEqual(sent.body, request.body, `${label}: request body`);

      if (step.response.status >= 400) {
        const expected = step.response.body.error;
        assert.ok(outcome.error, `${label}: expected an error`);
        assert.equal(outcome.error.status, step.response.status, `${label}: status`);
        assert.equal(outcome.error.code, expected.code, `${label}: code`);
        matches(expected.message, outcome.error.message, `${label}.message`);
        if (expected.details) matches(expected.details, outcome.error.details, `${label}.details`);
      } else {
        assert.ifError(outcome.error);
        matches(step.response.body, outcome.value, `${label}.body`);
      }
      for (const [captured, field] of Object.entries(step.capture ?? {})) vars[captured] = outcome.value[field];
    }
  });
}
