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
  const seed = { profiles: [{ id: "p1", name: "default" }, { id: "p2", name: "work" }], shortcuts: [], origins: [], token: "dp_preview_" + "0123456789abcdef".repeat(2) };
  if (location.hash.includes("seed")) {
    const names = ["Wick", "Docs", "Mail", "Calendar", "Slack — support workspace with a very long name", "Grafana", "Notes", "Board", "Wiki", "Status", "Files", "Chat", "Tracker", "Analytics", "Admin", "Billing", "Logs", "Metrics", "Builds", "Reports"];
    seed.shortcuts = names.map((name, i) => ({ id: `s${i}`, name, url: `https://${name.split(/\W/)[0].toLowerCase()}.example.com`, profileId: i % 3 === 0 ? "p2" : "p1", fullscreen: i % 5 === 0, iconId: null }));
    seed.origins = ["https://wick.example.com"];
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
function previewNormalizeOrigin(raw) {
  let parsed;
  try { parsed = new URL(raw); } catch { throw new Error("origin must be an HTTP or HTTPS scheme and host, like https://app.example.com"); }
  if (!["http:", "https:"].includes(parsed.protocol) || parsed.pathname !== "/" || parsed.search || parsed.hash || parsed.username) throw new Error("origin must be an HTTP or HTTPS scheme and host, like https://app.example.com");
  return parsed.origin;
}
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
    case "list_allowed_origins": return data.origins;
    case "set_allowed_origins": {
      const list = [...new Set(args.origins.map(previewNormalizeOrigin))];
      data.origins = list; previewSave(); return list;
    }
    case "check_update": return previewUpdateInfo();
    case "pending_update": return location.hash.includes("update-seen") ? previewUpdateInfo() : null;
    case "install_update": return previewInstall(Boolean(args.reinstall));
    case "shell_fullscreen": data.fullscreen = args.enabled == null ? !data.fullscreen : args.enabled; return data.fullscreen;
    default: return null; // hide/show panel, navigation
  }
}
function previewOpen(url) {
  if (/fail|broken/i.test(url)) throw new Error("The server did not respond. Check the address and your connection.");
  previewEmit("panel-opened", { url });
  const note = document.querySelector("#panel-preview-url"); if (note) note.textContent = url;
  return "panel-preview";
}
