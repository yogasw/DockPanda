// The manifest editor: a generated form and a JSON textarea with schema-driven
// autocomplete, hover descriptions and inline errors. Everything is read from the JSON
// Schema (contracts/manifest.schema.json), so a new field needs no code here.
// No dependency: a small tokenizer finds where the caret is in the JSON text.
import { renderForm } from "./schema-form.js";

/* ---------- JSON position helpers (pure, tested in Playwright through the editor) ---------- */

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

/** The schema node at a path of keys and array indexes, or null. */
export function schemaAt(schema, path) {
  let node = schema;
  for (const step of path) {
    if (!node) return null;
    if (/^\d+$/.test(String(step)) && node.items) node = node.items;
    else node = node.properties ? node.properties[step] : null;
  }
  return node || null;
}

function wordBefore(text, caret) {
  let start = caret;
  while (start > 0 && /[A-Za-z0-9_.:-]/.test(text[start - 1])) start -= 1;
  return { start, text: text.slice(start, caret) };
}

/**
 * What can be typed at `caret`: `{ items, from, to }` where each item is
 * `{ label, detail, insert, kind }` and accepting one replaces text[from, to).
 */
export function suggest(schema, text, caret) {
  let state = scan(text, caret);
  const word = wordBefore(text, caret);
  // A bare word being typed is not a finished token yet: look at the text before it.
  if (!state.open && word.text) state = scan(text, word.start);
  const { stack, keys, open, pathOf } = state;
  const top = stack[stack.length - 1];
  if (!top) return null;
  const prefix = open ? open.text : word.text;
  const from = open ? open.start : caret - prefix.length;
  const to = open && open.closed ? open.closeAt + 1 : caret;
  const lower = prefix.toLowerCase();
  const match = (label) => !lower || label.toLowerCase().includes(lower);
  const containerPath = pathOf(stack.length - 1); // where the open container sits

  if (top.type === "object" && top.expect === "key") {
    const node = schemaAt(schema, containerPath);
    if (!node || !node.properties) return null;
    const used = new Set(keys.filter((key) => key.path.length === containerPath.length + 1 && containerPath.every((step, index) => String(step) === key.path[index])).map((key) => key.path[key.path.length - 1]));
    const colonFollows = /^\s*:/.test(text.slice(to));
    const items = Object.entries(node.properties)
      .filter(([key, child]) => !used.has(key) && child["x-widget"] !== "hidden" && match(key))
      .map(([key, child]) => ({ label: key, detail: [child.title, child.description].filter(Boolean).join(" — "), insert: colonFollows ? JSON.stringify(key) : `${JSON.stringify(key)}: `, kind: "key" }));
    return items.length ? { items, from, to } : null;
  }

  if ((top.type === "object" && top.expect === "value") || top.type === "array") {
    const node = schemaAt(schema, [...containerPath, top.type === "object" ? top.key : top.index]);
    if (!node) return null;
    let values = [];
    if (Array.isArray(node.enum)) values = node.enum.map((value) => ({ value, detail: node.title || "" }));
    else if (node.type === "boolean") values = [true, false].map((value) => ({ value, detail: value === (node.default === true) ? "default" : "" }));
    else if (Array.isArray(node.examples) && node.type === "string") values = node.examples.map((value) => ({ value, detail: "" }));
    else if (node.const !== undefined) values = [{ value: node.const, detail: "" }];
    const items = values.filter(({ value }) => match(String(value))).map(({ value, detail }) => ({ label: String(value), detail: detail || node.title || "", insert: JSON.stringify(value), kind: "value" }));
    return items.length ? { items, from, to } : null;
  }
  return null;
}

/** The description of the key under `offset`, for the hover hint. */
export function hoverInfo(schema, text, offset) {
  const { keys } = scan(text, text.length);
  const hit = keys.find((key) => offset >= key.start && offset <= key.end);
  if (!hit) return null;
  const node = schemaAt(schema, hit.path);
  if (!node) return null;
  const options = Array.isArray(node.enum) ? ` Values: ${node.enum.join(", ")}.` : "";
  return { path: hit.path.join("."), text: `${node.title ? `${node.title}: ` : ""}${node.description || ""}${options}`.trim() };
}

const escapePointer = (token) => String(token).replace(/~/g, "~0").replace(/\//g, "~1");
/** The 0-based line a JSON pointer points at (the longest known prefix; 0 for the whole document). */
export function lineOfPointer(text, pointer) {
  const { keys } = scan(text, text.length);
  const byPointer = new Map(keys.map((key) => [`/${key.path.map(escapePointer).join("/")}`, key.start]));
  let at = pointer;
  while (at && !byPointer.has(at)) at = at.slice(0, at.lastIndexOf("/"));
  const offset = at ? byPointer.get(at) : 0;
  return text.slice(0, offset).split("\n").length - 1;
}

/* ---------- the editor ---------- */

function make(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === false) continue;
    if (key === "text") node.textContent = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2).toLowerCase(), value);
    else node.setAttribute(key, value === true ? "" : value);
  }
  node.append(...children);
  return node;
}

/**
 * Builds the editor into `mount`. Options: `schema`, `validate(manifest)` (resolves with the
 * host's report), `jsonId` and `statusId` for the textarea and the status line, `onChange(value)`.
 * Returns `{ setValue, getValue, getText, check, showTab, textarea, status }`.
 */
export function createManifestEditor(mount, { schema, validate, jsonId, statusId, prefix = "me", onChange = () => {}, formOpen = true }) {
  let value = {};
  let seq = 0;
  const tabs = make("div", { class: "seg me-tabs", role: "tablist", "aria-label": "Manifest view" },
    make("button", { class: "seg-btn me-tab", type: "button", role: "tab", "data-tab": "form", "aria-selected": "true", text: "Form", onClick: () => showTab("form") }),
    make("button", { class: "seg-btn me-tab", type: "button", role: "tab", "data-tab": "json", "aria-selected": "false", text: "JSON", onClick: () => showTab("json") }));
  const formBox = make("div", { class: "me-form" });
  const textarea = make("textarea", { id: jsonId, class: "code me-text", rows: 14, spellcheck: "false", autocomplete: "off", autocapitalize: "off", wrap: "off", "aria-describedby": statusId, "aria-autocomplete": "list" });
  const gutter = make("div", { class: "me-gutter", "aria-hidden": "true" });
  const popup = make("ul", { class: "me-pop", role: "listbox", hidden: true, id: `${jsonId}-pop` });
  const hint = make("p", { class: "me-hint", id: `${jsonId}-hint` });
  const code = make("div", { class: "me-code", hidden: true }, make("div", { class: "me-frame" }, gutter, textarea, popup), hint);
  const status = make("p", { class: "form-status manifest-status", id: statusId, role: "status", "aria-live": "polite" });
  mount.replaceChildren(tabs, formBox, code, status);
  const form = renderForm(formBox, schema, value, (next) => { value = next; writeText(); changed(); }, `sf-${prefix}`);

  function showTab(name) {
    for (const tab of tabs.querySelectorAll(".me-tab")) tab.setAttribute("aria-selected", String(tab.dataset.tab === name));
    formBox.hidden = name !== "form";
    code.hidden = name !== "json";
    if (name === "json") textarea.focus();
  }
  showTab(formOpen ? "form" : "json");
  if (!formOpen) textarea.blur();

  const pretty = () => JSON.stringify(value, null, 2);
  function writeText() { textarea.value = pretty(); markLines([]); }
  function setStatus(text, error = false, ok = false) { status.textContent = text; status.classList.toggle("is-error", error); status.classList.toggle("is-ok", ok); }

  /** Red markers in the gutter at the lines the validator pointed at. */
  function markLines(problems) {
    gutter.replaceChildren();
    const lines = new Map();
    for (const problem of problems) { const line = lineOfPointer(textarea.value, problem.pointer); lines.set(line, [...(lines.get(line) || []), `${problem.pointer || "/"}: ${problem.message}`]); }
    for (const [line, messages] of lines) gutter.append(make("span", { class: "me-mark", "data-line": String(line), style: `top:${line}lh`, title: messages.join("\n"), text: "●" }));
    syncGutter();
  }
  function syncGutter() { gutter.style.transform = `translateY(${-textarea.scrollTop}px)`; }
  textarea.addEventListener("scroll", syncGutter);

  let timer = 0;
  function changed() { onChange(structuredClone(value)); clearTimeout(timer); timer = setTimeout(() => void check(), 250); }

  /** Validates through the host and shows the result. Resolves with `{ value, report }` or null. */
  async function check() {
    let parsed;
    try { parsed = JSON.parse(textarea.value || "{}"); } catch (error) { markLines([]); setStatus(`Not valid JSON: ${error.message}`, true); return null; }
    const mine = ++seq;
    let report;
    try { report = await validate(parsed); } catch (error) { setStatus(String(error && error.message ? error.message : error), true); return null; }
    if (mine !== seq) return null;
    markLines(report.valid ? [] : report.errors);
    if (report.valid) setStatus(report.warnings.length ? `Valid.\n${report.warnings.map((w) => `${w.pointer}: ${w.message}`).join("\n")}` : "Valid.", false, true);
    else setStatus(report.errors.slice(0, 3).map((p) => (p.pointer ? `${p.pointer}: ${p.message}` : p.message)).concat(report.errors.length > 3 ? [`and ${report.errors.length - 3} more`] : []).join("\n"), true);
    return report.valid ? { value: parsed, report } : null;
  }

  /* typing in the JSON view */
  textarea.addEventListener("input", (event) => {
    let parsed;
    try { parsed = JSON.parse(textarea.value); } catch { parsed = undefined; }
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) { value = parsed; form.update(value); onChange(structuredClone(value)); }
    clearTimeout(timer); timer = setTimeout(() => void check(), 250);
    if (event.inputType === "insertText" && event.data === '"') openPopup(); else if (!popup.hidden) openPopup();
  });

  /* autocomplete popup */
  let current = null;
  let active = 0;
  function closePopup() { popup.hidden = true; current = null; textarea.removeAttribute("aria-activedescendant"); }
  function caretCoords() {
    const style = getComputedStyle(textarea);
    const lineHeight = parseFloat(style.lineHeight) || 18;
    const before = textarea.value.slice(0, textarea.selectionStart).split("\n");
    return { top: (before.length) * lineHeight - textarea.scrollTop + parseFloat(style.paddingTop), left: Math.min(before[before.length - 1].length * 7.8 - textarea.scrollLeft + parseFloat(style.paddingLeft), textarea.clientWidth - 160) };
  }
  function openPopup() {
    current = suggest(schema, textarea.value, textarea.selectionStart);
    if (!current) { closePopup(); return; }
    active = 0;
    popup.replaceChildren(...current.items.map((item, index) => make("li", { role: "option", id: `${jsonId}-opt-${index}`, class: "me-opt", "data-kind": item.kind, "aria-selected": String(index === 0), onMousedown: (event) => { event.preventDefault(); accept(index); } }, make("strong", { text: item.label }), item.detail ? make("small", { text: item.detail }) : "")));
    const where = caretCoords();
    popup.style.top = `${Math.max(0, where.top)}px`;
    popup.style.left = `${Math.max(0, where.left)}px`;
    popup.hidden = false;
    textarea.setAttribute("aria-activedescendant", `${jsonId}-opt-0`);
  }
  function highlight(next) {
    const options = [...popup.querySelectorAll(".me-opt")];
    active = (next + options.length) % options.length;
    options.forEach((option, index) => option.setAttribute("aria-selected", String(index === active)));
    options[active].scrollIntoView({ block: "nearest" });
    textarea.setAttribute("aria-activedescendant", options[active].id);
  }
  function accept(index) {
    if (!current) return;
    const item = current.items[index];
    const text = textarea.value;
    textarea.value = text.slice(0, current.from) + item.insert + text.slice(current.to);
    const caret = current.from + item.insert.length;
    textarea.setSelectionRange(caret, caret);
    closePopup();
    textarea.dispatchEvent(new Event("input", { bubbles: true }));
    // After a key, offer its values straight away.
    if (item.kind === "key") openPopup();
  }
  textarea.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && event.code === "Space") { event.preventDefault(); openPopup(); return; }
    if (popup.hidden) return;
    if (event.key === "ArrowDown") { event.preventDefault(); highlight(active + 1); }
    else if (event.key === "ArrowUp") { event.preventDefault(); highlight(active - 1); }
    else if (event.key === "Tab" || event.key === "Enter") { event.preventDefault(); accept(active); }
    else if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); closePopup(); }
  });
  textarea.addEventListener("blur", () => setTimeout(closePopup, 120));

  /* hover and caret descriptions */
  function describeAt(offset) {
    const info = hoverInfo(schema, textarea.value, offset);
    hint.textContent = info ? `${info.path}: ${info.text}` : "";
    return info;
  }
  textarea.addEventListener("mousemove", (event) => {
    const style = getComputedStyle(textarea);
    const lineHeight = parseFloat(style.lineHeight) || 18;
    const rect = textarea.getBoundingClientRect();
    const line = Math.floor((event.clientY - rect.top - parseFloat(style.paddingTop) + textarea.scrollTop) / lineHeight);
    const col = Math.max(0, Math.floor((event.clientX - rect.left - parseFloat(style.paddingLeft) + textarea.scrollLeft) / 7.8));
    const lines = textarea.value.split("\n");
    if (line < 0 || line >= lines.length) { textarea.removeAttribute("title"); return; }
    const offset = lines.slice(0, line).reduce((sum, row) => sum + row.length + 1, 0) + Math.min(col, lines[line].length);
    const info = describeAt(offset);
    if (info) textarea.setAttribute("title", info.text); else textarea.removeAttribute("title");
  });
  textarea.addEventListener("keyup", () => describeAt(textarea.selectionStart));
  textarea.addEventListener("click", () => describeAt(textarea.selectionStart));

  return {
    textarea, status, showTab, check,
    getValue: () => structuredClone(value),
    getText: () => textarea.value,
    setValue(next) { value = structuredClone(next ?? {}); form.update(value); textarea.value = pretty(); markLines([]); clearTimeout(timer); timer = setTimeout(() => void check(), 250); },
    clear() { value = {}; form.update(value); textarea.value = ""; setStatus(""); markLines([]); },
  };
}
