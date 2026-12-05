// A small generic form renderer for the app manifest. It draws every field from the
// JSON Schema (title, description, default, enum and the x-widget / x-group hints), so a
// new field added to contracts/manifest.schema.json shows up here with no shell code.
// Fields it has no widget for, and keys the schema does not know, fall back to a JSON editor.

const SKIP = new Set(["hidden"]);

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

/** The widget for a schema node: the x-widget hint, else inferred from its type. */
export function widgetFor(node) {
  if (node["x-widget"]) return node["x-widget"];
  if (Array.isArray(node.enum)) return "select";
  switch (node.type) {
    case "boolean": return "toggle";
    case "string": return "text";
    case "integer": case "number": return "number";
    case "array": return node.items && node.items.type === "string" ? "list" : "json";
    default: return "json";
  }
}

const getAt = (root, path) => path.reduce((node, key) => (node && typeof node === "object" ? node[key] : undefined), root);
function setAt(root, path, value) {
  let node = root;
  for (const key of path.slice(0, -1)) { if (!node[key] || typeof node[key] !== "object") node[key] = {}; node = node[key]; }
  const last = path[path.length - 1];
  if (value === undefined) delete node[last]; else node[last] = value;
  // An object left empty by a removal goes away, so the manifest stays tidy.
  for (let depth = path.length - 1; depth > 0; depth -= 1) {
    const parent = getAt(root, path.slice(0, depth));
    if (parent && typeof parent === "object" && !Array.isArray(parent) && Object.keys(parent).length === 0) setAt(root, path.slice(0, depth), undefined);
    else break;
  }
}
const hex6 = (color) => (/^#[0-9a-f]{3}$/i.test(color) ? `#${[...color.slice(1)].map((c) => c + c).join("")}` : color);

/**
 * Renders the form into `container`. `value` is the manifest object; `onChange(next, { immediate })` gets a
 * copy of it after every edit; `immediate` is true for a toggle, a select or a removed row (a finished
 * choice) and false while the user is typing. Returns `{ update(next) }` to redraw from outside.
 */
export function renderForm(container, schema, initial, onChange, prefix = "sf") {
  let value = structuredClone(initial ?? {});
  const emit = (immediate = false) => onChange(structuredClone(value), { immediate });

  function field(node, path) {
    const widget = widgetFor(node);
    const id = `${prefix}-${path.join("-")}`;
    const current = getAt(value, path);
    const label = (extra) => make("div", { class: "sf-field", "data-path": path.join(".") }, make("label", { for: id, class: "sf-label" }, make("strong", { text: node.title || path[path.length - 1] }), node.description ? make("small", { text: node.description }) : ""), extra);
    const commit = (next, immediate = false) => { setAt(value, path, next); emit(immediate); };
    switch (widget) {
      case "toggle": {
        const box = make("input", { id, type: "checkbox", role: "switch" });
        box.checked = typeof current === "boolean" ? current : node.default === true;
        box.addEventListener("change", () => commit(box.checked, true));
        return make("label", { class: "switch-row sf-toggle", for: id, "data-path": path.join(".") }, make("span", {}, make("strong", { text: node.title || path[path.length - 1] }), node.description ? make("small", { text: node.description }) : ""), box);
      }
      case "select": {
        const select = make("select", { id }, make("option", { value: "", text: node.default === undefined ? "Not set" : `Default (${node.default})` }), ...(node.enum || []).map((option) => make("option", { value: option, text: option })));
        select.value = current ?? "";
        select.addEventListener("change", () => commit(select.value === "" ? undefined : select.value, true));
        return label(make("div", { class: "select-wrap block" }, select));
      }
      case "number": {
        const input = make("input", { id, type: "number", min: node.minimum, max: node.maximum, step: 1 });
        if (current !== undefined) input.value = String(current);
        input.addEventListener("input", () => commit(input.value === "" ? undefined : Number(input.value)));
        return label(input);
      }
      case "color": {
        const text = make("input", { id, type: "text", placeholder: "#rrggbb", maxlength: 7, autocomplete: "off", spellcheck: "false" });
        const picker = make("input", { type: "color", "aria-label": `${node.title || "Color"} picker`, class: "sf-color" });
        text.value = current ?? "";
        picker.value = /^#[0-9a-f]{3}([0-9a-f]{3})?$/i.test(text.value) ? hex6(text.value) : "#000000";
        text.addEventListener("input", () => { if (/^#[0-9a-f]{3}([0-9a-f]{3})?$/i.test(text.value)) picker.value = hex6(text.value); commit(text.value === "" ? undefined : text.value); });
        picker.addEventListener("input", () => { text.value = picker.value; commit(picker.value); });
        return label(make("div", { class: "sf-row" }, picker, text));
      }
      case "list": {
        const input = make("input", { id, type: "text", autocomplete: "off", spellcheck: "false", placeholder: "one, two" });
        input.value = Array.isArray(current) ? current.join(", ") : "";
        input.addEventListener("input", () => { const items = input.value.split(",").map((part) => part.trim()).filter(Boolean); commit(items.length ? items : undefined); });
        return label(input);
      }
      case "key-binding": return keyBindings(node, path, id, current);
      case "json": return jsonField(node, path, id, current);
      default: { // text, icon, and anything unknown that is a string
        const input = make("input", { id, type: "text", autocomplete: "off", spellcheck: "false", maxlength: node.maxLength && node.maxLength < 4096 ? node.maxLength : undefined });
        input.value = typeof current === "string" ? current : "";
        input.addEventListener("input", () => commit(input.value.trim() === "" ? undefined : input.value));
        return label(input);
      }
    }
  }

  function jsonField(node, path, id, current) {
    const area = make("textarea", { id, class: "code sf-json", rows: 4, spellcheck: "false", wrap: "off", "aria-label": node.title || path.join(".") });
    area.value = current === undefined ? "" : JSON.stringify(current, null, 2);
    area.addEventListener("input", () => {
      if (area.value.trim() === "") { area.classList.remove("is-invalid"); setAt(value, path, undefined); emit(); return; }
      try { setAt(value, path, JSON.parse(area.value)); area.classList.remove("is-invalid"); emit(); } catch { area.classList.add("is-invalid"); }
    });
    return make("div", { class: "sf-field", "data-path": path.join(".") }, make("label", { for: id, class: "sf-label" }, make("strong", { text: node.title || path.join(".") }), node.description ? make("small", { text: node.description }) : ""), area);
  }

  function keyBindings(node, path, id, current) {
    const rows = make("div", { class: "sf-bindings", id });
    const itemProps = (node.items && node.items.properties) || {};
    const listId = `${id}-actions`;
    const actions = make("datalist", { id: listId }, ...((itemProps.action && itemProps.action.examples) || []).map((example) => make("option", { value: example })));
    const read = () => [...rows.querySelectorAll(".sf-binding")].map((row) => ({ key: row.querySelector(".sf-key").value.trim(), action: row.querySelector(".sf-action").value.trim() })).filter((entry) => entry.key || entry.action);
    const sync = (immediate = false) => { const entries = read(); setAt(value, path, entries.length ? entries : undefined); emit(immediate === true); };
    const addRow = (entry) => {
      const row = make("div", { class: "sf-binding" },
        make("input", { class: "sf-key", type: "text", value: entry.key, placeholder: itemProps.key && itemProps.key.examples ? itemProps.key.examples[0] : "Ctrl+R", "aria-label": "Key", autocomplete: "off", spellcheck: "false", onInput: () => sync() }),
        make("input", { class: "sf-action", type: "text", value: entry.action, list: listId, placeholder: "reload", "aria-label": "Action", autocomplete: "off", spellcheck: "false", onInput: () => sync() }),
        make("button", { class: "icon-btn", type: "button", "aria-label": "Remove shortcut", onClick: () => { row.remove(); sync(true); } }, "×"));
      rows.append(row);
    };
    for (const entry of Array.isArray(current) ? current : []) addRow({ key: entry.key ?? "", action: entry.action ?? "" });
    const add = make("button", { class: "btn btn-quiet sf-add", type: "button", onClick: () => { addRow({ key: "", action: "" }); rows.lastElementChild.querySelector(".sf-key").focus(); } }, "Add shortcut");
    return make("div", { class: "sf-field", "data-path": path.join(".") }, make("span", { class: "sf-label" }, make("strong", { text: node.title || "Shortcut keys" }), node.description ? make("small", { text: node.description }) : ""), rows, actions, add);
  }

  /** A section's controls: fields first, then its switches together as one tidy list. */
  function arrange(box, controls) {
    const switches = controls.filter((control) => control.classList.contains("sf-toggle"));
    for (const control of controls) if (!switches.includes(control)) box.append(control);
    if (switches.length) box.append(make("div", { class: "sf-toggles", role: "group", "aria-label": "Switches" }, ...switches));
  }

  /** One property: a nested object with its own properties becomes a sub-group. */
  function property(key, node, parentPath) {
    const path = [...parentPath, key];
    if (SKIP.has(node["x-widget"])) return null;
    if (node.type === "object" && node.properties && !node["x-widget"]) {
      const box = make("fieldset", { class: "sf-sub", "data-path": path.join(".") });
      arrange(box, Object.entries(node.properties).map(([childKey, child]) => property(childKey, child, path)).filter(Boolean));
      return box;
    }
    return field(node, path);
  }

  const groupTitles = new Map((schema["x-groups"] || []).map((group) => [group.id, group.title]));
  const order = [...groupTitles.keys()];

  function draw() {
    container.replaceChildren();
    const known = schema.properties || {};
    const byGroup = new Map();
    for (const [key, node] of Object.entries(known)) {
      if (SKIP.has(node["x-widget"])) continue;
      const group = node["x-group"] && groupTitles.has(node["x-group"]) ? node["x-group"] : "advanced";
      if (!byGroup.has(group)) byGroup.set(group, []);
      byGroup.get(group).push([key, node]);
    }
    for (const id of [...order, ...[...byGroup.keys()].filter((key) => !order.includes(key))]) {
      const entries = byGroup.get(id);
      if (!entries) continue;
      const box = make("fieldset", { class: "sf-group", "data-group": id }, make("legend", { text: groupTitles.get(id) || id }));
      arrange(box, entries.map(([key, node]) => property(key, node, [])).filter(Boolean));
      container.append(box);
    }
    // Keys the schema does not know: kept, and editable as JSON.
    const unknown = Object.keys(value).filter((key) => !(key in known));
    const other = make("fieldset", { class: "sf-group", "data-group": "other" }, make("legend", { text: "Other fields" }));
    const area = make("textarea", { class: "code sf-json", rows: 3, spellcheck: "false", wrap: "off", "aria-label": "Fields this version does not know", placeholder: "{ }" });
    area.value = unknown.length ? JSON.stringify(Object.fromEntries(unknown.map((key) => [key, value[key]])), null, 2) : "";
    area.addEventListener("input", () => {
      let extra;
      try { extra = area.value.trim() === "" ? {} : JSON.parse(area.value); if (!extra || typeof extra !== "object" || Array.isArray(extra)) throw new Error("not an object"); } catch { area.classList.add("is-invalid"); return; }
      area.classList.remove("is-invalid");
      for (const key of Object.keys(value)) if (!(key in known)) delete value[key];
      for (const [key, item] of Object.entries(extra)) if (!(key in known)) value[key] = item;
      emit();
    });
    other.append(make("div", { class: "sf-field", "data-path": "*" }, make("label", { class: "sf-label" }, make("strong", { text: "Unknown fields" }), make("small", { text: "Kept as they are, so a manifest written for a newer DockPanda survives." })), area));
    container.append(other);
  }

  draw();
  return { update(next) { value = structuredClone(next ?? {}); draw(); } };
}
