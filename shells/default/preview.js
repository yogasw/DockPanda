// Preview mode: a tiny in-browser stand-in for the Tauri commands, so the shell
// can be designed and checked in a plain browser. Loaded only when
// window.__TAURI__ is missing. Add #seed to the URL for 20 sample servers.


/** A small generated SVG icon, as the inspect command would return it. */
function previewIcon(letter, fill) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="${fill}"/><text x="32" y="44" font-family="sans-serif" font-size="34" font-weight="700" text-anchor="middle" fill="#fff">${letter}</text></svg>`;
  return `data:image/svg+xml;base64,${btoa(svg)}`;
}
/** Mock of the inspect_app command: the host name picks a fixture. */
function previewInspect(raw) {
  let url;
  try { url = new URL(raw); } catch { throw new Error("URL must use HTTP or HTTPS"); }
  const host = url.hostname;
  if (/fail|down/.test(host)) throw new Error("could not load the page: connection timed out");
  if (/plain/.test(host)) return { url: url.href, name: `${host} — Home`, shortName: null, startUrl: url.href, scope: null, display: null, themeColor: null, backgroundColor: null, icon: previewIcon("P", "#64748b"), hasManifest: false };
  if (/noicon/.test(host)) return { url: url.href, name: "Quiet Site", shortName: null, startUrl: url.href, scope: null, display: null, themeColor: null, backgroundColor: null, icon: null, hasManifest: false };
  const letter = host[0].toUpperCase();
  const browserTab = /tab/.test(host);
  return { url: url.href, name: `${letter}${host.split(".")[0].slice(1)} Mail`, shortName: `${letter}${host.split(".")[0].slice(1)}`, startUrl: new URL("/inbox", url).href, scope: new URL("/", url).href, display: browserTab ? "browser" : "standalone", themeColor: "#e8710a", backgroundColor: "#ffffff", icon: previewIcon(letter, "#e8710a"), hasManifest: true };
}


/** Mock of the updater: #update-seen shows the badge at start, #update-fail makes the install fail, #update-none reports up to date. */
const previewUpdateInfo = () => location.hash.includes("update-none")
  ? { current: "0.2.0", latest: "0.2.0", available: false, notes: "", assetName: null, size: null, releaseUrl: null }
  : { current: "0.2.0", latest: "0.3.0", available: true, notes: "v0.3.0\n\n- Install a site as an app\n- In-app updates on every platform\n- Faster start on large profiles", assetName: "DockPanda_0.3.0_amd64.deb", size: 48 * 1048576, releaseUrl: "https://github.com/acme/launcher/releases/tag/v0.3.0" };
async function previewInstall(reinstall) {
  const total = 48 * 1048576;
  for (let received = 0; received < total; received += total / 8) {
    previewEmit("update-progress", { received: Math.min(received, total), total });
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  if (location.hash.includes("update-fail") && !reinstall) throw new Error("the downloaded file does not match its checksum");
  previewEmit("update-progress", { received: total, total });
  return { action: "installerOpened", path: "/home/user/.cache/dockpanda/update/DockPanda_0.3.0_amd64.deb" };
}

export function previewStore() {
  try { const saved = JSON.parse(localStorage.getItem("dockpanda-preview")); if (saved) return saved; } catch { /* fall through */ }
  const seed = { profiles: [{ id: "p1", name: "default" }, { id: "p2", name: "work" }], shortcuts: [], grants: [], token: "dp_preview_" + "0123456789abcdef".repeat(2) };
  if (location.hash.includes("seed")) {
    const names = ["Wick", "Docs", "Mail", "Calendar", "Slack — support workspace with a very long name", "Grafana", "Notes", "Board", "Wiki", "Status", "Files", "Chat", "Tracker", "Analytics", "Admin", "Billing", "Logs", "Metrics", "Builds", "Reports"];
    seed.shortcuts = names.map((name, i) => ({ id: `s${i}`, name, url: `https://${name.split(/\W/)[0].toLowerCase()}.example.com`, profileId: i % 3 === 0 ? "p2" : "p1", fullscreen: i % 5 === 0, iconId: null }));
    seed.grants = [{ origin: "https://wick.example.com", name: "Wick", local: false, createdAt: Math.floor(Date.now() / 1000) - 86400 * 3, lastUsedAt: Math.floor(Date.now() / 1000) - 600, hasToken: true }, { origin: "https://board.example.com", name: "Team board", local: false, createdAt: Math.floor(Date.now() / 1000) - 86400 * 9, lastUsedAt: null, hasToken: false }, { origin: "local:backup-script", name: "Backup script", local: true, createdAt: Math.floor(Date.now() / 1000) - 7200, lastUsedAt: Math.floor(Date.now() / 1000) - 86400 * 2, hasToken: true }];
    seed.shortcuts[0] = { ...seed.shortcuts[0], icon: previewIcon("W", "#7c3aed"), themeColor: "#7c3aed", standalone: true, profileId: "p2" };
    seed.shortcuts[1] = { ...seed.shortcuts[1], icon: previewIcon("D", "#2f5fe3"), themeColor: "#2f5fe3", standalone: true, showAddressBar: true };
    seed.shortcuts[2] = { ...seed.shortcuts[2], icon: previewIcon("M", "#e8710a"), themeColor: "#e8710a", standalone: true };
    seed.shortcuts[5] = { ...seed.shortcuts[5], icon: previewIcon("G", "#16a34a"), themeColor: "#16a34a", standalone: false };
  }
  return seed;
}
let previewData;
const previewListeners = new Map();
function previewSave() { try { localStorage.setItem("dockpanda-preview", JSON.stringify(previewData)); } catch { /* storage may be blocked */ } }
export function previewListen(name, handler) { previewListeners.set(name, handler); return Promise.resolve(() => previewListeners.delete(name)); }
function previewEmit(name, payload) { const handler = previewListeners.get(name); if (handler) handler({ payload }); }
window.__previewEmit = previewEmit; // lets a test act as the host (for example a theme change from a connected app)
const previewTheme = () => previewData.theme ?? { mode: "system", tokens: {} };
export async function previewInvoke(command, args = {}) {
  previewData ??= previewStore();
  (window.__calls ??= []).push(command); // lets a test see which commands the shell sent
  await new Promise((resolve) => setTimeout(resolve, 60));
  const data = previewData;
  switch (command) {
    case "list_profiles": return data.profiles;
    case "create_profile": {
      if (data.profiles.some((item) => item.name.toLowerCase() === args.name.toLowerCase())) throw new Error("profile already exists");
      const created = { id: `p${Date.now()}`, name: args.name }; data.profiles.push(created); previewSave(); return created;
    }
    case "list_shortcuts": return [...data.shortcuts];
    case "create_shortcut": {
      let profile = data.profiles.find((item) => item.name === args.profile) || data.profiles[0];
      if (args.isolated) {
        if (args.profile) throw new Error("isolated and profile cannot be used together");
        const slug = args.name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "") || "app";
        let name = `app-${slug}`;
        for (let n = 2; data.profiles.some((item) => item.name === name); n += 1) name = `app-${slug}-${n}`;
        profile = { id: `p${Date.now()}`, name };
        data.profiles.push(profile);
      }
      const created = { id: `s${Date.now()}`, name: args.name, url: args.url, profileId: profile.id, fullscreen: Boolean(args.fullscreen), iconId: null, icon: args.icon ?? null, themeColor: args.themeColor ?? null, standalone: Boolean(args.standalone), showAddressBar: Boolean(args.showAddressBar) };
      data.shortcuts.push(created); previewSave(); return created;
    }
    case "update_shortcut": {
      const found = data.shortcuts.find((item) => item.id === args.id);
      if (!found) throw new Error("shortcut not found");
      if (args.profile != null) {
        const profile = data.profiles.find((item) => item.name === args.profile);
        if (!profile) throw new Error("profile not found");
        found.profileId = profile.id;
      }
      if (args.showAddressBar != null) found.showAddressBar = Boolean(args.showAddressBar);
      previewSave(); return { ...found };
    }
    case "create_desktop_shortcut": { if (!data.shortcuts.some((item) => item.id === args.id)) throw new Error("shortcut not found"); return "Desktop shortcut created."; }
    case "app_info": return { version: "0.3.0", os: location.hash.includes("os-mac") ? "macos" : "windows", arch: "x86_64", commit: "a1b2c3d4e", buildDate: "2026-12-05", repoUrl: "https://github.com/acme/launcher" };
    case "inspect_app": return previewInspect(args.url);
    case "list_native_apps":
      if (location.hash.includes("os-mac")) throw new Error("Native app panels are only available on Windows");
      return [
        { id: "app-1", name: "notepad.exe", exePath: "C:\\Windows\\System32\\notepad.exe", windowCount: 2 },
        { id: "app-2", name: "explorer.exe", exePath: "C:\\Windows\\explorer.exe", windowCount: 1 },
      ];
    case "list_native_windows": return args.appId === "app-1"
      ? [{ id: "101", title: "notes.txt - Notepad", class: "Notepad", rect: { x: 0, y: 0, width: 800, height: 600 } }, { id: "102", title: "todo.txt - Notepad", class: "Notepad", rect: { x: 0, y: 0, width: 800, height: 600 } }]
      : [{ id: "201", title: "Documents", class: "CabinetWClass", rect: { x: 0, y: 0, width: 900, height: 600 } }];
    case "create_native_shortcut": {
      const created = { id: `s${Date.now()}`, name: args.name, url: "", kind: "native", native: { exePath: args.exePath, windowTitle: args.windowTitle }, profileId: data.profiles[0].id, fullscreen: false, iconId: null, icon: null, themeColor: null, standalone: false, showAddressBar: false };
      data.shortcuts.push(created); previewSave(); return created;
    }
    case "delete_shortcut": data.shortcuts = data.shortcuts.filter((item) => item.id !== args.id); previewSave(); return null;
    case "open_shortcut": { const found = data.shortcuts.find((item) => item.id === args.id); return previewOpen(found.url || found.name); }
    case "open_web_window": return previewOpen(args.url);
    case "get_api_info": return { endpoint: "http://127.0.0.1:19340", token: data.token };
    case "rotate_api_token": data.token = "dp_preview_" + Math.random().toString(16).slice(2).padEnd(32, "0"); previewSave(); return { endpoint: "http://127.0.0.1:19340", token: data.token };
    case "pending_connect": return previewConnect();
    case "resolve_connect": {
      const prompt = previewConnect();
      if (!prompt || prompt.requestId !== args.requestId) throw new Error("this request is no longer waiting");
      previewConnectDone = true;
      if (args.allow) { data.grants = [{ origin: prompt.origin, name: prompt.name, local: prompt.local, createdAt: Math.floor(Date.now() / 1000), lastUsedAt: null, hasToken: true }, ...data.grants.filter((g) => g.origin !== prompt.origin)]; previewSave(); }
      return prompt;
    }
    case "list_grants": return [...data.grants];
    case "revoke_grant": { const before = data.grants.length; data.grants = data.grants.filter((g) => g.origin !== args.origin); previewSave(); return data.grants.length !== before; }
    case "check_update": return previewUpdateInfo();
    case "pending_update": return location.hash.includes("update-seen") ? previewUpdateInfo() : null;
    case "install_update": return previewInstall(Boolean(args.reinstall));
    case "get_settings": return { closeToTray: Boolean(data.closeToTray), startMinimized: Boolean(data.startMinimized) };
    case "set_settings": {
      if (args.closeToTray != null) data.closeToTray = args.closeToTray;
      if (args.startMinimized != null) data.startMinimized = args.startMinimized;
      previewSave();
      return { closeToTray: Boolean(data.closeToTray), startMinimized: Boolean(data.startMinimized) };
    }
    case "get_theme": return previewTheme();
    case "set_theme_mode": data.theme = { ...previewTheme(), mode: args.mode }; previewSave(); return data.theme;
    case "reset_theme": data.theme = undefined; previewSave(); return previewTheme();
    case "shell_fullscreen": data.fullscreen = args.enabled == null ? !data.fullscreen : args.enabled; return data.fullscreen;
    default: return null; // hide/show panel, navigation
  }
}
/** #connect shows a pairing card for a site, #connect-local for a local script, #connect-long for a long name. */
let previewConnectDone = false;
function previewConnect() {
  if (previewConnectDone) return null;
  const hash = location.hash;
  if (hash.includes("connect-local")) return { requestId: "r1", origin: "local:backup-script", name: "Backup script", local: true };
  if (hash.includes("connect-long")) return { requestId: "r1", origin: "https://a-very-long-subdomain-name.internal-tools.example.com", name: "Quarterly planning and capacity dashboard", local: false };
  if (hash.includes("connect")) return { requestId: "r1", origin: "https://wick.example.com", name: "Wick", local: false };
  return null;
}
function previewOpen(url) {
  if (/fail|broken/i.test(url)) throw new Error("The server did not respond. Check the address and your connection.");
  previewEmit("panel-opened", { url });
  const note = document.querySelector("#panel-preview-url"); if (note) note.textContent = url;
  return "panel-preview";
}
