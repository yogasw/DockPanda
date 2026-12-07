(function () {
  if (window.top !== window) return;
  if (Object.prototype.hasOwnProperty.call(window, "__dockpandaChromeState")) return;
  var nonce = "__NONCE__";
  var config = __CONFIG__;
  var open = window.open;
  var HEIGHT = 32;
  var ICONS = { back: "\u2190", forward: "\u2192", reload: "\u21bb", close: "\u2715", menu: "\u2630", pin: "\u25c6", settings: "\u2699", plus: "+" };
  var CSS = ":host{all:initial}" +
    ".root{position:fixed;inset:0;pointer-events:none;z-index:2147483647;font:12px/1 system-ui,-apple-system,'Segoe UI',sans-serif;" +
    "--bg:var(--dp-chrome-bg,#f3f4f6);--fg:var(--dp-chrome-fg,#1f2937);--muted:var(--dp-chrome-muted,#6b7280);--line:var(--dp-chrome-line,#d1d5db);--hover:var(--dp-chrome-hover,#e5e7eb);--accent:var(--dp-chrome-accent,#2563eb);--radius:var(--dp-chrome-radius,6px)}" +
    ".root.dark{--bg:var(--dp-chrome-bg,#1f2330);--fg:var(--dp-chrome-fg,#e5e7eb);--muted:var(--dp-chrome-muted,#9ca3af);--line:var(--dp-chrome-line,#374151);--hover:var(--dp-chrome-hover,#2d3344)}" +
    ".bar{pointer-events:auto;position:absolute;top:0;left:0;right:0;height:" + HEIGHT + "px;display:flex;align-items:center;gap:2px;padding:0 4px 0 10px;background:var(--bg);color:var(--fg);border-bottom:1px solid var(--line);box-sizing:border-box;user-select:none;-webkit-user-select:none;touch-action:none;cursor:grab}" +
    ".bar.moving{cursor:grabbing}" +
    ".title{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:600}" +
    "button{all:unset;box-sizing:border-box;min-width:24px;height:24px;padding:0 6px;display:inline-flex;align-items:center;justify-content:center;gap:4px;border-radius:var(--radius);color:var(--fg);cursor:pointer;font:inherit}" +
    "button:hover,button:focus-visible{background:var(--hover)}button:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}" +
    ".menu{pointer-events:auto;position:absolute;top:" + (HEIGHT + 2) + "px;right:4px;min-width:140px;padding:4px;background:var(--bg);color:var(--fg);border:1px solid var(--line);border-radius:var(--radius);box-shadow:0 6px 18px rgba(0,0,0,.25)}" +
    ".menu[hidden]{display:none}.menu button{display:flex;width:100%;justify-content:flex-start;height:28px}" +
    ".grip{pointer-events:auto;position:absolute;right:0;bottom:0;width:16px;height:16px;cursor:nwse-resize;touch-action:none;background:linear-gradient(135deg,transparent 50%,var(--line) 50%,var(--line) 58%,transparent 58%,transparent 70%,var(--line) 70%,var(--line) 78%,transparent 78%)}";
  var state = { frozen: false, title: config.title };
  var parts = {};
  var readyCallbacks = [];
  var built = false;

  function send(op, args) {
    var url = "dockpanda-chrome:?n=" + nonce + "&op=" + encodeURIComponent(op) + "&a=" + encodeURIComponent(JSON.stringify(args || {}));
    try { open.call(window, url, "_blank", "noopener"); } catch (error) { /* the host is gone: nothing to tell */ }
  }
  function emit(id) { send("button", { id: String(id) }); }
  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }
  function dark() {
    if (config.theme === "dark") return true;
    if (config.theme === "light") return false;
    return !!(window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
  }
  function titleText() {
    return state.title != null && state.title !== "" ? state.title : (document.title || "");
  }
  function refresh() {
    if (!built) return;
    parts.title.textContent = titleText();
    parts.root.className = "root" + (dark() ? " dark" : "");
    parts.freeze.textContent = state.frozen ? "Unfreeze" : "Freeze";
  }
  function drag(node, mode, bar) {
    var active = false;
    function stop() {
      if (!active) return;
      active = false;
      if (bar) bar.classList.remove("moving");
      send("drag.end", {});
    }
    node.addEventListener("pointerdown", function (event) {
      if (event.button !== 0 || event.target.closest("button")) return;
      active = true;
      if (bar) bar.classList.add("moving");
      try { node.setPointerCapture(event.pointerId); } catch (error) { /* the host still ends the drag on release */ }
      send("drag.start", { mode: mode });
      event.preventDefault();
    });
    node.addEventListener("pointerup", stop);
    node.addEventListener("pointercancel", stop);
    node.addEventListener("lostpointercapture", stop);
  }
  function build() {
    if (built || !document.documentElement) return;
    built = true;
    var host = document.createElement("div");
    host.setAttribute("data-dockpanda-chrome", "");
    var shadow = host.attachShadow({ mode: "closed" });
    var style = document.createElement("style");
    style.textContent = CSS;
    var root = el("div", "root");
    var bar = el("div", "bar");
    bar.setAttribute("data-part", "panel-chrome");
    var title = el("div", "title");
    bar.appendChild(title);
    config.buttons.forEach(function (button) {
      var node = el("button");
      node.type = "button";
      node.setAttribute("data-button", button.id);
      var icon = button.icon ? (ICONS[button.icon] || button.icon) : "";
      var label = button.label || "";
      node.textContent = icon + (icon && label ? " " : "") + label;
      if (label) node.title = label;
      node.addEventListener("click", function () { emit(button.id); });
      bar.appendChild(node);
    });
    var menuButton = el("button", "", ICONS.menu);
    menuButton.type = "button";
    menuButton.setAttribute("aria-label", "Panel menu");
    var menu = el("div", "menu");
    menu.hidden = true;
    var freeze = el("button", "", "Freeze");
    freeze.type = "button";
    menu.appendChild(freeze);
    menuButton.addEventListener("click", function () { menu.hidden = !menu.hidden; });
    freeze.addEventListener("click", function () {
      menu.hidden = true;
      send(state.frozen ? "unfreeze" : "freeze", {});
    });
    bar.appendChild(menuButton);
    var grip = el("div", "grip");
    root.appendChild(bar);
    root.appendChild(menu);
    root.appendChild(grip);
    shadow.appendChild(style);
    shadow.appendChild(root);
    drag(bar, "move", bar);
    drag(grip, "resize", null);
    document.addEventListener("pointerdown", function (event) {
      if (!menu.hidden && event.target !== host) menu.hidden = true;
    }, true);
    document.addEventListener("keydown", function (event) { if (event.key === "Escape") menu.hidden = true; }, true);
    parts = { root: root, title: title, freeze: freeze };
    // The page keeps its own layout; the header only takes the strip it covers.
    var push = document.createElement("style");
    push.setAttribute("data-dockpanda-chrome", "");
    push.textContent = "html{padding-top:" + HEIGHT + "px !important;box-sizing:border-box !important}";
    document.documentElement.appendChild(push);
    document.documentElement.appendChild(host);
    if (window.matchMedia) {
      var query = window.matchMedia("(prefers-color-scheme: dark)");
      if (query.addEventListener) query.addEventListener("change", refresh);
    }
    if (config.title == null && window.MutationObserver) {
      new MutationObserver(refresh).observe(document.head || document.documentElement, { childList: true, subtree: true, characterData: true });
    }
    refresh();
    var callbacks = readyCallbacks;
    readyCallbacks = [];
    callbacks.forEach(function (callback) {
      try { callback(bar, emit); } catch (error) { console.error("DockPanda chrome script:", error); }
    });
  }
  var hidden = { enumerable: false, configurable: false, writable: false };
  Object.defineProperty(window, "__dockpandaChromeState", Object.assign({ value: Object.freeze({
    setFrozen: function (frozen) { state.frozen = !!frozen; refresh(); },
    setTitle: function (title) { state.title = title == null ? null : String(title); refresh(); }
  }) }, hidden));
  if (config.script) {
    // The opener's script takes this handle once and removes it, so the page never sees it.
    Object.defineProperty(window, "__dockpandaChromeApi", { value: { whenReady: function (callback) { if (built) callback(parts.root.firstChild, emit); else readyCallbacks.push(callback); } }, configurable: true, enumerable: false });
    document.addEventListener("DOMContentLoaded", function () { try { delete window.__dockpandaChromeApi; } catch (error) { /* already gone */ } });
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", build);
  else build();
})();
