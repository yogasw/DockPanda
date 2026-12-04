// Preview mode: a tiny in-browser stand-in for the Tauri commands, so the shell
// can be designed and checked in a plain browser. Loaded only when
// window.__TAURI__ is missing. Add #seed to the URL for 20 sample servers.


export function previewStore() {
  try { const saved = JSON.parse(localStorage.getItem("dockpanda-preview")); if (saved) return saved; } catch { /* fall through */ }
  const seed = { profiles: [{ id: "p1", name: "default" }, { id: "p2", name: "work" }], shortcuts: [], origins: [], token: "dp_preview_" + "0123456789abcdef".repeat(2) };
  if (location.hash.includes("seed")) {
    const names = ["Wick", "Docs", "Mail", "Calendar", "Slack — support workspace with a very long name", "Grafana", "Notes", "Board", "Wiki", "Status", "Files", "Chat", "Tracker", "Analytics", "Admin", "Billing", "Logs", "Metrics", "Builds", "Reports"];
    seed.shortcuts = names.map((name, i) => ({ id: `s${i}`, name, url: `https://${name.split(/\W/)[0].toLowerCase()}.example.com`, profileId: i % 3 === 0 ? "p2" : "p1", fullscreen: i % 5 === 0, iconId: null }));
    seed.origins = ["https://wick.example.com"];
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
  await new Promise((resolve) => setTimeout(resolve, 60));
  const data = previewData;
  switch (command) {
    case "list_profiles": return data.profiles;
    case "create_profile": {
      if (data.profiles.some((item) => item.name.toLowerCase() === args.name.toLowerCase())) throw new Error("profile already exists");
      const created = { id: `p${Date.now()}`, name: args.name }; data.profiles.push(created); previewSave(); return created;
    }
    case "list_shortcuts": return data.shortcuts;
    case "create_shortcut": {
      const profile = data.profiles.find((item) => item.name === args.profile) || data.profiles[0];
      const created = { id: `s${Date.now()}`, name: args.name, url: args.url, profileId: profile.id, fullscreen: Boolean(args.fullscreen), iconId: null };
      data.shortcuts.push(created); previewSave(); return created;
    }
    case "delete_shortcut": data.shortcuts = data.shortcuts.filter((item) => item.id !== args.id); previewSave(); return null;
    case "open_shortcut": { const found = data.shortcuts.find((item) => item.id === args.id); return previewOpen(found.url); }
    case "open_web_window": return previewOpen(args.url);
    case "get_api_info": return { endpoint: "http://127.0.0.1:19340", token: data.token };
    case "rotate_api_token": data.token = "dp_preview_" + Math.random().toString(16).slice(2).padEnd(32, "0"); previewSave(); return { endpoint: "http://127.0.0.1:19340", token: data.token };
    case "list_allowed_origins": return data.origins;
    case "set_allowed_origins": {
      const list = [...new Set(args.origins.map(previewNormalizeOrigin))];
      data.origins = list; previewSave(); return list;
    }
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
