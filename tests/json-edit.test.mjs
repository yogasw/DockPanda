import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("../shells/default/json-edit.js", import.meta.url), "utf8");
const edit = await import(`data:text/javascript;base64,${Buffer.from(source).toString("base64")}`);

/** Applies an edit to `text` (a "|" marks the caret, "[" and "]" would clash with JSON so a selection is given as numbers). */
const apply = (text, result) => (result ? text.slice(0, result.from) + result.insert + text.slice(result.to) : text);
/** Runs `helper` with the caret at the "|" in `input`; returns the text with "|" at the new caret. */
function run(helper, input, ...rest) {
  const at = input.indexOf("|");
  const text = input.replace("|", "");
  const result = helper(text, at, at, ...rest);
  if (!result) return null;
  const out = apply(text, result);
  return out.slice(0, result.start) + "|" + out.slice(result.start);
}

test("Enter keeps the indentation of the current line", () => {
  assert.equal(run(edit.enter, '{\n  "a": 1,|\n}'), '{\n  "a": 1,\n  |\n}');
  assert.equal(run(edit.enter, '{\n    "a": 1|'), '{\n    "a": 1\n    |');
  assert.equal(run(edit.enter, 'x|'), 'x\n|');
});

test("Enter adds one level after { or [ and splits {|} onto three lines", () => {
  assert.equal(run(edit.enter, '{|'), '{\n  |');
  assert.equal(run(edit.enter, '{\n  "a": [|'), '{\n  "a": [\n    |');
  assert.equal(run(edit.enter, '{|}'), '{\n  |\n}');
  assert.equal(run(edit.enter, '{\n  "list": [|]\n}'), '{\n  "list": [\n    |\n  ]\n}');
  assert.equal(run(edit.enter, '{\n  "s": "{|"\n}'), '{\n  "s": "{\n  |"\n}', "a brace inside a string is not a block");
});

test("Tab inserts spaces to the next stop; Shift+Tab with nothing to remove is left to the browser", () => {
  assert.equal(run(edit.tab, '|x'), '  |x');
  assert.equal(run(edit.tab, ' |x'), '  |x');
  assert.equal(run(edit.tab, 'x|', true), null);
  assert.equal(run(edit.tab, '  x|', true), 'x|');
  assert.equal(run(edit.tab, '    x|', true), '  x|');
});

test("Tab and Shift+Tab indent and outdent every line of a selection and keep it selected", () => {
  const text = "a\nb\nc";
  let result = edit.tab(text, 0, 5);
  assert.equal(apply(text, result), "  a\n  b\n  c");
  assert.deepEqual([result.start, result.end], [2, 11]);
  const indented = "  a\n  b\n  c";
  result = edit.tab(indented, 2, 11, true);
  assert.equal(apply(indented, result), text);
  assert.deepEqual([result.start, result.end], [0, 5]);
  result = edit.tab("a\n\nb", 0, 4);
  assert.equal(apply("a\n\nb", result), "  a\n\n  b", "blank lines stay blank");
  // A selection that ends right after a newline does not indent the following line.
  result = edit.tab("a\nb", 0, 2);
  assert.equal(apply("a\nb", result), "  a\nb");
});

test("typing { [ and \" closes them", () => {
  assert.equal(run(edit.typeChar, '|', '{'), '{|}');
  assert.equal(run(edit.typeChar, '{"a": |', '['), '{"a": [|]');
  assert.equal(run(edit.typeChar, '{|}', '"'), '{"|"}');
  assert.equal(run(edit.typeChar, '{"a":|}', '"'), '{"a":"|"}');
  assert.equal(run(edit.typeChar, 'x|y', '{'), null, "not before a word character");
  assert.equal(run(edit.typeChar, '{"ab|', '"'), null, "this quote closes the string");
  assert.equal(run(edit.typeChar, '{"a|b"}', '{'), null, "no pairs inside a string");
  assert.equal(run(edit.typeChar, 'ab|', '"'), null, "a quote after a word is not an opener");
  assert.equal(run(edit.typeChar, '{"a|', 'x'), null);
});

test("typing the closing character overwrites the one already there", () => {
  assert.equal(run(edit.typeChar, '{"a|"}', '"'), '{"a"|}');
  assert.equal(run(edit.typeChar, '{"a": [1|]}', ']'), '{"a": [1]|}');
  assert.equal(run(edit.typeChar, '{|}', '}'), '{}|');
  assert.equal(run(edit.typeChar, '{|', '}'), null, "nothing to step over");
});

test("typing a bracket or quote over a selection wraps it", () => {
  const result = edit.typeChar("abc", 0, 3, '"');
  assert.equal(apply("abc", result), '"abc"');
  assert.deepEqual([result.start, result.end], [1, 4]);
  assert.equal(edit.typeChar("abc", 0, 3, "}"), null);
});

test("Backspace between an empty pair removes both", () => {
  assert.equal(run(edit.backspace, '{|}'), '|');
  assert.equal(run(edit.backspace, '{"a": [|]}'), '{"a": |}');
  assert.equal(run(edit.backspace, '{"|"}'), '{|}');
  assert.equal(run(edit.backspace, '{"a|"}'), null);
  assert.equal(run(edit.backspace, '|{}'), null);
  assert.equal(edit.backspace("{}", 0, 2), null, "a selection deletes as usual");
});

test("format rewrites with two spaces and keeps the caret among the same characters", () => {
  const out = edit.format('{"a":1,"b":{"c":[1,2]}}', 8);
  assert.equal(out.ok, true);
  assert.equal(out.text, '{\n  "a": 1,\n  "b": {\n    "c": [\n      1,\n      2\n    ]\n  }\n}');
  assert.equal(out.text.slice(0, out.caret).replace(/\s/g, ""), '{"a":1,"b"'.slice(0, 8).replace(/\s/g, ""));
  assert.equal(edit.format("{ nope", 0).ok, false);
  assert.match(edit.format("{ nope", 0).error, /JSON/);
  assert.equal(edit.format("  ", 0).ok, false);
  assert.equal(edit.format('{\n"a":1\n}').text, '{\n  "a": 1\n}');
});

test("key position: inside a key string, inside a value string, after a colon", () => {
  assert.equal(edit.keyPosition('{"', 2), "key");
  assert.equal(edit.keyPosition('{""}', 2), "key");
  assert.equal(edit.keyPosition('{"a": 1, "', 10), "key");
  assert.equal(edit.keyPosition('{"a": "', 7), "value-string");
  assert.equal(edit.keyPosition('{"a":', 5), "after-colon");
  assert.equal(edit.keyPosition('{"a": ', 6), "after-colon");
  assert.equal(edit.keyPosition('{"a": ["', 8), "value-string");
  assert.equal(edit.keyPosition('{', 1), null);
  assert.equal(edit.keyPosition('', 0), null);
  assert.equal(edit.keyPosition('{"a": 1', 7), null);
});

test("the list opens by itself for a quote in key or value position and after a colon", () => {
  assert.equal(edit.opensCompletion('{""}', 2, '"'), true);
  assert.equal(edit.opensCompletion('{"a":""}', 6, '"'), true);
  assert.equal(edit.opensCompletion('{"a":', 5, ":"), true);
  assert.equal(edit.opensCompletion('{"a":', 5, '"'), false);
  assert.equal(edit.opensCompletion('{"a', 3, "a"), false);
  assert.equal(edit.opensCompletion('{"a:b', 5, ":"), false, "a colon inside a string is just text");
});

test("an unknown key reads '<path>: not a manifest field'", () => {
  assert.equal(edit.problemText({ pointer: "/display/sidebar", message: "unknown field" }), "/display/sidebar: not a manifest field");
  assert.equal(edit.problemText({ pointer: "/dimWhenIdle", message: "unknown key, kept as it is" }), "/dimWhenIdle: not a manifest field");
  assert.equal(edit.problemText({ pointer: "/shortcuts/0/action", message: "unknown action" }), "/shortcuts/0/action: unknown action");
  assert.equal(edit.problemText({ pointer: "", message: "a manifest must be a JSON object" }), "a manifest must be a JSON object");
});
