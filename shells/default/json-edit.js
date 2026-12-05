// Editing helpers for the manifest's JSON view. Pure functions over (text, selection), no DOM,
// so they are unit tested with `node --test`. An edit is `{ from, to, insert, start, end }`:
// replace text[from, to) with `insert`, then select [start, end). A helper returns null when the
// browser's own behaviour is the right one.

/**
 * Scans `text` up to `end` and reports every object key it passes (path, offsets) and the
 * open containers at `end`. Tolerant of half-typed JSON.
 */
export function scan(text, end = text.length) {
  const stack = [];
  const keys = [];
  let open = null; // a string that is still open at `end`
  const pathOf = (depth) => stack.slice(0, depth).map((level) => (level.type === "object" ? level.key : level.index));
  let i = 0;
  while (i < end) {
    const c = text[i];
    if (c === '"') {
      let j = i + 1;
      let value = "";
      while (j < text.length && text[j] !== '"' && text[j] !== "\n") { if (text[j] === "\\") { value += text[j + 1] ?? ""; j += 2; } else { value += text[j]; j += 1; } }
      const closed = text[j] === '"';
      if (j >= end || !closed) { open = { start: i, text: text.slice(i + 1, Math.min(end, j)), closed, closeAt: closed ? j : -1 }; break; }
      const top = stack[stack.length - 1];
      if (top && top.type === "object" && top.expect === "key") {
        top.key = value;
        top.expect = "colon";
        keys.push({ path: [...pathOf(stack.length - 1), value].map(String), start: i, end: j + 1 });
      } else if (top) top.expect = "comma";
      i = j + 1;
      continue;
    }
    if (c === "{") stack.push({ type: "object", key: null, expect: "key" });
    else if (c === "[") stack.push({ type: "array", index: 0 });
    else if (c === "}" || c === "]") { stack.pop(); const parent = stack[stack.length - 1]; if (parent && parent.type === "object") parent.expect = "comma"; }
    else if (c === ":") { const top = stack[stack.length - 1]; if (top && top.type === "object") top.expect = "value"; }
    else if (c === ",") { const top = stack[stack.length - 1]; if (top) { if (top.type === "object") { top.expect = "key"; top.key = null; } else top.index += 1; } }
    else if (!/\s/.test(c)) { const top = stack[stack.length - 1]; if (top && top.type === "object" && top.expect === "value") top.expect = "comma"; }
    i += 1;
  }
  return { stack, keys, open, pathOf };
}

const INDENT = "  ";
const PAIRS = { "{": "}", "[": "]", '"': '"' };
const lineStart = (text, at) => text.lastIndexOf("\n", at - 1) + 1;
const word = /[A-Za-z0-9_]/;

/** True when `at` sits inside a string of its own line (JSON strings never span lines). */
function inString(text, at) {
  let open = false;
  for (let i = lineStart(text, at); i < at; i += 1) {
    if (text[i] === "\\") i += 1;
    else if (text[i] === '"') open = !open;
  }
  return open;
}

/** Enter: keep the indentation, one level deeper after { or [, and split {|} over three lines. */
export function enter(text, start, end) {
  const begin = lineStart(text, start);
  const indent = /^[ \t]*/.exec(text.slice(begin, start))[0];
  const prev = text[start - 1];
  const next = text[end];
  if ((prev === "{" || prev === "[") && !inString(text, start)) {
    const deeper = indent + INDENT;
    if (next === PAIRS[prev]) { const caret = start + 1 + deeper.length; return { from: start, to: end, insert: `\n${deeper}\n${indent}`, start: caret, end: caret }; }
    const caret = start + 1 + deeper.length;
    return { from: start, to: end, insert: `\n${deeper}`, start: caret, end: caret };
  }
  const caret = start + 1 + indent.length;
  return { from: start, to: end, insert: `\n${indent}`, start: caret, end: caret };
}

/**
 * Tab / Shift+Tab. A caret alone gets two spaces (to the next stop); a selection, or Shift, indents or
 * outdents every line it touches. Shift+Tab on a line with nothing to remove returns null, so focus can move on.
 */
export function tab(text, start, end, shift = false) {
  if (!shift && start === end) {
    const column = start - lineStart(text, start);
    const insert = " ".repeat(INDENT.length - (column % INDENT.length));
    return { from: start, to: end, insert, start: start + insert.length, end: start + insert.length };
  }
  const last = end > start && text[end - 1] === "\n" ? end - 1 : end;
  const blockStart = lineStart(text, start);
  const stop = text.indexOf("\n", last);
  const blockEnd = stop === -1 ? text.length : stop;
  const lines = text.slice(blockStart, blockEnd).split("\n");
  let firstDelta = 0;
  let total = 0;
  const out = lines.map((line, index) => {
    let next = line;
    if (!shift) { if (line.trim() !== "") next = INDENT + line; }
    else { const cut = /^( {1,2}|\t)/.exec(line); if (cut) next = line.slice(cut[0].length); }
    const delta = next.length - line.length;
    if (index === 0) firstDelta = delta;
    total += delta;
    return next;
  });
  if (shift && total === 0) return null;
  const insert = out.join("\n");
  const newStart = Math.max(blockStart, start + (shift ? Math.max(firstDelta, blockStart - start) : firstDelta));
  const newEnd = Math.max(newStart, end + total);
  return { from: blockStart, to: blockEnd, insert, start: newStart, end: newEnd };
}

/** Typing a bracket or quote: close it, wrap a selection, or step over the closing character already there. */
export function typeChar(text, start, end, ch) {
  const closer = PAIRS[ch];
  if (start !== end) {
    if (!closer) return null;
    return { from: start, to: end, insert: ch + text.slice(start, end) + closer, start: start + 1, end: end + 1 };
  }
  if ((ch === "}" || ch === "]" || ch === '"') && text[start] === ch) return { from: start, to: start, insert: "", start: start + 1, end: start + 1 };
  if (!closer) return null;
  if (ch === '"') {
    if (inString(text, start)) return null; // this quote closes a string
    const prev = text[start - 1];
    if (prev !== undefined && (word.test(prev) || prev === "\\")) return null;
  } else if (inString(text, start)) return null;
  const next = text[start];
  if (next !== undefined && !/[\s,:\]}]/.test(next)) return null;
  return { from: start, to: start, insert: ch + closer, start: start + 1, end: start + 1 };
}

/** Backspace between an empty pair ({}, [], "") removes both characters. */
export function backspace(text, start, end) {
  if (start !== end || start === 0) return null;
  const pair = text[start - 1] + (text[start] ?? "");
  if (pair !== "{}" && pair !== "[]" && pair !== '""') return null;
  return { from: start - 1, to: start + 1, insert: "", start: start - 1, end: start - 1 };
}

/** Reformats the JSON with two spaces; the caret keeps its place among the non-blank characters. */
export function format(text, caret = 0) {
  if (text.trim() === "") return { ok: false, error: "Nothing to format" };
  let parsed;
  try { parsed = JSON.parse(text); } catch (error) { return { ok: false, error: error.message }; }
  const out = JSON.stringify(parsed, null, 2);
  const solid = text.slice(0, caret).replace(/\s/g, "").length;
  let at = 0;
  let seen = 0;
  while (at < out.length && seen < solid) { if (!/\s/.test(out[at])) seen += 1; at += 1; }
  return { ok: true, text: out, caret: at };
}

/**
 * Where the caret is, for opening the completion list on its own: "key" inside a key string, "value-string"
 * inside a value string, "after-colon" right after a colon, otherwise null.
 */
export function keyPosition(text, caret) {
  const state = scan(text, caret);
  const top = state.stack[state.stack.length - 1];
  if (!top) return null;
  if (state.open) {
    if (top.type === "object" && top.expect === "key") return "key";
    return top.type === "array" || top.expect === "value" ? "value-string" : null;
  }
  const before = text.slice(0, caret).trimEnd();
  if (top.type === "object" && top.expect === "value" && before.endsWith(":")) return "after-colon";
  return null;
}

/** Whether typing `typed` at `caret` should open the completion list by itself. */
export function opensCompletion(text, caret, typed) {
  const where = keyPosition(text, caret);
  return (typed === '"' && (where === "key" || where === "value-string")) || (typed === ":" && where === "after-colon");
}

/** One validator problem as a line of text; an unknown key reads "<path>: not a manifest field". */
export function problemText(problem) {
  const message = /^unknown (field|key)\b/.test(problem.message) ? "not a manifest field" : problem.message;
  return problem.pointer ? `${problem.pointer}: ${message}` : message;
}
