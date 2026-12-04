// DockPanda built-in shell. This page is local: remote web content never
// receives the Tauri command bridge, and the shell never fetches the loopback
// API (its origin is not paired) — everything goes through Tauri commands.

const $ = (selector) => document.querySelector(selector);
const stage = $("#stage");
const address = $("#address");
const profileSelect = $("#profile");
const profileMenuSelect = $("#profile-menu");
const live = $("#status");
const menu = $("#menu");
const menuButton = $("#menu-button");

const tauri = window.__TAURI__;
const preview = !(tauri && tauri.core && typeof tauri.core.invoke === "function");
const mock = preview ? await import("./preview.js") : null;
const invoke = preview ? mock.previewInvoke : (command, args) => tauri.core.invoke(command, args);
const listen = preview ? mock.previewListen : (name, handler) => tauri.event.listen(name, handler);

const state = { profiles: [], shortcuts: [], origins: [], view: "start", fullscreen: false, retry: null, preset: false, nameEdited: false, inspection: null, inspecting: null, standaloneTouched: false, app: null };

/* ---------- helpers ---------- */

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value);
  }
  node.append(...children);
  return node;
}
function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", "icon");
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

/* ---------- view state ---------- */

function setView(view) {
  state.view = view;
  stage.dataset.view = view;
  $("#error-state").hidden = view !== "error";
  $("#panel-preview").hidden = !(view === "panel" && preview);
}
function setLoading(on) {
  document.body.classList.toggle("is-loading", on);
  address.setAttribute("aria-busy", String(on));
  if (on) announce("Loading…");
}
function showError(url, error, retry) {
  state.retry = retry || null;
  $("#error-url").textContent = url || "";
  $("#error-message").textContent = messageOf(error);
  $("#error-retry").hidden = !retry;
  $("#error-dismiss").hidden = !state.hadPanel;
  setView("error");
  void safe("hide_active_panel");
  announce(`Could not open the page. ${messageOf(error)}`);
}
async function run(url, task) {
  setLoading(true);
  try {
    await task();
    if (state.view === "error") setView("panel");
    announce("Page opened.");
  } catch (error) {
    showError(url, error, () => run(url, task));
  } finally {
    setLoading(false);
  }
}

/* ---------- opening pages ---------- */

$("#address-form").addEventListener("submit", (event) => {
  event.preventDefault();
  let url;
  try { url = normalizeUrl(address.value); }
  catch (error) { showError(address.value.trim(), error, null); address.focus(); return; }
  setAppMode(null);
  void run(url, () => invoke("open_web_window", { url, profile: currentProfile() }));
});
$("#error-retry").addEventListener("click", () => { if (state.retry) void state.retry(); });
$("#error-dismiss").addEventListener("click", () => { setView("panel"); void safe("show_active_panel"); });

const navCommands = { back: "navigate_back", forward: "navigate_forward", reload: "reload_active" };
for (const [id, action] of [["back", "back"], ["forward", "forward"], ["reload", "reload"]]) {
  $(`#${id}`).addEventListener("click", () => navigate(action));
}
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
  $("#fullscreen-state").textContent = state.fullscreen ? "On" : "";
}
$("#fullscreen").addEventListener("click", () => { closeMenu(); void setFullscreen(null); });

listen("panel-opened", ({ payload }) => {
  state.hadPanel = true;
  address.value = payload.url;
  setView("panel");
  address.blur();
});
listen("panel-navigated", ({ payload }) => { address.value = payload; });

/* ---------- profiles ---------- */

const currentProfile = () => profileSelect.value || "default";
function fillProfiles(select, selected) {
  const keep = selected ?? select.value;
  select.replaceChildren(...state.profiles.map((item) => el("option", { value: item.name, text: item.name })));
  if ([...select.options].some((option) => option.value === keep)) select.value = keep;
}
function refreshProfiles(selected) {
  const keep = selected ?? currentProfile();
  fillProfiles(profileSelect, keep);
  fillProfiles(profileMenuSelect, profileSelect.value);
}
profileSelect.addEventListener("change", () => { profileMenuSelect.value = profileSelect.value; });
profileMenuSelect.addEventListener("change", () => { profileSelect.value = profileMenuSelect.value; });

/* ---------- menu ---------- */

function menuItems() { return [...menu.querySelectorAll('[role^="menuitem"]')].filter((item) => item.offsetParent !== null); }
function openMenu() {
  menu.hidden = false;
  menuButton.setAttribute("aria-expanded", "true");
  void safe("hide_active_panel");
  const items = menuItems();
  if (items.length) items[0].focus();
}
function closeMenu({ restoreFocus = false } = {}) {
  if (menu.hidden) return;
  menu.hidden = true;
  menuButton.setAttribute("aria-expanded", "false");
  restorePanel();
  if (restoreFocus) menuButton.focus();
}
function restorePanel() { if (state.view === "panel" && !document.querySelector("dialog[open]")) void safe("show_active_panel"); }
menuButton.addEventListener("click", () => (menu.hidden ? openMenu() : closeMenu({ restoreFocus: true })));
menu.addEventListener("keydown", (event) => {
  const items = menuItems();
  const index = items.indexOf(document.activeElement);
  if (event.key === "ArrowDown") { event.preventDefault(); items[(index + 1) % items.length].focus(); }
  else if (event.key === "ArrowUp") { event.preventDefault(); items[(index - 1 + items.length) % items.length].focus(); }
  else if (event.key === "Home") { event.preventDefault(); items[0].focus(); }
  else if (event.key === "End") { event.preventDefault(); items[items.length - 1].focus(); }
  else if (event.key === "Escape") { event.preventDefault(); closeMenu({ restoreFocus: true }); }
  else if (event.key === "Tab") closeMenu();
});
document.addEventListener("pointerdown", (event) => {
  if (!menu.hidden && !menu.contains(event.target) && !menuButton.contains(event.target)) closeMenu();
});
for (const item of menu.querySelectorAll("[data-nav]")) {
  item.addEventListener("click", () => { closeMenu(); void navigate(item.dataset.nav); });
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
    const trigger = dialog._trigger;
    if (trigger && trigger.isConnected && trigger.offsetParent !== null) trigger.focus();
    else menuButton.focus();
  });
  // Tapping the backdrop closes the dialog (useful for bottom sheets).
  dialog.addEventListener("click", (event) => { if (event.target === dialog) dialog.close(); });
}

/* profile dialog */
const profileDialog = $("#profile-dialog");
function openProfileDialog(trigger) {
  $("#profile-name").value = "";
  setStatus($("#profile-status"), "");
  void openDialog(profileDialog, trigger, $("#profile-name"));
}
$("#menu-add-profile").addEventListener("click", () => { closeMenu(); openProfileDialog(menuButton); });
$("#profile-cancel").addEventListener("click", () => profileDialog.close());
$("#profile-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const name = $("#profile-name").value.trim();
  if (!name) { setStatus($("#profile-status"), "Enter a profile name.", true); return; }
  try {
    const created = await invoke("create_profile", { name });
    state.profiles.push(created);
    refreshProfiles(created.name);
    profileDialog.close();
  } catch (error) { setStatus($("#profile-status"), messageOf(error), true); }
});

/* ---------- servers (shortcuts) ---------- */

const serverDialog = $("#server-dialog");
const serverUrl = $("#server-url");
const serverName = $("#server-name");
const presetChip = $("#preset-wick");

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

async function loadShortcuts() {
  try { state.shortcuts = await invoke("list_shortcuts"); }
  catch (error) { state.shortcuts = []; announce(`Could not load servers: ${messageOf(error)}`); }
  renderShortcuts();
}
function renderShortcuts() {
  const grid = $("#shortcuts");
  const count = $("#shortcut-count");
  count.hidden = state.shortcuts.length === 0;
  count.textContent = String(state.shortcuts.length);
  $("#shortcuts-empty").hidden = state.shortcuts.length > 0;
  const cards = state.shortcuts.map((item) => {
    const badges = [el("span", { class: "badge", text: profileName(item.profileId), title: `Profile: ${profileName(item.profileId)}` })];
    if (item.fullscreen) badges.push(el("span", { class: "card-fs", title: "Opens in fullscreen" }, icon("expand")));
    if (item.standalone) badges.push(el("span", { class: "card-app", title: "Opens as an app, without the address bar" }, icon("app")));
    const accent = safeColor(item.themeColor);
    const open = el("button", { class: `card-open${accent ? " is-app" : ""}`, type: "button", style: accent ? `--app-accent:${accent}` : "", title: `${item.name} — ${item.url}`, "aria-label": `Open ${item.name}, profile ${profileName(item.profileId)}`, onclick: (event) => openShortcut(item, event.currentTarget) },
      tileFor(item),
      el("span", { class: "card-text" }, el("span", { class: "card-name", text: item.name }), el("span", { class: "card-meta" }, ...badges)));
    const remove = el("button", { class: "icon-btn card-remove", type: "button", "aria-label": `Remove ${item.name}`, title: "Remove", onclick: () => removeShortcut(item) }, icon("trash"));
    return el("li", { class: "card" }, open, remove);
  });
  const add = el("button", { class: "card-open", type: "button", onclick: (event) => openServerDialog(event.currentTarget) }, icon("plus"), el("span", { text: "Add server" }));
  grid.replaceChildren(...cards, el("li", { class: "card card-add" }, add));
}
async function openShortcut(item, trigger) {
  address.value = item.url;
  setAppMode(item.standalone ? item : null);
  await run(item.url, async () => {
    await invoke("open_shortcut", { id: item.id });
    if (item.fullscreen) await setFullscreen(true);
  });
  if (state.view !== "panel") { setAppMode(null); trigger?.focus?.(); }
}

/* An installed app opens without the address bar: the toolbar keeps the same
   height (the host places the page below it) but shows the app instead. */
function setAppMode(item) {
  state.app = item;
  document.body.classList.toggle("is-app", Boolean(item));
  $("#app-title").hidden = !item;
  if (!item) { document.body.style.removeProperty("--app-accent"); return; }
  const accent = safeColor(item.themeColor);
  if (accent) document.body.style.setProperty("--app-accent", accent); else document.body.style.removeProperty("--app-accent");
  $("#app-title-name").textContent = item.name;
  const holder = $("#app-title-icon");
  const src = safeIcon(item.icon);
  holder.replaceChildren(src ? el("img", { src, alt: "" }) : document.createTextNode(initialOf(item.name)));
}
function showAddressBar() { setAppMode(null); address.focus(); address.select(); }
$("#app-show-address").addEventListener("click", showAddressBar);
async function removeShortcut(item) {
  try {
    await invoke("delete_shortcut", { id: item.id });
    state.shortcuts = state.shortcuts.filter((other) => other.id !== item.id);
    renderShortcuts();
    announce(`${item.name} removed.`);
  } catch (error) { announce(`Could not remove ${item.name}: ${messageOf(error)}`); }
}

function setPreset(on) {
  state.preset = on;
  presetChip.setAttribute("aria-pressed", String(on));
  $("#preset-hint").hidden = !on;
  serverUrl.placeholder = on ? "https://wick.example.com" : "https://example.com";
  if (on) { serverName.value = "wick"; state.nameEdited = true; serverUrl.focus(); }
}
function openServerDialog(trigger) {
  $("#server-form").reset();
  state.nameEdited = false;
  setPreset(false);
  setStatus($("#server-status"), "");
  fillProfiles($("#server-profile"), currentProfile());
  $("#server-fullscreen").checked = false;
  serverIsolated.checked = false;
  serverStandalone.checked = false;
  state.standaloneTouched = false;
  $("#server-profile").disabled = false;
  resetInspection();
  void openDialog(serverDialog, trigger, serverUrl);
  if (address.value) {
    try { serverUrl.value = normalizeUrl(address.value); prefillName(); void inspectServer(); } catch { /* keep empty */ }
  }
}

/* ---------- inspecting a site (manifest, icon, colors) ---------- */

const serverIsolated = $("#server-isolated");
const serverStandalone = $("#server-standalone");
const appPreview = $("#app-preview");
let inspectSeq = 0;
const standaloneDisplays = ["standalone", "minimal-ui", "fullscreen"];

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
      if (!state.standaloneTouched) serverStandalone.checked = standaloneDisplays.includes(found.display);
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
serverStandalone.addEventListener("change", () => { state.standaloneTouched = true; });
serverIsolated.addEventListener("change", () => { $("#server-profile").disabled = serverIsolated.checked; });
function prefillName() { if (!state.nameEdited) serverName.value = hostOf(serverUrl.value.includes("://") ? serverUrl.value : `https://${serverUrl.value}`); }
serverUrl.addEventListener("input", prefillName);
serverName.addEventListener("input", () => { state.nameEdited = serverName.value.trim() !== ""; });
presetChip.addEventListener("click", () => setPreset(!state.preset));
$("#server-cancel").addEventListener("click", () => serverDialog.close());
$("#start-add").addEventListener("click", (event) => openServerDialog(event.currentTarget));
$("#menu-add-server").addEventListener("click", () => { closeMenu(); openServerDialog(menuButton); });

$("#server-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const status = $("#server-status");
  const buttons = [...document.querySelectorAll("#server-form .dlg-actions button")];
  const mode = (event.submitter && event.submitter.dataset.mode) || "open";
  let url;
  try { url = normalizeUrl(serverUrl.value); } catch (error) { setStatus(status, messageOf(error), true); serverUrl.focus(); return; }
  const name = serverName.value.trim() || hostOf(url);
  buttons.forEach((button) => { button.disabled = true; });
  try {
    if (state.inspecting) await state.inspecting;
    const found = state.inspection && state.inspection.requested === url ? state.inspection.found : null;
    const isolated = serverIsolated.checked;
    const created = await invoke("create_shortcut", {
      name, url: appStartUrl(url, found),
      profile: isolated ? undefined : $("#server-profile").value,
      fullscreen: $("#server-fullscreen").checked,
      icon: found && found.icon ? found.icon : undefined,
      themeColor: found && found.themeColor ? found.themeColor : undefined,
      standalone: serverStandalone.checked,
      isolated,
    });
    state.shortcuts.push(created);
    if (isolated) { state.profiles = await invoke("list_profiles"); refreshProfiles(); }
    if (state.preset) {
      const origin = new URL(url).origin;
      state.origins = await invoke("set_allowed_origins", { origins: [...new Set([...(await invoke("list_allowed_origins")), origin])] });
    }
    renderShortcuts();
    serverDialog.close();
    announce(`${name} saved.`);
    if (mode === "open") await openShortcut(created, null);
  } catch (error) { setStatus(status, messageOf(error), true); }
  finally { buttons.forEach((button) => { button.disabled = false; }); }
});

/* ---------- local API dialog ---------- */

const apiDialog = $("#api-dialog");
const apiToken = $("#api-token");
const apiStatus = $("#api-status");

async function refreshApiInfo(command = "get_api_info") {
  const info = await invoke(command);
  $("#api-endpoint").value = info.endpoint;
  apiToken.value = info.token;
}
function renderOrigins() {
  $("#origin-empty").hidden = state.origins.length > 0;
  $("#origin-list").replaceChildren(...state.origins.map((origin) => el("li", {}, el("code", { text: origin, title: origin }),
    el("button", { class: "icon-btn", type: "button", "aria-label": `Remove ${origin}`, title: "Remove", onclick: () => saveOrigins(state.origins.filter((item) => item !== origin), `${origin} unpaired.`) }, icon("trash")))));
}
async function saveOrigins(next, message) {
  try {
    state.origins = await invoke("set_allowed_origins", { origins: next });
    renderOrigins();
    setStatus(apiStatus, message);
    return true;
  } catch (error) { setStatus(apiStatus, messageOf(error), true); return false; }
}
$("#api-settings").addEventListener("click", async () => {
  closeMenu();
  try {
    await refreshApiInfo();
    state.origins = await invoke("list_allowed_origins");
  } catch (error) { toast(`Local API is unavailable: ${messageOf(error)}`); return; }
  renderOrigins();
  setStatus(apiStatus, "");
  apiToken.type = "password";
  $("#toggle-token").setAttribute("aria-pressed", "false");
  $("#origin-input").value = "";
  await openDialog(apiDialog, menuButton, $("#api-close"));
});
let toastTimer;
function toast(text) {
  const node = $("#toast");
  node.textContent = text;
  node.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { node.hidden = true; }, 6000);
}
$("#api-close").addEventListener("click", () => apiDialog.close());
async function copy(text, label) {
  try { await navigator.clipboard.writeText(text); setStatus(apiStatus, `${label} copied to clipboard.`); }
  catch { setStatus(apiStatus, `Could not copy automatically. Select the ${label.toLowerCase()} and copy it by hand.`, true); }
}
$("#copy-token").addEventListener("click", () => copy(apiToken.value, "Token"));
$("#copy-endpoint").addEventListener("click", () => copy($("#api-endpoint").value, "Endpoint"));
$("#toggle-token").addEventListener("click", (event) => {
  const show = apiToken.type === "password";
  apiToken.type = show ? "text" : "password";
  event.currentTarget.setAttribute("aria-pressed", String(show));
  event.currentTarget.setAttribute("aria-label", show ? "Hide token" : "Show token");
});
$("#rotate-token").addEventListener("click", async () => {
  try { await refreshApiInfo("rotate_api_token"); setStatus(apiStatus, "Previous token revoked. Update apps that used it."); }
  catch (error) { setStatus(apiStatus, `Could not replace token: ${messageOf(error)}`, true); }
});
$("#origin-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const input = $("#origin-input");
  const raw = input.value.trim();
  if (!raw) { setStatus(apiStatus, "Enter the website address to pair.", true); input.focus(); return; }
  const origin = /^[a-z][a-z0-9+.-]*:\/\//i.test(raw) ? raw : `https://${raw}`;
  if (await saveOrigins([...state.origins, origin], "Website paired.")) input.value = "";
});

/* ---------- updates ---------- */

const updateDialog = $("#update-dialog");
const updateStatus = $("#update-status");
const installButton = $("#update-install");
const formatSize = (bytes) => (bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`);
let updateInfo = null;
let installing = false;

function showUpdateDot(info) {
  updateInfo = info && info.available ? info : null;
  const on = Boolean(updateInfo);
  $("#menu-button-dot").hidden = !on;
  $("#menu-update-dot").hidden = !on;
  $("#menu-update-label").textContent = on ? `Update to ${updateInfo.latest}` : "Check for updates";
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
async function openUpdateDialog() {
  closeMenu();
  installing = false;
  setStatus(updateStatus, "");
  renderUpdate(null, "Checking for updates…");
  await openDialog(updateDialog, menuButton, $("#update-close"));
  try {
    const info = await invoke("check_update");
    showUpdateDot(info);
    if (info.available) renderUpdate(info, `DockPanda ${info.latest} is ready. Your servers and profiles stay as they are.`);
    else renderUpdate(info, `DockPanda ${info.current} is up to date.`);
  } catch (error) {
    renderUpdate(null, "Could not check for updates.");
    setStatus(updateStatus, messageOf(error), true);
  }
}
async function installUpdate() {
  if (installing || !updateInfo) return;
  installing = true;
  installButton.disabled = true;
  installButton.textContent = "Updating…";
  $("#update-bar").removeAttribute("value");
  $("#update-progress-text").textContent = "Starting download…";
  $("#update-progress").hidden = false;
  setStatus(updateStatus, "");
  try {
    const outcome = await invoke("install_update");
    if (outcome.action === "restarting") {
      $("#update-message").textContent = "Installing. DockPanda will close and start again.";
    } else if (outcome.action === "installerOpened") {
      $("#update-message").textContent = "The installer is open. Finish it, then start DockPanda again.";
      installButton.hidden = true;
    } else if (outcome.action === "openPage") {
      $("#update-message").textContent = "Opening the download page. Install the APK from there.";
      installButton.hidden = true;
      updateDialog.close();
      await invoke("open_web_window", { url: outcome.url, profile: currentProfile() });
    }
    $("#update-progress").hidden = true;
  } catch (error) {
    installButton.disabled = false;
    installButton.textContent = "Try again";
    $("#update-progress").hidden = true;
    setStatus(updateStatus, messageOf(error), true);
  }
  installing = false;
}
$("#menu-update").addEventListener("click", () => void openUpdateDialog());
installButton.addEventListener("click", () => void installUpdate());
$("#update-close").addEventListener("click", () => updateDialog.close());
$("#update-later").addEventListener("click", () => updateDialog.close());
listen("update-progress", ({ payload }) => {
  const { received, total } = payload;
  const bar = $("#update-bar");
  if (total > 0) { bar.max = total; bar.value = received; } else bar.removeAttribute("value");
  $("#update-progress-text").textContent = total > 0 ? `Downloading ${formatSize(received)} of ${formatSize(total)}` : `Downloading ${formatSize(received)}`;
});
listen("update-available", ({ payload }) => showUpdateDot(payload));
void safe("pending_update").then((info) => { if (info) showUpdateDot(info); });

/* ---------- global keys ---------- */

document.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "l") { event.preventDefault(); showAddressBar(); }
  if (event.key === "Escape" && menu.hidden && !document.querySelector("dialog[open]") && state.fullscreen) void setFullscreen(false);
});

/* ---------- start ---------- */

if (preview) $("#preview-note").hidden = false;
try { state.profiles = await invoke("list_profiles"); } catch { state.profiles = []; }
if (!state.profiles.length) state.profiles = [{ id: "default", name: "default" }];
refreshProfiles("default");
await loadShortcuts();
if (window.matchMedia("(pointer: fine)").matches) address.focus();
