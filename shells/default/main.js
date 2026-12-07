// DockPanda built-in shell. This page is local: remote web content never
// receives the Tauri command bridge; everything goes through Tauri commands.
//
// Layout: an app rail (apps on top), a header with the focused app and its
// profile, and the page panel below. Home is the start page.

import { actionFor } from "./manifest.js";
import { chromeState, f11Action, HINT_TEXT } from "./chrome-state.js";
import { createManifestEditor } from "./schema-editor.js";
import { createEdgeReveal, ZONE_LEFT, ZONE_TOP } from "./edge-reveal.js";

const $ = (selector) => document.querySelector(selector);
const stage = $("#stage");
const address = $("#address");
const homeAddress = $("#home-address");
const live = $("#status");
const menu = $("#menu");
const menuButton = $("#menu-button");
const profileChip = $("#profile-chip");
const profilePop = $("#profile-pop");
const appProfilePop = $("#app-profile-pop");

const tauri = window.__TAURI__;
const preview = !(tauri && tauri.core && typeof tauri.core.invoke === "function");
const mock = preview ? await import("./preview.js") : null;
const invoke = preview ? mock.previewInvoke : (command, args) => tauri.core.invoke(command, args);
const listen = preview ? mock.previewListen : (name, handler) => tauri.event.listen(name, handler);

const state = {
  profiles: [], shortcuts: [], origins: [], view: "start", fullscreen: false, retry: null, hadPanel: false,
  preset: false, nameEdited: false, inspection: null, inspecting: null,
  app: null, // the focused app (a saved shortcut), or null on Home and when browsing
  browseProfile: "default", opening: false, unread: new Set(), profileTarget: null,
  mobile: /Android|iPhone|iPad/i.test(navigator.userAgent),
  draft: null, manifestTouched: false, // the Add server dialog's manifest
  panelLabel: null, // the page panel in front
  copies: new Map(), // panels that show an offline copy, by panel label -> { state, hint }
};

/* ---------- helpers ---------- */

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value);
  }
  node.append(...children.filter((child) => child != null && child !== false));
  return node;
}
function icon(name, extra = "") {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", `icon${extra ? ` ${extra}` : ""}`);
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.setAttribute("href", `#i-${name}`);
  svg.append(use);
  return svg;
}
const messageOf = (error) => String((error && error.message) || error || "Something went wrong.").slice(0, 200);
const announce = (text) => { live.textContent = ""; live.textContent = text; };
async function safe(command, args) { try { return await invoke(command, args); } catch { return undefined; } }
function setStatus(node, text, isError = false) { node.textContent = text; node.classList.toggle("is-error", isError); }

function normalizeUrl(value) {
  const text = value.trim();
  if (!text) throw new Error("Enter a web address first.");
  const candidate = /^[a-z][a-z0-9+.-]*:\/\//i.test(text) ? text : `https://${text}`;
  let parsed;
  try { parsed = new URL(candidate); } catch { throw new Error("That does not look like a web address."); }
  if (!["http:", "https:"].includes(parsed.protocol)) throw new Error("Only HTTP and HTTPS addresses are supported.");
  return parsed.href;
}
const hostOf = (url) => { try { return new URL(url).hostname.replace(/^www\./, ""); } catch { return ""; } };
function hueOf(text) { let hash = 0; for (const ch of text) hash = (hash * 31 + ch.codePointAt(0)) >>> 0; return [215, 265, 160, 25, 340, 190, 95, 300][hash % 8]; }
const safeColor = (value) => (typeof value === "string" && /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(value) ? value : "");
const safeIcon = (value) => (typeof value === "string" && /^data:image\/(png|svg\+xml|webp|x-icon|vnd\.microsoft\.icon);base64,[A-Za-z0-9+/=]+$/.test(value) ? value : "");
const initialOf = (name) => (name.match(/[\p{L}\p{N}]/u) || ["?"])[0].toUpperCase();
/** The tile of a saved site: its real icon on its theme color, or a letter. */
function tileFor(item) {
  const src = safeIcon(item.icon);
  const accent = safeColor(item.themeColor);
  if (!src) return el("span", { class: "tile", "aria-hidden": "true", style: `--tile-h:${hueOf(item.name)}`, text: initialOf(item.name) });
  return el("span", { class: "tile has-icon", "aria-hidden": "true", style: accent ? `--app-accent:${accent}` : "" }, el("img", { src, alt: "", decoding: "async" }));
}
function profileName(id) { const found = state.profiles.find((item) => item.id === id); return found ? found.name : "default"; }
// The header and menu profile is the main window's: it is used for websites opened by address. An app
// has its own profiles (see "app profiles" below) and the focused app never changes this one.
const currentProfileName = () => state.browseProfile;
/** The profiles an app holds, its default first. Saved apps from before per-app profiles hold just their default. */
function appProfiles(item) {
  const ids = [item.profileId, ...(item.profileIds ?? []).filter((id) => id !== item.profileId)];
  return ids.map((id) => state.profiles.find((profile) => profile.id === id)).filter(Boolean);
}
const dialogOpen = () => Boolean(document.querySelector("dialog[open]"));

/* ---------- view state and header ---------- */

function setView(view) {
  state.view = view;
  stage.dataset.view = view;
  $("#error-state").hidden = view !== "error";
  $("#panel-preview").hidden = view !== "panel";
  renderChrome();
}
function setLoading(on) {
  document.body.classList.toggle("is-loading", on);
  address.setAttribute("aria-busy", String(on));
  if (on) announce("Loading…");
}
function showError(url, error, retry) {
  clearTimeout(connectTimer);
  state.retry = retry || null;
  $("#error-state").dataset.kind = "error";
  $("#error-title").textContent = "Couldn’t open this page";
  $("#error-url").textContent = url || "";
  $("#error-message").textContent = messageOf(error);
  $("#error-retry").hidden = !retry;
  $("#error-dismiss").hidden = !state.hadPanel;
  setView("error");
  void safe("hide_active_panel");
  announce(`Could not open the page. ${messageOf(error)}`);
}

/* ---------- connecting: the server is not answering yet ---------- */

let connectTimer;
let connectFailures = 0;
/** Retry delays in seconds: 2, 4, 8, 16, then 30 (the same schedule as the host's Backoff). */
export const retryDelay = (failures) => Math.min(30, 2 ** Math.min(failures, 5));
/** What the host knows about reaching `url`: { state: "online" | "connecting" | "offline", hint }. */
async function reachability(url) {
  if (!/^https?:/i.test(url)) return { state: "online", hint: "" };
  const result = await safe("probe_server", { url });
  return result && typeof result.state === "string" ? result : { state: "online", hint: "" };
}
/** Shows "Connecting…" (server not answering) or "You are offline" and tries again by itself. */
function showConnecting(url, net, retry) {
  clearTimeout(connectTimer);
  state.retry = retry;
  const offline = net.state === "offline";
  $("#error-state").dataset.kind = "connecting";
  $("#error-title").textContent = offline ? "You are offline" : "Connecting…";
  $("#error-url").textContent = url || "";
  $("#error-message").textContent = net.hint || (offline ? "DockPanda reconnects when the network is back." : "Check your VPN connection or the server.");
  $("#error-retry").hidden = false;
  $("#error-dismiss").hidden = !state.hadPanel;
  setView("error");
  void safe("hide_active_panel");
  announce(`${offline ? "You are offline" : "Connecting"}. ${$("#error-message").textContent}`);
  connectFailures += 1;
  connectTimer = setTimeout(() => { if (state.view === "error" && state.retry === retry) void retry(); }, retryDelay(connectFailures) * 1000);
}
window.addEventListener("online", () => { if (state.view === "error" && $("#error-state").dataset.kind === "connecting" && state.retry) void state.retry(); });
/** Would the host open this app from its offline copy? Only an app that keeps one and has its start page cached. */
async function hasOfflineCopy(url, app) {
  if (!app) return false;
  return (await safe("offline_ready", { url, id: app.id, profile: app.profile })) === true;
}
async function run(url, task, app) {
  setLoading(true);
  state.opening = true;
  try {
    const net = await reachability(url);
    const copy = net.state !== "online" && await hasOfflineCopy(url, app);
    if (net.state !== "online" && !copy) { showConnecting(url, net, () => run(url, task, app)); return; }
    connectFailures = 0;
    clearTimeout(connectTimer);
    await task();
    setView("panel");
    announce(copy ? "Opened the offline copy. Connecting…" : "Page opened.");
  } catch (error) {
    showError(url, error, () => run(url, task, app));
  } finally {
    state.opening = false;
    setLoading(false);
  }
}

/** Header, rail and menu follow the focused app. Home and the browse view show no app. */
function renderChrome() {
  const app = state.app;
  const browsing = !app && state.view !== "start";
  const mode = app ? "app" : browsing ? "browse" : "home";
  document.body.dataset.mode = mode;
  const accent = app && safeColor(app.themeColor);
  if (accent) document.body.style.setProperty("--app-accent", accent); else document.body.style.removeProperty("--app-accent");

  const holder = $("#identity-icon");
  holder.classList.toggle("has-icon", Boolean(app && safeIcon(app.icon)));
  if (app) {
    const src = safeIcon(app.icon);
    holder.style.background = src ? "" : `hsl(${hueOf(app.name)} 55% 42%)`;
    holder.replaceChildren(src ? el("img", { src, alt: "" }) : document.createTextNode(initialOf(app.name)));
    $("#identity-name").textContent = app.name;
  } else {
    holder.style.background = "";
    holder.replaceChildren(browsing ? icon("globe") : document.createTextNode("D"));
    $("#identity-name").textContent = browsing ? "Browsing" : "Home";
  }

  const name = currentProfileName();
  $("#profile-label").textContent = name;
  const avatar = $("#profile-avatar");
  avatar.textContent = initialOf(name);
  avatar.style.setProperty("--tile-h", hueOf(name));
  profileChip.title = `Profile for websites you open: ${name}`;
  profileChip.setAttribute("aria-label", `Profile: ${name}`);
  $("#menu-profile-name").textContent = name;

  const showAddress = browsing || Boolean(app && app.showAddressBar);
  $("#address-form").hidden = !showAddress;
  document.body.classList.toggle("show-address", showAddress);
  $("#toolbar-spacer").hidden = showAddress;
  const onHome = mode === "home";
  for (const id of ["back", "forward", "reload"]) $(`#${id}`).disabled = onHome || state.view === "error";

  $("#menu-app-group").hidden = !app;
  if (app) {
    $("#menu-app-label").textContent = app.name;
    $("#menu-address").setAttribute("aria-checked", String(Boolean(app.showAddressBar)));
    $("#menu-address-state").textContent = app.showAddressBar ? "On" : "Off";
    $("#menu-desktop").hidden = state.mobile;
  }
  $("#menu-clear-offline").hidden = state.mobile;
  renderOfflineBadge();
  renderBackdrop();
  renderRail();
  applyBehaviors("render");
  applyAppChrome();
  applyEffectiveTheme();
}
function renderBackdrop() {
  const app = state.app;
  const name = app ? app.name : "Browsing";
  const holder = $("#backdrop-icon");
  const src = app && safeIcon(app.icon);
  holder.classList.toggle("letter", !src);
  holder.style.setProperty("--tile-h", hueOf(name));
  holder.replaceChildren(src ? el("img", { src, alt: "" }) : app ? document.createTextNode(initialOf(name)) : icon("globe"));
  $("#backdrop-name").textContent = name;
  $("#backdrop-note").textContent = preview ? "Preview mode: the page would be shown here." : "";
}
function renderRail() {
  $("#rail-home").setAttribute("aria-current", !state.app && state.view === "start" ? "page" : "false");
  const buttons = state.shortcuts.map((item) => {
    const active = state.app && state.app.id === item.id;
    const accent = safeColor(item.themeColor);
    const label = `${item.name} — ${profileName(item.profileId)}`;
    const button = el("button", { class: "rail-btn", type: "button", "data-label": item.name, title: label, "aria-label": `${item.name}, profile ${profileName(item.profileId)}`, "aria-current": active ? "true" : "false", style: accent ? `--app-accent:${accent}` : "", onclick: (event) => void focusApp(item, event.currentTarget) },
      tileFor(item));
    if (state.unread.has(item.id)) button.append(el("span", { class: "unread", title: "New activity" }));
    return el("li", {}, button);
  });
  $("#rail-apps").replaceChildren(...buttons);
}

/* ---------- opening pages ---------- */

async function openAddress(raw, field) {
  let url;
  try { url = normalizeUrl(raw); }
  catch (error) { showError(raw.trim(), error, null); field.focus(); return; }
  closePopovers(true);
  state.app = null;
  address.value = url;
  await run(url, async () => { state.panelLabel = await invoke("open_web_window", { url, profile: state.browseProfile }); });
  if (state.view === "panel") address.blur();
}
$("#address-form").addEventListener("submit", (event) => { event.preventDefault(); void openAddress(address.value, address); });
$("#home-form").addEventListener("submit", (event) => { event.preventDefault(); void openAddress(homeAddress.value, homeAddress); });
$("#error-retry").addEventListener("click", () => { if (state.retry) void state.retry(); });
$("#error-dismiss").addEventListener("click", () => { setView("panel"); void safe("show_active_panel"); });

/** Home is the start page: it never closes anything, it only hides the active panel. */
function goHome() {
  closePopovers(true);
  state.app = null;
  setView("start");
  void safe("hide_active_panel");
  if (window.matchMedia("(pointer: fine)").matches) homeAddress.focus();
}
$("#rail-home").addEventListener("click", goHome);
$("#rail-add").addEventListener("click", (event) => openServerDialog(event.currentTarget));

const navCommands = { back: "navigate_back", forward: "navigate_forward", reload: "reload_active" };
for (const id of ["back", "forward", "reload"]) $(`#${id}`).addEventListener("click", () => navigate(id));
async function navigate(action) {
  try { await invoke(navCommands[action]); } catch (error) { toast(messageOf(error)); }
}

async function setFullscreen(enabled) {
  try {
    const active = await invoke("shell_fullscreen", { enabled });
    state.fullscreen = Boolean(active);
  } catch (error) { announce(messageOf(error)); return; }
  const item = $("#fullscreen");
  item.setAttribute("aria-checked", String(state.fullscreen));
  $("#fullscreen-state").textContent = state.fullscreen ? "On" : "Off";
  applyAppChrome(); // fullscreen hides the window controls
}
$("#menu-exit").addEventListener("click", () => { closePopovers(false); void invoke("shell_exit").catch(() => {}); });
$("#fullscreen").addEventListener("click", () => { closePopovers(false); void setFullscreen(null); });

/* Settings: window behavior that needs the desktop host and its tray icon. */
const settingRows = { closeToTray: ["#setting-tray", "#setting-tray-state"], startMinimized: ["#setting-minimized", "#setting-minimized-state"], systemTitleBar: ["#setting-titlebar", "#setting-titlebar-state"] };
function showSettings(settings) {
  for (const [key, [button, label]] of Object.entries(settingRows)) {
    $(button).setAttribute("aria-checked", String(Boolean(settings[key])));
    $(label).textContent = settings[key] ? "On" : "Off";
  }
}
async function loadSettings() {
  $("#menu-settings-group").hidden = state.mobile;
  if (state.mobile) return;
  // The group also holds Fullscreen, so only the tray rows go when the host has no settings.
  try { showSettings(await invoke("get_settings")); } catch { for (const [button] of Object.values(settingRows)) $(button).hidden = true; }
}
async function toggleSetting(key) {
  const [button] = settingRows[key];
  const next = $(button).getAttribute("aria-checked") !== "true";
  try {
    showSettings(await invoke("set_settings", { [key]: next }));
    // The window is created once, with or without its frame.
    if (key === "systemTitleBar") toast("Restart DockPanda to apply the title bar change.", "ok");
  } catch (error) { toast(messageOf(error)); }
}
for (const key of Object.keys(settingRows)) $(settingRows[key][0]).addEventListener("click", () => { void toggleSetting(key); });
void loadSettings();

listen("panel-opened", ({ payload }) => {
  state.hadPanel = true;
  state.panelLabel = payload.windowId ?? state.panelLabel;
  address.value = payload.url ?? "";
  // A page opened by something else (the API, a link) is not one of our apps
  // until a shortcut-opened event says so.
  if (!state.opening) state.app = null;
  setView("panel");
  address.blur();
});
listen("shortcut-opened", ({ payload }) => {
  const item = state.shortcuts.find((other) => other.id === payload.id);
  if (item) { state.app = item; renderChrome(); }
});
listen("panel-navigated", ({ payload }) => { address.value = payload; });
listen("shortcut-unread", ({ payload }) => {
  if (payload.unread && !(state.app && state.app.id === payload.id)) state.unread.add(payload.id); else state.unread.delete(payload.id);
  renderRail();
});

/* ---------- theme: set by a page (theme-changed) or from the menu ---------- */

// theme-boot.js (loaded in <head>) applied the cached theme before the first paint and owns
// the apply logic. Here the host's stored theme is applied and the menu is brought in step.
function applyTheme(value) {
  const theme = window.dockpandaTheme.apply(value);
  for (const button of document.querySelectorAll("#theme-modes [data-theme-mode]")) button.setAttribute("aria-checked", String(button.dataset.themeMode === theme.mode));
  $("#theme-reset").disabled = !window.dockpandaTheme.isCustom(theme);
  return theme;
}
// The theme in force is the one a page set, unless the focused app's manifest has its own.
let globalTheme = null;
let appliedThemeKey = "";
function applyEffectiveTheme() {
  const own = declared.theme;
  const next = own || globalTheme || {};
  const key = JSON.stringify([own ? state.app.id : "", next]);
  if (key === appliedThemeKey) return;
  appliedThemeKey = key;
  applyTheme(next);
}
function applyGlobalTheme(value) { globalTheme = value; applyEffectiveTheme(); }
listen("theme-changed", ({ payload }) => applyGlobalTheme(payload));
// The host may still be starting: ask again a few times before giving up.
(async () => { for (let attempt = 0; attempt < 4; attempt += 1) { try { applyGlobalTheme(await invoke("get_theme")); return; } catch { await new Promise((resolve) => setTimeout(resolve, 400)); } } })();
$("#theme-modes").addEventListener("click", (event) => {
  const button = event.target.closest("[data-theme-mode]");
  if (!button) return;
  closePopovers(false);
  invoke("set_theme_mode", { mode: button.dataset.themeMode }).then(applyGlobalTheme).catch((error) => toast(messageOf(error)));
});
$("#theme-reset").addEventListener("click", () => {
  closePopovers(false);
  invoke("reset_theme").then(applyGlobalTheme).catch((error) => toast(messageOf(error)));
});

/* ---------- popovers (menu and profile): custom, keyboard friendly ---------- */

let openPop = null; // { el, anchor }
const popItems = (pop) => [...pop.querySelectorAll('[role^="menuitem"]')].filter((item) => item.offsetParent !== null && !item.disabled);
function placePopover(pop, anchor, align) {
  const rect = anchor.getBoundingClientRect();
  const width = pop.offsetWidth;
  const left = align === "end" ? rect.right - width : rect.left;
  pop.style.left = `${Math.max(8, Math.min(left, window.innerWidth - width - 8))}px`;
  pop.style.top = `${rect.bottom + 6}px`;
}
/** Share of the page area a popover may take before the page is hidden instead of shrunk. */
const POPOVER_MAX_SHARE = 0.6;
const POPOVER_GAP = 8;
let panelQueue = Promise.resolve();
/** Host panel commands run in order, so a quick open/close never lands reversed. */
const panelCommand = (command, args) => { panelQueue = panelQueue.then(() => safe(command, args)); return panelQueue; };
/**
 * Room a popover takes from the page area, as a left or right inset in pixels, or null when the
 * popover is too wide for the window and the page has to hide instead.
 */
function popoverInset(pop) {
  const area = (document.querySelector(".main") ?? document.body).getBoundingClientRect();
  const box = pop.getBoundingClientRect();
  const fromRight = box.left + box.width / 2 >= area.left + area.width / 2;
  const size = Math.max(0, Math.ceil(fromRight ? area.right - box.left + POPOVER_GAP : box.right - area.left + POPOVER_GAP));
  if (size > area.width * POPOVER_MAX_SHARE) return null;
  return fromRight ? { left: 0, right: size } : { left: size, right: 0 };
}
/**
 * Native panels sit above this page and would cover a popover. The app page stays visible: the
 * panel shrinks to leave room for the popover, and only hides when the window is too narrow.
 */
function fitPanelToPopover() {
  if (!openPop || state.view !== "panel") return;
  const inset = popoverInset(openPop.el);
  if (inset) {
    if (openPop.mode === "hidden") { void panelCommand("inset_active_panel", inset); void panelCommand("show_active_panel"); }
    else void panelCommand("inset_active_panel", inset);
    openPop.mode = "inset";
  } else if (openPop.mode !== "hidden") {
    openPop.mode = "hidden";
    void panelCommand("hide_active_panel");
  }
}
function openPopover(pop, anchor, align) {
  // Switching popovers keeps the page as it is (shrunk or hidden), so it does not flash in between.
  const carried = openPop ? openPop.mode : null;
  closePopovers(true, false, true);
  pop.hidden = false;
  placePopover(pop, anchor, align);
  anchor.setAttribute("aria-expanded", "true");
  openPop = { el: pop, anchor, align, mode: carried };
  fitPanelToPopover();
  if (pop === menu) { resetZoomRow.hidden = true; void refreshZoomRow(); } // never show a row left over from the last time
  const items = popItems(pop);
  const checked = pop === menu ? null : items.find((item) => item.getAttribute("aria-checked") === "true" && item.getAttribute("role") === "menuitemradio");
  (checked || items[0])?.focus();
}
/** keepHidden: a dialog or another view opens next, so a hidden panel stays hidden. */
function closePopovers(keepHidden = false, restoreFocus = false, keepInset = false) {
  if (!openPop) return;
  const { el: pop, anchor, mode } = openPop;
  openPop = null;
  pop.hidden = true;
  anchor.setAttribute("aria-expanded", "false");
  if (mode === "inset" && !keepInset) void panelCommand("inset_active_panel", { left: 0, right: 0 });
  if (!keepHidden && mode !== "inset") restorePanel();
  if (restoreFocus) anchor.focus();
}
const closeMenu = () => closePopovers(true);
function restorePanel() { if (state.view === "panel" && !openPop && !dialogOpen()) void safe("show_active_panel"); }
menuButton.addEventListener("click", () => (openPop && openPop.el === menu ? closePopovers(false, true) : openPopover(menu, menuButton, "end")));
profileChip.addEventListener("click", () => {
  if (openPop && openPop.el === profilePop) { closePopovers(false, true); return; }
  renderProfileList();
  openPopover(profilePop, profileChip, "start");
});
// The profile is picked from the menu, next to the three dots, not from a header chip.
$("#menu-profile-switch").addEventListener("click", () => {
  renderProfileList();
  openPopover(profilePop, menuButton, "end");
});
for (const pop of [menu, profilePop, appProfilePop]) {
  pop.addEventListener("keydown", (event) => {
    const items = popItems(pop);
    const index = items.indexOf(document.activeElement);
    if (event.key === "ArrowDown") { event.preventDefault(); items[(index + 1) % items.length].focus(); }
    else if (event.key === "ArrowUp") { event.preventDefault(); items[(index - 1 + items.length) % items.length].focus(); }
    else if (event.key === "Home") { event.preventDefault(); items[0].focus(); }
    else if (event.key === "End") { event.preventDefault(); items[items.length - 1].focus(); }
    else if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); closePopovers(false, true); }
    else if (event.key === "Tab") closePopovers(false);
  });
}
document.addEventListener("pointerdown", (event) => {
  if (openPop && !openPop.el.contains(event.target) && !openPop.anchor.contains(event.target)) closePopovers(false);
});
window.addEventListener("resize", () => { if (openPop) { placePopover(openPop.el, openPop.anchor, openPop.align); fitPanelToPopover(); } });
// A click inside the app page never reaches this document, but it takes the focus: close the popover.
window.addEventListener("blur", () => { if (openPop) closePopovers(false); });

/* menu actions */
/* Page zoom works like a browser's (manifest window.pinchZoom); the menu shows the way back to 100 %. */
const resetZoomRow = $("#menu-reset-zoom");
async function refreshZoomRow() {
  const factor = state.app && !state.mobile ? await safe("active_panel_zoom") : null;
  const zoomed = typeof factor === "number" && Number.isFinite(factor) && Math.abs(factor - 1) > 0.005;
  const changed = resetZoomRow.hidden === zoomed;
  resetZoomRow.hidden = !zoomed;
  if (zoomed) resetZoomRow.title = `The page is zoomed to ${Math.round(factor * 100)}%`;
  // The row shows up after the menu was placed, so place it again with its real height.
  if (changed && openPop && openPop.el === menu) { placePopover(menu, openPop.anchor, openPop.align); fitPanelToPopover(); }
}
resetZoomRow.addEventListener("click", () => { closePopovers(false); void panelCommand("reset_active_zoom"); });
$("#menu-home").addEventListener("click", goHome);
$("#menu-add-server").addEventListener("click", () => { closeMenu(); openServerDialog(menuButton); });
$("#profile-manage").addEventListener("click", () => { closePopovers(true); openProfileDialog(menuButton, null); });
$("#menu-forward").addEventListener("click", () => { closePopovers(false); void navigate("forward"); });
$("#menu-address").addEventListener("click", () => { closePopovers(false); void setAddressBar(!(state.app && state.app.showAddressBar)); });
$("#menu-manifest").addEventListener("click", () => { closeMenu(); if (state.app) void openManifestDialog(state.app, menuButton); });
$("#menu-desktop").addEventListener("click", () => { closePopovers(false); if (state.app) void createDesktopShortcut(state.app); });
$("#menu-about").addEventListener("click", () => { closeMenu(); void openAboutDialog(false); });
$("#about-close").addEventListener("click", () => $("#about-dialog").close());

/* ---------- profiles ---------- */

function renderProfileList() {
  const chosen = currentProfileName();
  $("#profile-pop-label").textContent = "Profile for websites";
  $("#profile-list").replaceChildren(...state.profiles.map((profile) => {
    const uses = state.shortcuts.filter((item) => appProfiles(item).some((held) => held.id === profile.id)).length;
    return el("button", { class: "menu-item", role: "menuitemradio", type: "button", "aria-checked": String(profile.name === chosen), onclick: () => void chooseProfile(profile.name) },
      el("span", { class: "avatar", style: `--tile-h:${hueOf(profile.name)}`, text: initialOf(profile.name) }),
      el("span", { text: profile.name }),
      profile.name === chosen ? icon("check", "check") : el("span", { class: "menu-meta", text: uses ? `${uses} app${uses === 1 ? "" : "s"}` : "" }));
  }));
}
/** The main window's profile, for websites opened by address. It never moves a window that is already open. */
function chooseProfile(name) {
  closePopovers(true);
  state.browseProfile = name;
  renderChrome();
  restorePanel();
  announce(`Websites now open in the profile ${name}.`);
}

/* ---------- app profiles: each app holds its own, like a browser ---------- */

let appProfileApp = null;
function replaceShortcut(updated) {
  state.shortcuts = state.shortcuts.map((item) => (item.id === updated.id ? updated : item));
  if (state.app?.id === updated.id) state.app = updated;
  if (appProfileApp?.id === updated.id) appProfileApp = updated;
}
/** The picker next to an app: choosing a profile opens the app in it, in a window of its own. */
function openAppProfileMenu(item, anchor) {
  appProfileApp = item;
  $("#app-profile-pop-label").textContent = `Open ${item.name} with`;
  $("#app-profile-list").replaceChildren(...appProfiles(item).map((profile) => el("button", { class: "menu-item", role: "menuitem", type: "button", onclick: () => { closePopovers(true); void focusApp(item, anchor, profile.name); } },
    el("span", { class: "avatar", style: `--tile-h:${hueOf(profile.name)}`, text: initialOf(profile.name) }),
    el("span", { text: profile.name }),
    profile.id === item.profileId ? el("span", { class: "menu-meta", text: "default" }) : null)));
  openPopover(appProfilePop, anchor, "start");
}
const appProfileDialog = $("#app-profile-dialog");
function renderAppProfileRows() {
  const item = appProfileApp;
  $("#app-profile-title").textContent = `Profiles of ${item.name}`;
  const held = appProfiles(item);
  $("#app-profile-rows").replaceChildren(...held.map((profile) => {
    const isDefault = profile.id === item.profileId;
    return el("li", {},
      el("span", { class: "avatar", style: `--tile-h:${hueOf(profile.name)}`, text: initialOf(profile.name) }),
      el("strong", { text: profile.name }),
      isDefault ? el("small", { text: "default" }) : el("button", { class: "btn btn-quiet", type: "button", "aria-label": `Make ${profile.name} the default of ${item.name}`, onclick: () => void changeAppProfiles("update_shortcut", { id: item.id, profile: profile.name }) }, "Make default"),
      el("button", { class: "btn btn-quiet-danger", type: "button", ...(held.length < 2 ? { disabled: "" } : {}), "aria-label": `Remove ${profile.name} from ${item.name}`, onclick: () => void changeAppProfiles("remove_app_profile", { id: item.id, profileId: profile.id }) }, "Remove"));
  }));
}
function openAppProfileDialog(item, trigger) {
  appProfileApp = item;
  $("#app-profile-name").value = "";
  setStatus($("#app-profile-status"), "");
  renderAppProfileRows();
  void openDialog(appProfileDialog, trigger, $("#app-profile-name"));
}
/** Runs one change of an app's profile list, then redraws. The windows that are open keep their profile. */
async function changeAppProfiles(command, args) {
  try {
    replaceShortcut(await invoke(command, args));
    state.profiles = await invoke("list_profiles");
  } catch (error) { setStatus($("#app-profile-status"), messageOf(error), true); return; }
  setStatus($("#app-profile-status"), "");
  renderAppProfileRows();
  renderShortcuts();
}
$("#app-profile-cancel").addEventListener("click", () => appProfileDialog.close());
$("#app-profile-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const name = $("#app-profile-name").value.trim();
  if (!name) { setStatus($("#app-profile-status"), "Enter a profile name.", true); return; }
  await changeAppProfiles("add_app_profile", { id: appProfileApp.id, name });
  $("#app-profile-name").value = "";
});
$("#menu-app-profiles").addEventListener("click", () => { closeMenu(); if (state.app) openAppProfileDialog(state.app, menuButton); });
async function setAddressBar(on) {
  if (!state.app) return;
  try {
    const updated = await invoke("update_shortcut", { id: state.app.id, showAddressBar: on });
    state.shortcuts = state.shortcuts.map((item) => (item.id === updated.id ? updated : item));
    state.app = updated;
  } catch (error) { toast(messageOf(error)); return; }
  renderShortcuts();
  if (on) { address.focus(); address.select(); }
  announce(on ? "Address bar shown for this app." : "Address bar hidden for this app.");
}

/* ---------- dialogs ---------- */

async function openDialog(dialog, trigger, focusTarget) {
  dialog._trigger = trigger || document.activeElement;
  await safe("hide_active_panel");
  dialog.showModal();
  if (focusTarget) focusTarget.focus();
}
for (const dialog of document.querySelectorAll("dialog")) {
  dialog.addEventListener("close", () => {
    restorePanel();
    // The event arrives after the dialog is gone: a field the user already moved to keeps its focus.
    const held = document.activeElement;
    if (held && held !== document.body && !dialog.contains(held)) return;
    const trigger = dialog._trigger;
    if (trigger && trigger.isConnected && trigger.offsetParent !== null) trigger.focus();
    else menuButton.focus();
  });
  // Tapping the backdrop closes the dialog (useful for bottom sheets).
  dialog.addEventListener("click", (event) => { if (event.target === dialog && dialog.id !== "ask-dialog") dialog.close(); });
}

/* profiles dialog: list and create; from the profile popover a new profile is also applied */
const profileDialog = $("#profile-dialog");
function renderProfileRows() {
  $("#profile-rows").replaceChildren(...state.profiles.map((profile) => {
    const uses = state.shortcuts.filter((item) => item.profileId === profile.id).length;
    return el("li", {}, el("span", { class: "avatar", style: `--tile-h:${hueOf(profile.name)}`, text: initialOf(profile.name) }), el("strong", { text: profile.name }), el("small", { text: uses ? `${uses} app${uses === 1 ? "" : "s"}` : "no apps" }));
  }));
}
function openProfileDialog(trigger, target) {
  state.profileTarget = target;
  $("#profile-name").value = "";
  setStatus($("#profile-status"), "");
  renderProfileRows();
  void openDialog(profileDialog, trigger, $("#profile-name"));
}
$("#profile-new").addEventListener("click", () => { closeMenu(); openProfileDialog(profileChip, "apply"); });
$("#profile-cancel").addEventListener("click", () => profileDialog.close());
$("#profile-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const name = $("#profile-name").value.trim();
  if (!name) { setStatus($("#profile-status"), "Enter a profile name.", true); return; }
  try {
    const created = await invoke("create_profile", { name });
    state.profiles.push(created);
    const apply = state.profileTarget === "apply";
    profileDialog.close();
    if (apply) await chooseProfile(created.name); else renderChrome();
  } catch (error) { setStatus($("#profile-status"), messageOf(error), true); }
});

/* ---------- servers (apps) ---------- */

const serverDialog = $("#server-dialog");
const serverUrl = $("#server-url");
const serverName = $("#server-name");
const presetChip = $("#preset-wick");

async function loadShortcuts() {
  try { state.shortcuts = await invoke("list_shortcuts"); }
  catch (error) { state.shortcuts = []; announce(`Could not load servers: ${messageOf(error)}`); }
  renderShortcuts();
}
function renderShortcuts() {
  if (state.app) state.app = state.shortcuts.find((item) => item.id === state.app.id) || null;
  const grid = $("#shortcuts");
  const count = $("#shortcut-count");
  count.hidden = state.shortcuts.length === 0;
  count.textContent = String(state.shortcuts.length);
  $("#shortcuts-empty").hidden = state.shortcuts.length > 0;
  const cards = state.shortcuts.map((item) => {
    const badges = [el("span", { class: "badge", text: profileName(item.profileId), title: `Profile: ${profileName(item.profileId)}` })];
    if (item.fullscreen) badges.push(el("span", { class: "card-fs", title: "Opens in fullscreen" }, icon("expand")));
    const accent = safeColor(item.themeColor);
    const open = el("button", { class: `card-open${accent ? " is-app" : ""}`, type: "button", style: accent ? `--app-accent:${accent}` : "", title: `${item.name} — ${item.kind === "native" && item.native ? item.native.exePath : item.url}`, "aria-label": `Open ${item.name}, profile ${profileName(item.profileId)}`, onclick: (event) => void focusApp(item, event.currentTarget) },
      tileFor(item),
      el("span", { class: "card-text" }, el("span", { class: "card-name", text: item.name }), el("span", { class: "card-meta" }, ...badges)));
    const remove = el("button", { class: "icon-btn card-remove", type: "button", "aria-label": `Remove ${item.name}`, title: "Remove", onclick: () => removeShortcut(item) }, icon("trash"));
    // Native desktop apps have no profile; a web app opens with any of its own.
    const profiles = item.kind === "native" ? null : el("button", { class: "icon-btn card-profiles", type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": `Open ${item.name} with a profile`, title: "Open with a profile", onclick: (event) => openAppProfileMenu(item, event.currentTarget) }, icon("user"));
    return el("li", { class: "card", "data-part": "card" }, open, profiles, remove);
  });
  const add = el("button", { class: "card-open", type: "button", onclick: (event) => openServerDialog(event.currentTarget) }, icon("plus"), el("span", { text: "Add server" }));
  grid.replaceChildren(...cards, el("li", { class: "card card-add" }, add));
  renderChrome();
}
/** Focuses an app: its existing panel when it has one, never a duplicate. */
async function focusApp(item, trigger, profile) {
  closePopovers(true);
  const before = state.app;
  state.app = item;
  state.unread.delete(item.id);
  address.value = item.url;
  setLoading(true);
  renderChrome();
  await run(item.url || item.name, async () => {
    // `profile` is one of the app's own; without it the app's default opens. Opening never edits the app.
    state.panelLabel = await invoke("open_shortcut", profile ? { id: item.id, profile } : { id: item.id });
    await applyBehaviors("open", item);
  }, { id: item.id, profile });
  if (state.view !== "panel" && state.view !== "error") { state.app = before; renderChrome(); trigger?.focus?.(); }
}
async function removeShortcut(item) {
  try {
    await invoke("delete_shortcut", { id: item.id });
    state.shortcuts = state.shortcuts.filter((other) => other.id !== item.id);
    renderShortcuts();
    announce(`${item.name} removed.`);
  } catch (error) { announce(`Could not remove ${item.name}: ${messageOf(error)}`); }
}
/** Writes an OS shortcut that launches DockPanda straight into this app. */
async function createDesktopShortcut(item) {
  try {
    const where = await invoke("create_desktop_shortcut", { id: item.id });
    toast(typeof where === "string" && where ? where : "Desktop shortcut created.", "ok");
  } catch (error) { toast(messageOf(error)); }
}

function setPreset(on) {
  state.preset = on;
  presetChip.setAttribute("aria-pressed", String(on));
  $("#preset-hint").hidden = !on;
  serverUrl.placeholder = on ? "https://wick.example.com" : "https://example.com";
  if (on) { serverName.value = "wick"; state.nameEdited = true; serverUrl.focus(); }
}
/* ---------- Add server: Desktop app tab ---------- */

state.serverTab = "web";
state.native = { apps: [], app: null, window: null };
function setServerTab(tab) {
  state.serverTab = tab;
  for (const button of document.querySelectorAll("#server-tabs .seg-btn")) button.setAttribute("aria-selected", String(button.dataset.tab === tab));
  for (const pane of document.querySelectorAll("#server-form [data-pane]")) {
    // The preset hint and desktop-shortcut row keep their own visibility rules.
    pane.hidden = pane.dataset.pane !== tab || (tab === "web" && pane.id === "preset-hint" && !state.preset) || (pane.id === "server-desktop-row" && state.mobile);
  }
  $("#server-save-open").dataset.mode = "open";
  if (tab === "native") void loadNativeApps();
}
$("#server-tabs").addEventListener("click", (event) => {
  const button = event.target.closest(".seg-btn");
  if (button) setServerTab(button.dataset.tab);
});
$("#native-refresh").addEventListener("click", () => void loadNativeApps());
function pickItem(title, note, selected, onclick) {
  return el("button", { class: "pick", type: "button", role: "option", "aria-selected": String(selected), onclick }, el("strong", { text: title }), el("small", { text: note }));
}
async function loadNativeApps() {
  const status = $("#native-status");
  state.native = { apps: [], app: null, window: null };
  $("#native-apps").replaceChildren();
  $("#native-windows").replaceChildren();
  $("#native-windows-head").hidden = true;
  $("#native-title-field").hidden = true;
  setStatus(status, "Looking for running apps…");
  try {
    const apps = await invoke("list_native_apps");
    state.native.apps = apps;
    setStatus(status, apps.length ? "" : "No running desktop apps with a window were found. Start one and press Refresh.");
    renderNativeApps();
  } catch (error) { setStatus(status, messageOf(error), true); }
}
function renderNativeApps() {
  $("#native-apps").replaceChildren(...state.native.apps.map((app) => pickItem(
    app.name, `${app.windowCount} window${app.windowCount === 1 ? "" : "s"} · ${app.exePath}`, state.native.app?.id === app.id,
    () => void chooseNativeApp(app))));
}
async function chooseNativeApp(app) {
  const status = $("#native-status");
  state.native.app = app;
  state.native.window = null;
  renderNativeApps();
  if (!state.nameEdited) serverName.value = app.name.replace(/\.exe$/i, "");
  try {
    const windows = await invoke("list_native_windows", { appId: app.id });
    state.native.windows = windows;
    state.native.window = windows[0] || null;
    setStatus(status, "");
    renderNativeWindows();
  } catch (error) { setStatus(status, messageOf(error), true); }
}
function renderNativeWindows() {
  const windows = state.native.windows || [];
  $("#native-windows-head").hidden = windows.length === 0;
  $("#native-title-field").hidden = windows.length === 0;
  $("#native-windows").replaceChildren(...windows.map((window) => pickItem(
    window.title || "(untitled)", window.class, state.native.window?.id === window.id,
    () => { state.native.window = window; $("#native-title").value = windows.length > 1 ? window.title : ""; renderNativeWindows(); })));
  $("#native-title").value = windows.length > 1 && state.native.window ? state.native.window.title : "";
}

function openServerDialog(trigger) {
  closeMenu();
  $("#server-form").reset();
  resetManifestDraft();
  setServerTab("web");
  state.nameEdited = false;
  setPreset(false);
  setStatus($("#server-status"), "");
  fillProfiles($("#server-profile"), state.browseProfile);
  $("#server-fullscreen").checked = false;
  serverIsolated.checked = false;
  $("#server-desktop").checked = true;
  $("#server-desktop-row").hidden = state.mobile;
  $("#server-address").checked = false;
  $("#server-profile").disabled = false;
  resetInspection();
  void openDialog(serverDialog, trigger, serverUrl);
  if (address.value && state.app === null && state.view === "panel") {
    try { serverUrl.value = normalizeUrl(address.value); prefillName(); void inspectServer(); } catch { /* keep empty */ }
  }
}
function fillProfiles(select, selected) {
  select.replaceChildren(...state.profiles.map((item) => el("option", { value: item.name, text: item.name })));
  if ([...select.options].some((option) => option.value === selected)) select.value = selected;
}

/* ---------- inspecting a site (manifest, icon, colors) ---------- */

const serverIsolated = $("#server-isolated");
const appPreview = $("#app-preview");
let inspectSeq = 0;

function resetInspection() {
  inspectSeq += 1;
  state.inspection = null;
  state.inspecting = null;
  renderInspection();
}
function renderInspection(busy = false) {
  const found = state.inspection && state.inspection.found;
  appPreview.hidden = !busy && !state.inspection;
  appPreview.classList.toggle("is-busy", busy);
  const accent = found && safeColor(found.themeColor);
  if (accent) appPreview.style.setProperty("--app-accent", accent); else appPreview.style.removeProperty("--app-accent");
  const src = found && safeIcon(found.icon);
  $("#app-preview-icon").replaceChildren(src ? el("img", { src, alt: "" }) : icon("globe"));
  if (busy) { $("#app-preview-name").textContent = "Checking the site…"; $("#app-preview-note").textContent = "Looking for its name and icon."; return; }
  if (!state.inspection) return;
  if (!found) {
    $("#app-preview-name").textContent = "Could not read the site";
    $("#app-preview-note").textContent = `${state.inspection.error.replace(/\.?$/, ".")} You can still add it.`;
  } else {
    $("#app-preview-name").textContent = found.name;
    $("#app-preview-note").textContent = found.hasManifest ? `Web app${found.display ? ` · ${found.display}` : ""}${src ? "" : " · no icon found"}` : `Plain website${src ? "" : " · no icon found"}`;
  }
}
/** A bare site address opens at the app's own start page when it is on the same origin. */
function appStartUrl(url, found) {
  try {
    const typed = new URL(url);
    const start = found && found.startUrl ? new URL(found.startUrl) : null;
    if (start && start.origin === typed.origin && typed.pathname === "/" && !typed.search && !typed.hash) return start.href;
  } catch { /* keep what was typed */ }
  return url;
}
async function inspectServer() {
  let url;
  try { url = normalizeUrl(serverUrl.value); } catch { return; }
  if (state.inspection && state.inspection.requested === url) return;
  const seq = ++inspectSeq;
  renderInspection(true);
  const task = (async () => {
    let result;
    try { result = { requested: url, found: await invoke("inspect_app", { url }) }; }
    catch (error) { result = { requested: url, found: null, error: messageOf(error) }; }
    if (seq !== inspectSeq) return;
    state.inspection = result;
    const found = result.found;
    if (found) {
      if (!state.nameEdited && found.name) serverName.value = found.name.slice(0, 128);
    }
    renderInspection();
  })();
  state.inspecting = task;
  await task;
  if (state.inspecting === task) state.inspecting = null;
}
serverUrl.addEventListener("blur", () => { void inspectServer(); });
serverUrl.addEventListener("input", () => { if (state.inspection || state.inspecting) resetInspection(); });
serverUrl.addEventListener("keydown", (event) => {
  // First Enter looks the site up; Enter again (nothing changed) saves.
  if (event.key !== "Enter" || event.isComposing) return;
  let url;
  try { url = normalizeUrl(serverUrl.value); } catch { return; }
  if (state.inspection && state.inspection.requested === url) return;
  event.preventDefault();
  void inspectServer();
});
serverIsolated.addEventListener("change", () => { $("#server-profile").disabled = serverIsolated.checked; });
function prefillName() { if (!state.nameEdited) serverName.value = hostOf(serverUrl.value.includes("://") ? serverUrl.value : `https://${serverUrl.value}`); }
serverUrl.addEventListener("input", prefillName);
serverName.addEventListener("input", () => { state.nameEdited = serverName.value.trim() !== ""; });
presetChip.addEventListener("click", () => setPreset(!state.preset));
$("#server-cancel").addEventListener("click", () => serverDialog.close());
$("#start-add").addEventListener("click", (event) => openServerDialog(event.currentTarget));

$("#server-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const status = $("#server-status");
  const buttons = [...document.querySelectorAll("#server-form .dlg-actions button")];
  const mode = (event.submitter && event.submitter.dataset.mode) || "open";
  if (state.serverTab === "native") {
    const picked = state.native.app;
    if (!picked || !state.native.window) { setStatus($("#native-status"), "Pick a running app and a window first.", true); return; }
    buttons.forEach((button) => { button.disabled = true; });
    try {
      const created = await invoke("create_native_shortcut", {
        name: serverName.value.trim() || picked.name,
        exePath: picked.exePath,
        windowTitle: $("#native-title").value.trim() || undefined,
      });
      state.shortcuts.push(created);
      renderShortcuts();
      serverDialog.close();
      announce(`${created.name} saved.`);
      if (mode === "open") await focusApp(created, null);
    } catch (error) { setStatus($("#native-status"), messageOf(error), true); }
    finally { buttons.forEach((button) => { button.disabled = false; }); }
    return;
  }
  let url;
  try { url = normalizeUrl(serverUrl.value); } catch (error) { setStatus(status, messageOf(error), true); serverUrl.focus(); return; }
  const name = serverName.value.trim() || hostOf(url);
  buttons.forEach((button) => { button.disabled = true; });
  try {
    if (state.inspecting) await state.inspecting;
    const found = state.inspection && state.inspection.requested === url ? state.inspection.found : null;
    let created;
    if (state.manifestTouched) {
      const checked = await addEditor.check();
      if (!checked) { $("#manifest-advanced").open = true; setStatus(status, "Fix the manifest first.", true); return; }
      const manifest = { ...checked.value };
      if (found && found.icon && !manifest.icon) manifest.icon = found.icon;
      if (found && found.themeColor && !manifest.themeColor) manifest.themeColor = found.themeColor;
      const id = await invoke("create_from_manifest", { manifest });
      state.profiles = await invoke("list_profiles");
      state.shortcuts = await invoke("list_shortcuts");
      created = state.shortcuts.find((item) => item.id === id);
    } else {
      const isolated = serverIsolated.checked;
      created = await invoke("create_shortcut", {
        name, url: appStartUrl(url, found),
        profile: isolated ? undefined : $("#server-profile").value,
        fullscreen: $("#server-fullscreen").checked,
        icon: found && found.icon ? found.icon : undefined,
        themeColor: found && found.themeColor ? found.themeColor : undefined,
        standalone: true,
        showAddressBar: $("#server-address").checked,
        isolated,
      });
      state.shortcuts.push(created);
      if (isolated) state.profiles = await invoke("list_profiles");
    }
    renderShortcuts();
    serverDialog.close();
    announce(`${created.name} saved.`);
    if ($("#server-desktop").checked && !state.mobile) await createDesktopShortcut(created);
    if (mode === "open") await focusApp(created, null);
  } catch (error) { setStatus(status, messageOf(error), true); }
  finally { buttons.forEach((button) => { button.disabled = false; }); }
});

/* ---------- offline copy: the app opened from its cached start page while the server does not answer ---------- */

/** "Offline copy · Connecting…" in the header while the page in front is a copy; the host swaps the live page back in. */
function renderOfflineBadge() {
  const copy = state.view === "panel" ? state.copies.get(state.panelLabel) : null;
  const badge = $("#offline-badge");
  badge.hidden = !copy;
  if (!copy) return;
  const offline = copy.state === "offline";
  $("#offline-badge-text").textContent = offline ? "Offline copy · You are offline" : "Offline copy · Connecting…";
  badge.dataset.state = copy.state;
  badge.title = `${copy.hint || "Check your VPN connection or the server."} Click to try now.`;
}
listen("panel-snapshot", ({ payload }) => {
  const first = !state.copies.has(payload.windowId);
  state.copies.set(payload.windowId, { state: payload.state, hint: payload.hint });
  renderOfflineBadge();
  if (first) announce("Showing an offline copy of the app. Connecting…");
});
listen("panel-live", ({ payload }) => {
  state.copies.delete(payload.windowId);
  renderOfflineBadge();
  announce("Back online.");
});
async function tryServerNow() {
  const label = state.panelLabel;
  if (!label || !state.copies.has(label)) return;
  await safe("reconnect_snapshot", { panel: label });
}
$("#offline-badge").addEventListener("click", () => { void tryServerNow(); });
window.addEventListener("online", () => { void tryServerNow(); });
$("#menu-clear-offline").addEventListener("click", async () => {
  closePopovers(false);
  if (!state.app) return;
  try {
    const freed = await invoke("clear_offline_cache", { profile: profileName(state.app.profileId) });
    toast(freed > 0 ? `Offline cache cleared (${formatBytes(freed)}).` : "Offline cache was already empty.", "ok");
  } catch (error) { toast(messageOf(error)); }
});
function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/* ---------- this site: the menu toggle for the page's single decision ---------- */

const siteHost = (origin) => { try { return new URL(origin).host; } catch { return origin; } };
let siteOrigin = "";
let sitePolicy = null;
/** Shows "This site: Allowed / Blocked" for the page that is open, once the user has decided about it. */
async function refreshSite() {
  siteOrigin = "";
  sitePolicy = null;
  if (state.view === "panel") {
    try {
      siteOrigin = new URL(address.value).origin;
      sitePolicy = await invoke("site_policy", { origin: siteOrigin });
    } catch { sitePolicy = null; }
  }
  const item = $("#menu-site");
  item.hidden = !sitePolicy;
  if (!sitePolicy) return;
  const allowed = sitePolicy === "allow";
  item.setAttribute("aria-checked", String(allowed));
  $("#menu-site-label").textContent = `This site: ${siteHost(siteOrigin)}`;
  $("#menu-site-state").textContent = allowed ? "Allowed" : "Blocked";
}
$("#menu-site").addEventListener("click", async () => {
  closePopovers(false);
  if (!sitePolicy) return;
  const block = sitePolicy === "allow";
  try {
    await invoke("set_site_policy", { origin: siteOrigin, block });
    await refreshSite();
    toast(`${siteHost(siteOrigin)} is now ${block ? "blocked" : "allowed"}. Reload the page to apply it.`, "ok");
  } catch (error) { toast(messageOf(error)); }
});
menuButton.addEventListener("click", () => { void refreshSite(); });
listen("panel-opened", () => { void refreshSite(); });
listen("panel-navigated", () => { void refreshSite(); });
let toastTimer;
function toast(text, kind = "error") {
  const node = $("#toast");
  node.textContent = text;
  node.classList.toggle("ok", kind === "ok");
  node.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { node.hidden = true; }, 6000);
}

/* ---------- permission card: Allow or Deny once ---------- */

const askDialog = $("#ask-dialog");
const askStatus = $("#ask-status");
let askRequest = null;
let askTimer;
function showAsk(prompt) {
  if (!prompt || (askRequest && askRequest.requestId === prompt.requestId)) return;
  askRequest = prompt;
  const host = siteHost(prompt.origin);
  const icon = $("#ask-icon");
  icon.textContent = initialOf(host);
  icon.style.setProperty("--tile-h", hueOf(prompt.origin));
  $("#ask-title").textContent = `${host} wants to use DockPanda`;
  $("#ask-origin").textContent = prompt.origin;
  setStatus(askStatus, "");
  $("#ask-allow").disabled = false;
  $("#ask-deny").disabled = false;
  void openDialog(askDialog, document.activeElement, $("#ask-deny"));
  // The card expires on its own; close it when it is no longer waiting.
  clearInterval(askTimer);
  askTimer = setInterval(async () => {
    const current = await safe("pending_ask");
    if (!current || current.requestId !== askRequest?.requestId) closeAsk();
  }, 3000);
  announce(`${host} wants to use DockPanda. Choose Allow or Don't allow.`);
}
function closeAsk() {
  clearInterval(askTimer);
  askRequest = null;
  if (askDialog.open) askDialog.close();
}
async function answerAsk(allow) {
  if (!askRequest) return;
  const host = siteHost(askRequest.origin);
  $("#ask-allow").disabled = true;
  $("#ask-deny").disabled = true;
  try {
    await invoke("resolve_ask", { requestId: askRequest.requestId, allow });
    closeAsk();
    toast(allow ? `${host} is allowed.` : `${host} is blocked.`, allow ? "ok" : "error");
    void refreshSite();
  } catch (error) {
    $("#ask-allow").disabled = false;
    $("#ask-deny").disabled = false;
    setStatus(askStatus, messageOf(error), true);
    if (/unknown request/.test(messageOf(error))) setTimeout(closeAsk, 1500);
  }
}
$("#ask-allow").addEventListener("click", () => answerAsk(true));
$("#ask-deny").addEventListener("click", () => answerAsk(false));
// The card needs an answer: Escape and the backdrop do not dismiss it.
askDialog.addEventListener("cancel", (event) => event.preventDefault());
listen("permission-requested", ({ payload }) => {
  console.info("[dockpanda] permission request", payload && payload.origin);
  toast(`Permission request from ${siteHost(payload.origin)}`, "ok");
  showAsk(payload);
});

/* ---------- About and updates ---------- */

const aboutDialog = $("#about-dialog");
const updateStatus = $("#update-status");
const installButton = $("#update-install");
const checkButton = $("#update-check");
const reinstallButton = $("#update-reinstall");
const formatSize = (bytes) => (bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`);
const osNames = { windows: "Windows", macos: "macOS", linux: "Linux", android: "Android", ios: "iOS" };
let updateInfo = null;
let installing = false;
let appInfo = null;
let reinstallTimer;

function showUpdateDot(info) {
  updateInfo = info && info.available ? info : null;
  const on = Boolean(updateInfo);
  $("#menu-button-dot").hidden = !on;
  $("#menu-update-dot").hidden = !on;
  $("#menu-update-label").textContent = on ? `Update to ${updateInfo.latest}` : "Check for updates";
  if (on && aboutDialog.open && !installing) renderUpdate(updateInfo, `DockPanda ${updateInfo.latest} is ready. Your servers and profiles stay as they are.`);
}
function renderUpdate(info, message) {
  const available = Boolean(info && info.available);
  $("#update-versions").hidden = !available;
  if (available) {
    $("#update-current").textContent = info.current;
    $("#update-latest").textContent = info.latest;
    $("#update-size").textContent = info.size ? formatSize(info.size) : "";
  }
  const notes = $("#update-notes");
  notes.hidden = !(available && info.notes);
  notes.textContent = available ? info.notes : "";
  $("#update-message").textContent = message;
  installButton.hidden = !available;
  installButton.disabled = false;
  installButton.textContent = "Update now";
  $("#update-progress").hidden = true;
}
function resetReinstall() {
  clearTimeout(reinstallTimer);
  reinstallButton.textContent = "Reinstall this version";
  reinstallButton.dataset.armed = "false";
}
async function openAboutDialog(check) {
  installing = false;
  resetReinstall();
  setStatus(updateStatus, "");
  appInfo = (await safe("app_info")) || appInfo;
  $("#about-version").textContent = appInfo ? `Version ${appInfo.version}` : "A desktop launcher for your web apps";
  $("#about-platform").textContent = appInfo ? [osNames[appInfo.os] || appInfo.os, appInfo.arch, appInfo.commit && `build ${appInfo.commit}`, appInfo.buildDate].filter(Boolean).join(" · ") : "";
  const mobile = appInfo && ["android", "ios"].includes(appInfo.os);
  reinstallButton.hidden = Boolean(mobile);
  if (updateInfo) renderUpdate(updateInfo, `DockPanda ${updateInfo.latest} is ready. Your servers and profiles stay as they are.`);
  else renderUpdate(null, "Check for updates to see if a newer version is out.");
  await openDialog(aboutDialog, menuButton, check ? checkButton : $("#about-close"));
  if (check) void checkForUpdates();
}
async function checkForUpdates() {
  if (installing) return;
  checkButton.disabled = true;
  setStatus(updateStatus, "");
  renderUpdate(null, "Checking for updates…");
  try {
    const info = await invoke("check_update");
    showUpdateDot(info);
    if (info.available) renderUpdate(info, `DockPanda ${info.latest} is ready. Your servers and profiles stay as they are.`);
    else renderUpdate(info, `DockPanda ${info.current} is up to date.`);
  } catch (error) {
    renderUpdate(null, "Could not check for updates.");
    setStatus(updateStatus, messageOf(error), true);
  }
  checkButton.disabled = false;
}
/** Downloads the verified installer. `reinstall` fetches the running version again instead of a newer one. */
async function installUpdate(reinstall = false) {
  if (installing || (!reinstall && !updateInfo)) return;
  installing = true;
  resetReinstall();
  for (const button of [installButton, checkButton, reinstallButton]) button.disabled = true;
  if (!reinstall) installButton.textContent = "Updating…";
  $("#update-bar").removeAttribute("value");
  $("#update-progress-text").textContent = "Starting download…";
  $("#update-progress").hidden = false;
  setStatus(updateStatus, "");
  try {
    const outcome = await invoke("install_update", { reinstall });
    if (outcome.action === "restarting") {
      $("#update-message").textContent = "Installing. DockPanda will close and start again.";
    } else if (outcome.action === "installerOpened") {
      $("#update-message").textContent = "The installer is open. Finish it, then start DockPanda again.";
      installButton.hidden = true;
    } else if (outcome.action === "openPage") {
      $("#update-message").textContent = "Opening the download page. Install the APK from there.";
      installButton.hidden = true;
      aboutDialog.close();
      await openAddress(outcome.url, address);
    }
    $("#update-progress").hidden = true;
  } catch (error) {
    installButton.textContent = reinstall ? "Update now" : "Try again";
    $("#update-progress").hidden = true;
    setStatus(updateStatus, messageOf(error), true);
  }
  for (const button of [installButton, checkButton, reinstallButton]) button.disabled = false;
  installing = false;
}
$("#menu-update").addEventListener("click", () => { closeMenu(); void openAboutDialog(true); });
checkButton.addEventListener("click", () => void checkForUpdates());
installButton.addEventListener("click", () => void installUpdate(false));
// Reinstalling closes DockPanda, so it asks once more.
reinstallButton.addEventListener("click", () => {
  if (reinstallButton.dataset.armed !== "true") {
    reinstallButton.dataset.armed = "true";
    reinstallButton.textContent = "Click again to reinstall";
    reinstallTimer = setTimeout(resetReinstall, 4000);
    return;
  }
  void installUpdate(true);
});
for (const button of aboutDialog.querySelectorAll("[data-link]")) {
  button.addEventListener("click", () => {
    if (!appInfo) return;
    const repo = appInfo.repoUrl;
    const [, owner, name] = repo.match(/github\.com\/([^/]+)\/([^/]+)/) || [];
    const targets = {
      notes: `${repo}/releases/tag/v${appInfo.version}`,
      docs: owner ? `https://${owner}.github.io/${name}/` : repo,
      source: repo,
    };
    // Opens in a DockPanda page, never in this shell's own window.
    aboutDialog.close();
    void openAddress(targets[button.dataset.link], address);
  });
}
aboutDialog.addEventListener("close", resetReinstall);
listen("update-progress", ({ payload }) => {
  const { received, total } = payload;
  const bar = $("#update-bar");
  if (total > 0) { bar.max = total; bar.value = received; } else bar.removeAttribute("value");
  $("#update-progress-text").textContent = total > 0 ? `Downloading ${formatSize(received)} of ${formatSize(total)}` : `Downloading ${formatSize(received)}`;
});
listen("update-available", ({ payload }) => showUpdateDot(payload));
void safe("pending_update").then((info) => { if (info) showUpdateDot(info); });
void safe("pending_ask").then((prompt) => { if (prompt) showAsk(prompt); });

/* ---------- global keys ---------- */

document.addEventListener("keydown", (event) => {
  // Always available, before any manifest shortcut (a manifest cannot take them away): F11 brings every hidden
  // part back, Alt+F opens the menu.
  if (event.key === "F11" && !event.ctrlKey && !event.altKey && !event.metaKey) { event.preventDefault(); void runEscapeHatch(); return; }
  if (event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && event.key.toLowerCase() === "f") { event.preventDefault(); void openMenuFromKeyboard(); return; }
  // Keys the focused app's manifest binds. Bare keys are left alone inside text fields.
  if (state.app && state.app.manifest && !dialogOpen() && !event.defaultPrevented) {
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(event.target.tagName) || event.target.isContentEditable;
    const action = typing && !(event.ctrlKey || event.altKey || event.metaKey) ? null : actionFor(event, declared.shortcuts, /Mac|iPhone|iPad/.test(navigator.platform));
    if (action) { event.preventDefault(); void runAppAction(action); return; }
  }
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "l") {
    event.preventDefault();
    if (state.app && !state.app.showAddressBar) void setAddressBar(true);
    else if (!$("#address-form").hidden) { address.focus(); address.select(); }
    else { homeAddress.focus(); homeAddress.select(); }
  }
  if (event.key === "Escape" && !openPop && !dialogOpen() && state.fullscreen) void setFullscreen(false);
});

/* ---------- app manifest: auto-hide, shortcut keys, editors ---------- */

/**
 * Behaviour registry, keyed by manifest field path. A field is wired to a behaviour here;
 * a field with no entry is only stored and exposed through the SDK (manifest.get), and still
 * shows up in the generated form and the editor, because those come from the schema.
 * `render` runs whenever the chrome is drawn, `open` once when the app is opened.
 */
const declared = { sidebar: false, header: false, hideWindowControls: false, hidePanelIcons: false, revealOnEdge: true, shortcuts: [], theme: null };
const BEHAVIORS = {
  "display.autoHideSidebar": { render: (value) => { declared.sidebar = value === true; } },
  "display.autoHideHeader": { render: (value) => { declared.header = value === true; } },
  "display.hideWindowControls": { render: (value) => { declared.hideWindowControls = value === true; } },
  "display.hidePanelIcons": { render: (value) => { declared.hidePanelIcons = value === true; } },
  "display.revealOnEdge": { render: (value) => { declared.revealOnEdge = value !== false; edge.setEnabled(declared.revealOnEdge); } },
  "display.fullscreen": { open: (value) => (value === true ? setFullscreen(true) : undefined) },
  "shortcuts": { render: (value) => { declared.shortcuts = Array.isArray(value) ? value : []; } },
  "theme": { render: (value) => { declared.theme = value && typeof value === "object" ? value : null; } },
};
const pathValue = (root, path) => path.split(".").reduce((node, key) => (node && typeof node === "object" ? node[key] : undefined), root);
function applyBehaviors(phase, app = state.app) {
  const manifest = app && app.manifest;
  return Promise.all(Object.entries(BEHAVIORS).map(([path, behavior]) => (behavior[phase] ? behavior[phase](manifest ? pathValue(manifest, path) : undefined, app) : undefined)));
}

// An app can hide the rail and the header (manifest display.autoHideSidebar / autoHideHeader).
// A thin strip (--edge-peek) stays. edge-reveal.js decides when a hidden part comes back (the pointer
// rests on the strip or in the hot zone beside it) and when it goes away (the pointer and focus have
// left it for a while, and no menu or dialog is open); this file feeds it events and draws the result.
const chrome = { appId: null, override: { sidebar: null, header: null }, reveal: { sidebar: false, header: false }, restored: false, frameless: false, maximized: false, sent: "", last: null, syncTimer: 0 };
const edge = createEdgeReveal({
  isBlocked: () => Boolean(openPop) || dialogOpen(),
  onChange: (part, shown) => { chrome.reveal[part] = shown; applyAppChrome(); },
});
function applyAppChrome() {
  const id = state.app ? state.app.id : null;
  if (id !== chrome.appId) {
    chrome.appId = id;
    chrome.override = { sidebar: null, header: null };
    chrome.reveal = { sidebar: false, header: false };
    chrome.restored = false;
    edge.reset();
  }
  const view = chromeState(chromeInputs());
  const body = document.body.classList;
  body.toggle("autohide-sidebar", view.sidebar.wanted);
  body.toggle("autohide-header", view.header.wanted);
  body.toggle("reveal-sidebar", view.sidebar.wanted && chrome.reveal.sidebar);
  body.toggle("reveal-header", view.header.wanted && chrome.reveal.header);
  body.toggle("window-controls-hidden", view.windowControls.hidden);
  body.toggle("panel-icons-hidden", view.panelIcons.hidden);
  body.toggle("custom-titlebar", chrome.frameless);
  $("#window-controls").hidden = !chrome.frameless;
  if (view.anyHidden) hintBars();
  reportChrome();
}
/** What chrome-state.js needs to know: the manifest flags, the toggles, the reveal, the window. */
function chromeInputs() {
  const flags = { autoHideHeader: declared.header, autoHideSidebar: declared.sidebar, hideWindowControls: declared.hideWindowControls, hidePanelIcons: declared.hidePanelIcons };
  return { declared: flags, override: chrome.override, reveal: chrome.reveal, restored: chrome.restored, fullscreen: state.fullscreen, frameless: chrome.frameless, mobile: state.mobile };
}
// The first time anything is hidden, say how to get it back. Remembered across runs.
const HINT_KEY = "dockpanda.barsHintShown";
let hinted = false;
function hintBars() {
  if (hinted) return;
  hinted = true;
  try {
    if (localStorage.getItem(HINT_KEY) === "1") return;
    localStorage.setItem(HINT_KEY, "1");
  } catch { /* storage is unavailable: it is said once per run */ }
  toast(HINT_TEXT, "ok");
}
/**
 * The host places panels from what the shell really draws, never from constants: it is told the rail
 * width, the header height and the bottom bar height the page uses right now (a thin strip while a bar is
 * hidden) and the pixel ratio it renders at. A bar that is revealed grows at once, so the panel gives the
 * room up before the bar slides in; a bar that hides gives the room back only once its slide has finished.
 */
let chromeProbes = null;
const chromeProbe = (axis, css) => {
  const node = el("div", { class: "chrome-probe", "aria-hidden": "true", style: `${axis}: ${css}` });
  document.body.append(node);
  return () => node.getBoundingClientRect()[axis];
};
function measureChrome() {
  chromeProbes ??= {
    rail: chromeProbe("width", "var(--rail-w)"),
    toolbar: chromeProbe("height", "calc(var(--toolbar-h) + var(--safe-top))"),
    bar: chromeProbe("height", "calc(var(--bar-h) + var(--safe-bottom))"),
  };
  return { rail: chromeProbes.rail(), toolbar: chromeProbes.toolbar(), bar: chromeProbes.bar(), scale: window.devicePixelRatio || 1 };
}
const slideMs = () => Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--edge-reveal-duration")) || 0;
function reportChrome() {
  const sizes = measureChrome();
  const key = `${sizes.rail}|${sizes.toolbar}|${sizes.bar}|${sizes.scale}`;
  clearTimeout(chrome.syncTimer);
  if (key === chrome.sent) return;
  const before = chrome.last;
  const send = () => { chrome.sent = key; chrome.last = sizes; void safe("set_chrome_layout", sizes); };
  const panelGrows = before && (sizes.rail < before.rail || sizes.toolbar < before.toolbar || sizes.bar < before.bar);
  if (panelGrows && slideMs() > 0) chrome.syncTimer = setTimeout(send, slideMs());
  else send();
}
window.addEventListener("resize", reportChrome);
const chromeNodes = { sidebar: $("#rail"), header: $("#toolbar") };
for (const [part, node] of Object.entries(chromeNodes)) {
  node.addEventListener("pointerenter", () => edge.pointer(part, "bar", true));
  node.addEventListener("pointerleave", () => edge.pointer(part, "bar", false));
  // Keyboard focus keeps a bar open; a button the pointer clicked (no focus ring) does not.
  node.addEventListener("focusin", (event) => edge.focus(part, event.target.matches(":focus-visible")));
  node.addEventListener("focusout", (event) => { if (!node.contains(event.relatedTarget)) edge.focus(part, false); });
}
// Hot zones: the pointer near the left edge (the bottom edge on narrow windows) or the top edge counts as
// being on the bar, so reaching for it does not take pixel precision. Only the shell page sees this: a panel
// drawn above the page keeps the pointer, which is why the strip itself always stays visible.
const narrowQuery = window.matchMedia("(max-width: 640px)");
const inZone = { sidebar: false, header: false };
function trackZones(event) {
  const next = {
    sidebar: narrowQuery.matches ? event.clientY >= window.innerHeight - ZONE_LEFT : event.clientX < ZONE_LEFT,
    header: event.clientY < ZONE_TOP,
  };
  for (const part of Object.keys(next)) if (next[part] !== inZone[part]) { inZone[part] = next[part]; edge.pointer(part, "zone", next[part]); }
}
document.addEventListener("pointermove", trackZones, { passive: true });
// The pointer leaving the window onto a page panel does not always reach the rail or the header.
document.documentElement.addEventListener("pointerleave", () => {
  for (const part of Object.keys(inZone)) { inZone[part] = false; edge.pointer(part, "zone", false); edge.pointer(part, "bar", false); }
});
function toggleChrome(part) {
  const current = chrome.override[part] ?? (part === "sidebar" ? declared.sidebar : declared.header);
  chrome.restored = false;
  chrome.override[part] = !current;
  chrome.reveal[part] = false;
  edge.hide(part);
  applyAppChrome();
}

/**
 * The escape hatch (F11): shows every hidden part for good, and hides them again on the next press. When
 * nothing can be hidden it is plain fullscreen. Keys reach the shell only while it has the focus: after
 * clicking into a page, a click on the thin edge strip brings the focus back.
 */
function runEscapeHatch() {
  const action = f11Action(chromeInputs());
  if (action === "fullscreen") return setFullscreen(null);
  chrome.restored = action === "restore";
  chrome.reveal = { sidebar: false, header: false };
  edge.reset();
  applyAppChrome();
}
/** Alt+F opens the menu even when the header and the panel icons are hidden: the header reveal brings the button back. */
async function openMenuFromKeyboard() {
  if (dialogOpen()) return;
  if (openPop && openPop.el === menu) return closePopovers(false, true);
  edge.reveal("header");
  await new Promise((resolve) => requestAnimationFrame(resolve));
  openPopover(menu, menuButton, "end");
}

/* ---------- window frame: custom title bar ---------- */

// On Windows the host starts the window without its frame and this header is the title bar. The host says
// whether it did (`frameless`), whether the option to go back to the system bar exists (`canCustomize`), and
// whether the window is maximized.
function showWindowState(info) {
  if (!info) return;
  chrome.frameless = Boolean(info.frameless);
  chrome.maximized = Boolean(info.maximized);
  const max = $("#wc-maximize");
  const label = chrome.maximized ? "Restore" : "Maximize";
  max.setAttribute("aria-label", label);
  max.title = label;
  max.querySelector("use").setAttribute("href", chrome.maximized ? "#i-wc-restore" : "#i-wc-max");
  $("#setting-titlebar").hidden = !info.canCustomize;
  applyAppChrome();
}
const windowAction = async (action) => showWindowState(await safe("shell_window", { action }));
$("#wc-minimize").addEventListener("click", () => void windowAction("minimize"));
$("#wc-maximize").addEventListener("click", () => void windowAction("toggleMaximize"));
$("#wc-close").addEventListener("click", () => void windowAction("close"));
// The empty parts of the header drag the window; a double click toggles maximize (as the system title bar does).
$("#toolbar").addEventListener("mousedown", (event) => {
  if (!chrome.frameless || event.button !== 0 || event.target.closest("button, a, input, select, textarea, form, [role=menuitem]")) return;
  if (document.body.classList.contains("autohide-header") && !document.body.classList.contains("reveal-header")) return; // only the thin strip is there
  event.preventDefault();
  void (event.detail === 2 ? windowAction("toggleMaximize") : safe("shell_window", { action: "drag" }));
});
let windowSync = 0;
window.addEventListener("resize", () => { clearTimeout(windowSync); windowSync = setTimeout(() => { if (chrome.frameless) void windowAction("state"); }, 150); });
void windowAction("state");

/** Runs an action of the focused app's manifest shortcuts. */
async function runAppAction(action) {
  const app = state.app;
  if (!app) return;
  if (action === "reload" || action === "back" || action === "forward") return navigate(action);
  if (action === "fullscreen") return setFullscreen(null);
  if (action === "toggleSidebar") return toggleChrome("sidebar");
  if (action === "toggleHeader") return toggleChrome("header");
  if (action === "focusAddress") {
    if (!app.showAddressBar) await setAddressBar(true);
    // A hidden header cannot take focus: bring it back first. It hides again when focus leaves it.
    edge.reveal("header");
    await new Promise((resolve) => requestAnimationFrame(resolve));
    address.focus(); address.select();
    return;
  }
  if (action === "openDevtools") {
    try { await invoke("open_devtools"); } catch { toast("Developer tools are not available in this build."); }
    return;
  }
  if (action.startsWith("navigate:")) {
    let target;
    try { target = new URL(action.slice("navigate:".length), app.url); } catch { return; }
    if (target.origin !== new URL(app.url).origin) return; // a manifest can never send an app elsewhere
    address.value = target.href;
    await run(target.href, () => invoke("open_web_window", { url: target.href, profile: profileName(app.profileId) }));
  }
}
listen("manifest-changed", () => { void loadShortcuts(); });

const debounced = (task, wait = 250) => { let timer = 0; return (...args) => { clearTimeout(timer); timer = setTimeout(() => task(...args), wait); }; };
const validateRemote = (manifest) => invoke("validate_manifest", { manifest });

/* Add server: Advanced -> manifest. The form and the JSON are generated from the schema
   (schema-form.js / schema-editor.js) and kept in sync with the simple fields above. */
let manifestTemplates = [];
let addEditor = null;
let editEditor = null;
function resetManifestDraft() {
  state.draft = null;
  state.manifestTouched = false;
  $("#manifest-advanced").open = false;
  $("#manifest-template").value = "";
  if (addEditor) addEditor.clear();
  void loadTemplates();
}
async function loadTemplates() {
  if (manifestTemplates.length) return;
  try { manifestTemplates = (await invoke("list_templates")).templates; } catch { return; }
  $("#manifest-template").append(...manifestTemplates.map((item) => el("option", { value: item.id, text: item.name, title: item.description })));
}
function draftFromForm() {
  const draft = state.draft ? structuredClone(state.draft) : { schema: "dockpanda.manifest/v1" };
  draft.name = serverName.value.trim();
  let start = serverUrl.value.trim();
  try { start = normalizeUrl(start); } catch { /* the validator reports it */ }
  draft.url = start;
  const display = draft.display && typeof draft.display === "object" ? draft.display : {};
  draft.display = { ...display, standalone: display.standalone ?? true, addressBar: $("#server-address").checked, fullscreen: $("#server-fullscreen").checked };
  if (serverIsolated.checked) { draft.isolated = true; delete draft.profile; } else { delete draft.isolated; draft.profile = $("#server-profile").value; }
  return draft;
}
function formFromDraft(draft) {
  if (typeof draft.name === "string") { serverName.value = draft.name; state.nameEdited = draft.name.trim() !== ""; }
  if (typeof draft.url === "string") serverUrl.value = draft.url;
  serverIsolated.checked = draft.isolated === true;
  const select = $("#server-profile");
  select.disabled = serverIsolated.checked;
  if (typeof draft.profile === "string" && [...select.options].some((option) => option.value === draft.profile)) select.value = draft.profile;
  const display = draft.display && typeof draft.display === "object" ? draft.display : {};
  $("#server-address").checked = display.addressBar === true;
  $("#server-fullscreen").checked = display.fullscreen === true;
}
function showDraft(draft) { state.draft = draft; if (addEditor) addEditor.setValue(draft); }
/** A simple field changed: the editor follows, but only once the section is open. */
function syncManifestFromForm() { if ($("#manifest-advanced").open) showDraft(draftFromForm()); }
$("#manifest-advanced").addEventListener("toggle", () => { if ($("#manifest-advanced").open && !state.draft) showDraft(draftFromForm()); });
for (const field of [serverUrl, serverName, serverIsolated, $("#server-profile"), $("#server-address"), $("#server-fullscreen")]) {
  field.addEventListener(field.type === "checkbox" || field.tagName === "SELECT" ? "change" : "input", syncManifestFromForm);
}
$("#manifest-template").addEventListener("change", (event) => {
  const picked = manifestTemplates.find((item) => item.id === event.target.value);
  if (!picked) return;
  const draft = structuredClone(picked.manifest);
  if (state.nameEdited && serverName.value.trim()) draft.name = serverName.value.trim();
  if (serverUrl.value.trim()) { try { draft.url = normalizeUrl(serverUrl.value); } catch { draft.url = serverUrl.value.trim(); } }
  state.manifestTouched = true;
  $("#manifest-advanced").open = true;
  formFromDraft(draft);
  showDraft(draft);
});

/* Edit manifest (three-dot menu): the whole manifest of one app */
const manifestDialog = $("#manifest-dialog");
let editing = null;
async function openManifestDialog(item, trigger) {
  if (editEditor) await editEditor.flush(); // a change from the last session of this dialog is stored first
  editing = item;
  editEditor.clear();
  $("#manifest-title").textContent = `Edit manifest: ${item.name}`;
  void openDialog(manifestDialog, trigger, $("#manifest-edit-editor .me-tab"));
  try { editEditor.setValue(await invoke("get_manifest", { id: item.id })); }
  catch (error) { editEditor.status.textContent = messageOf(error); editEditor.status.classList.add("is-error"); }
}
/** Autosave target: every change goes straight to the app; the dialog stays open. */
async function saveEditedManifest(manifest) {
  if (!editing) return;
  await invoke("set_manifest", { id: editing.id, manifest });
  state.profiles = await invoke("list_profiles");
  await loadShortcuts();
}
async function closeManifestDialog() { await editEditor.flush(); manifestDialog.close(); }
$("#manifest-form").addEventListener("submit", (event) => { event.preventDefault(); void editEditor.flush(); });
$("#manifest-cancel").addEventListener("click", () => void closeManifestDialog());
$("#manifest-close").addEventListener("click", () => void closeManifestDialog());
manifestDialog.addEventListener("close", () => { if (editEditor) void editEditor.flush(); }); // Escape closes it too

/** The editors are generated from the manifest schema the host serves (the same file the docs describe). */
async function startManifestEditors() {
  let schema;
  try { schema = await invoke("get_manifest_schema"); } catch { schema = null; }
  if (!schema || typeof schema !== "object") { $("#manifest-advanced").hidden = true; $("#menu-manifest").hidden = true; return; }
  addEditor = createManifestEditor($("#manifest-editor"), {
    schema, validate: validateRemote, jsonId: "manifest-json", statusId: "manifest-status", prefix: "add",
    onChange: (value) => { state.draft = value; state.manifestTouched = true; formFromDraft(value); },
  });
  editEditor = createManifestEditor($("#manifest-edit-editor"), { schema, validate: validateRemote, jsonId: "manifest-edit-json", statusId: "manifest-edit-status", prefix: "edit", autosave: saveEditedManifest });
}

/* ---------- start ---------- */

if (preview) $("#preview-note").hidden = false;
await startManifestEditors();
try { state.profiles = await invoke("list_profiles"); } catch { state.profiles = []; }
if (!state.profiles.length) state.profiles = [{ id: "default", name: "default" }];
await loadShortcuts();
setView("start");
if (window.matchMedia("(pointer: fine)").matches) homeAddress.focus();
