// The manifest editor: a generated form and a JSON textarea with schema-driven
// autocomplete, hover descriptions and inline errors. Everything is read from the JSON
// Schema (contracts/manifest.schema.json), so a new field needs no code here.
// No dependency: a small tokenizer finds where the caret is in the JSON text.
import { renderForm } from "./schema-form.js";
import { scan, enter, tab, typeChar, backspace, format, opensCompletion, problemText } from "./json-edit.js";
import { createAutosave } from "./autosave.js";

/* ---------- JSON position helpers (pure, tested in Playwright through the editor) ---------- */

export { scan } from "./json-edit.js";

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
  while (start < caret && text[start] === ":") start += 1; // a colon is punctuation, not part of the value typed after it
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
 * With `autosave(value)` the editor saves by itself: toggles and selects at once, text fields 400 ms
 * after the last keystroke, the JSON view 800 ms after the last keystroke and only while the text is
 * valid; the status line reads Saved / Saving… / Typing… / Invalid: …
 * Returns `{ setValue, getValue, getText, check, flush, showTab, textarea, status }`.
 */
export function createManifestEditor(mount, { schema, validate, jsonId, statusId, prefix = "me", onChange = () => {}, formOpen = true, autosave = null }) {
  let value = {};
  let seq = 0;
  let lastReport = null;
  const tabs = make("div", { class: "seg me-tabs", role: "tablist", "aria-label": "Manifest view" },
    make("button", { class: "seg-btn me-tab", type: "button", role: "tab", "data-tab": "form", "aria-selected": "true", text: "Form", onClick: () => showTab("form") }),
    make("button", { class: "seg-btn me-tab", type: "button", role: "tab", "data-tab": "json", "aria-selected": "false", text: "JSON", onClick: () => showTab("json") }));
  const formBox = make("div", { class: "me-form" });
  const textarea = make("textarea", { id: jsonId, class: "code me-text", rows: 14, spellcheck: "false", autocomplete: "off", autocapitalize: "off", wrap: "off", "aria-describedby": statusId, "aria-autocomplete": "list" });
  const gutter = make("div", { class: "me-gutter", "aria-hidden": "true" });
  const popup = make("ul", { class: "me-pop", role: "listbox", hidden: true, id: `${jsonId}-pop` });
  const hint = make("p", { class: "me-hint", id: `${jsonId}-hint` });
  const formatButton = make("button", { class: "btn btn-quiet me-format", type: "button", id: `${jsonId}-format`, title: "Reformat the JSON with 2 spaces (Ctrl+Shift+F)", text: "Format", onClick: () => formatText() });
  const tools = make("div", { class: "me-tools" }, hint, formatButton);
  const code = make("div", { class: "me-code", hidden: true }, make("div", { class: "me-frame" }, gutter, textarea, popup), tools);
  const status = make("p", { class: "form-status manifest-status", id: statusId, role: "status", "aria-live": "polite" });
  mount.replaceChildren(tabs, formBox, code, status);
  const form = renderForm(formBox, schema, value, (next, meta) => { value = next; writeText(); changed(Boolean(meta && meta.immediate)); }, `sf-${prefix}`);

  function showTab(name) {
    // Leaving a view saves what is pending in it.
    if (auto) void auto.flush();
    for (const tab of tabs.querySelectorAll(".me-tab")) tab.setAttribute("aria-selected", String(tab.dataset.tab === name));
    formBox.hidden = name !== "form";
    code.hidden = name !== "json";
    if (name === "json") textarea.focus();
  }

  const pretty = () => JSON.stringify(value, null, 2);
  function writeText() { textarea.value = pretty(); markLines([]); }
  function setStatus(text, error = false, ok = false) { status.textContent = text; status.classList.toggle("is-error", error); status.classList.toggle("is-ok", ok); }
  const firstProblems = (report) => `${problemText(report.errors[0])}${report.errors.length > 1 ? ` (and ${report.errors.length - 1} more)` : ""}`;

  /* autosave: the status line follows the state of the writer */
  const auto = autosave ? createAutosave({
    save: autosave,
    validate: async (next) => { const report = await runValidate(next); return report.valid ? null : firstProblems(report); },
    onState({ state, message }) {
      if (state === "typing") setStatus("Typing…", false, true);
      else if (state === "saving") setStatus("Saving…", false, true);
      else if (state === "saved") { const kept = lastReport && lastReport.warnings ? lastReport.warnings.slice(0, 2).map(problemText) : []; setStatus(["Saved", ...kept].join("\n"), false, true); }
      else if (state === "invalid") setStatus(`Invalid: ${message}`, true);
      else setStatus(`Could not save: ${message}`, true);
    },
  }) : null;

  /** Red markers in the gutter at the lines the validator pointed at. */
  function markLines(problems) {
    gutter.replaceChildren();
    const lines = new Map();
    for (const problem of problems) { const line = lineOfPointer(textarea.value, problem.pointer); lines.set(line, [...(lines.get(line) || []), problemText(problem)]); }
    for (const [line, messages] of lines) gutter.append(make("span", { class: "me-mark", "data-line": String(line), style: `top:${line}lh`, title: messages.join("\n"), text: "●" }));
    syncGutter();
  }
  function syncGutter() { gutter.style.transform = `translateY(${-textarea.scrollTop}px)`; }
  textarea.addEventListener("scroll", syncGutter);

  let timer = 0;
  /** A form edit: the editor follows; with autosave the value is queued (a finished choice saves at once). */
  function changed(immediate = false) {
    onChange(structuredClone(value));
    clearTimeout(timer); timer = setTimeout(() => void check({ quiet: true }), 250);
    if (auto) auto.change(structuredClone(value), immediate ? 0 : 400);
  }

  async function runValidate(manifest) {
    const report = await validate(manifest);
    lastReport = report;
    if (JSON.stringify(manifest) === JSON.stringify(value)) markLines(report.valid ? [] : report.errors); // only the value on screen
    return report;
  }

  /** Validates through the host and shows the result. Resolves with `{ value, report }` or null. `quiet` only marks the gutter. */
  async function check({ quiet = false } = {}) {
    let parsed;
    try { parsed = JSON.parse(textarea.value || "{}"); } catch (error) { markLines([]); if (!quiet) setStatus(`Not valid JSON: ${error.message}`, true); return null; }
    const mine = ++seq;
    let report;
    try { report = await validate(parsed); } catch (error) { if (!quiet) setStatus(String(error && error.message ? error.message : error), true); return null; }
    if (mine !== seq) return null;
    lastReport = report;
    markLines(report.valid ? [] : report.errors);
    if (!quiet) {
      if (report.valid) setStatus(report.warnings.length ? `Valid.\n${report.warnings.map(problemText).join("\n")}` : "Valid.", false, true);
      else setStatus(report.errors.slice(0, 3).map(problemText).concat(report.errors.length > 3 ? [`and ${report.errors.length - 3} more`] : []).join("\n"), true);
    }
    return report.valid ? { value: parsed, report } : null;
  }

  /* typing in the JSON view */
  let applying = false; // an edit from applyEdit(): it reports its own typing once the caret is in place
  textarea.addEventListener("input", (event) => {
    let parsed;
    let parseError = "";
    try { parsed = JSON.parse(textarea.value); } catch (error) { parsed = undefined; parseError = error.message; }
    const isObject = parsed && typeof parsed === "object" && !Array.isArray(parsed);
    if (isObject) { value = parsed; form.update(value); onChange(structuredClone(value)); }
    clearTimeout(timer);
    if (auto) {
      timer = setTimeout(() => void check({ quiet: true }), 250);
      if (isObject) auto.change(structuredClone(value), 800);
      else auto.invalid(parsed === undefined ? parseError : "a manifest must be a JSON object", 800);
    } else timer = setTimeout(() => void check(), 250);
    if (!applying) followTyping(event.inputType === "insertText" ? event.data : "");
  });
  /** The list opens by itself for a quote at a key or value position and after a colon; once open it follows the typing. */
  function followTyping(typed) {
    if (typed === "," || typed === "}" || typed === "]") closePopup();
    else if (opensCompletion(textarea.value, textarea.selectionStart, typed) || !popup.hidden) openPopup();
  }

  /** Applies an edit from json-edit.js as one undoable step, then reports what was typed. */
  function applyEdit(edit, typed = "") {
    textarea.setSelectionRange(edit.from, edit.to);
    applying = true;
    try {
      if (!document.execCommand || !document.execCommand("insertText", false, edit.insert)) {
        textarea.setRangeText(edit.insert, edit.from, edit.to, "end");
        textarea.dispatchEvent(new Event("input", { bubbles: true }));
      }
    } finally { applying = false; }
    textarea.setSelectionRange(edit.start, edit.end);
    if (typed) followTyping(typed);
  }
  function formatText() {
    const result = format(textarea.value, textarea.selectionStart);
    if (!result.ok) { if (auto) auto.invalid(`Cannot format: ${result.error}`, 0); else setStatus(`Cannot format: ${result.error}`, true); return; }
    textarea.focus();
    applyEdit({ from: 0, to: textarea.value.length, insert: result.text, start: result.caret, end: result.caret });
  }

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
    const { from, to } = current;
    closePopup();
    const caret = from + item.insert.length;
    applyEdit({ from, to, insert: item.insert, start: caret, end: caret });
    // After a key, offer its values straight away.
    if (item.kind === "key") openPopup();
  }
  textarea.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && event.code === "Space") { event.preventDefault(); openPopup(); return; }
    if (!popup.hidden) {
      if (event.key === "ArrowDown") { event.preventDefault(); highlight(active + 1); return; }
      if (event.key === "ArrowUp") { event.preventDefault(); highlight(active - 1); return; }
      if (event.key === "Tab" || event.key === "Enter") { event.preventDefault(); accept(active); return; }
      if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); closePopup(); return; }
    }
    if (event.isComposing) return;
    const { selectionStart: start, selectionEnd: end, value: text } = textarea;
    if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "f") { event.preventDefault(); formatText(); return; }
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    let edit = null;
    let typed = "";
    if (event.key === "Enter") edit = enter(text, start, end);
    else if (event.key === "Tab") edit = tab(text, start, end, event.shiftKey);
    else if (event.key === "Backspace") edit = backspace(text, start, end);
    else if (event.key.length === 1) { edit = typeChar(text, start, end, event.key); typed = event.key; }
    if (!edit) return;
    event.preventDefault();
    applyEdit(edit, typed);
  });
  // The list outlives a click on one of its options by a beat; a blur that was already followed by a refocus must not close it.
  textarea.addEventListener("blur", () => { setTimeout(() => { if (document.activeElement !== textarea) closePopup(); }, 120); if (auto) void auto.flush(); });
  formBox.addEventListener("focusout", (event) => { if (auto && !formBox.contains(event.relatedTarget)) void auto.flush(); });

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

  showTab(formOpen ? "form" : "json");
  if (!formOpen) textarea.blur();

  return {
    textarea, status, showTab, check,
    /** Saves what is pending (autosave); resolves once nothing is waiting. */
    flush: () => (auto ? auto.flush() : Promise.resolve()),
    getValue: () => structuredClone(value),
    getText: () => textarea.value,
    setValue(next) {
      value = structuredClone(next ?? {}); form.update(value); textarea.value = pretty(); markLines([]);
      if (auto) { auto.baseline(value); setStatus(""); }
      clearTimeout(timer); timer = setTimeout(() => void check({ quiet: Boolean(auto) }), 250);
    },
    clear() { if (auto) auto.cancel(); value = {}; form.update(value); textarea.value = ""; setStatus(""); markLines([]); },
  };
}
