import { DockPandaClient } from "/sdk/index.js";

const csrf = document.querySelector('meta[name="csrf-token"]').content;
const proxyFetch = (input, init = {}) => {
  const headers = new Headers(init.headers ?? {});
  headers.delete("Authorization");
  headers.set("X-DockPanda-CSRF", csrf);
  return fetch(input, { ...init, headers, credentials: "omit", mode: "same-origin" });
};
const dockpanda = new DockPandaClient({ baseUrl: "/api/v1", token: "server-side-proxy", fetch: proxyFetch });
const form = document.querySelector("#server-form");
const list = document.querySelector("#shortcuts");
const message = document.querySelector("#message");
const connection = document.querySelector("#connection");
const fullscreenButtons = [document.querySelector("#fullscreen-on"), document.querySelector("#fullscreen-off")];

function announce(text, isError = false) {
  message.textContent = text;
  message.dataset.state = isError ? "error" : "success";
}

async function refreshShortcuts() {
  const shortcuts = await dockpanda.shortcuts.list();
  list.replaceChildren();
  if (!shortcuts.length) {
    const empty = document.createElement("li");
    empty.className = "empty";
    empty.textContent = "No saved servers yet.";
    list.append(empty);
    return;
  }
  for (const shortcut of shortcuts) {
    const item = document.createElement("li");
    item.className = "shortcut";
    const details = document.createElement("div");
    details.className = "details";
    const title = document.createElement("strong");
    title.textContent = shortcut.name;
    const url = document.createElement("span");
    url.textContent = shortcut.url;
    details.append(title, url);
    const open = document.createElement("button");
    open.type = "button";
    open.textContent = "Open";
    open.addEventListener("click", async () => {
      try {
        const result = await dockpanda.shortcuts.open(shortcut.id);
        announce(`Opened ${shortcut.name} (${result.windowId}).`);
      } catch (error) {
        announce(error.message, true);
      }
    });
    item.append(details, open);
    list.append(item);
  }
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  const fields = new FormData(form);
  const name = String(fields.get("name")).trim();
  const url = String(fields.get("url")).trim();
  try {
    const shortcut = await dockpanda.shortcuts.create({ name, url });
    const opened = await dockpanda.shortcuts.open(shortcut.id);
    form.reset();
    await refreshShortcuts();
    announce(`Saved ${shortcut.name} and opened ${opened.windowId}.`);
  } catch (error) {
    announce(`${error.code ?? "request_failed"}: ${error.message}`, true);
  }
});

document.querySelector("#refresh").addEventListener("click", async () => {
  try {
    await refreshShortcuts();
    announce("Server list refreshed.");
  } catch (error) {
    announce(error.message, true);
  }
});

for (const [button, enabled] of [[fullscreenButtons[0], true], [fullscreenButtons[1], false]]) {
  button.addEventListener("click", async () => {
    fullscreenButtons.forEach((item) => { item.disabled = true; });
    try {
      const result = await dockpanda.window.setFullscreen(enabled);
      announce(result.enabled ? "DockPanda entered fullscreen." : "DockPanda left fullscreen.");
    } catch (error) {
      announce(`${error.code ?? "request_failed"}: ${error.message}`, true);
    } finally {
      fullscreenButtons.forEach((item) => { item.disabled = false; });
    }
  });
}

try {
  const { features } = await dockpanda.capabilities.get();
  if (!features.shortcuts?.available || !features.fullscreen?.available) {
    throw new Error("This DockPanda backend does not support shortcuts and fullscreen.");
  }
  connection.textContent = "Connected to the local DockPanda API.";
  await refreshShortcuts();
} catch (error) {
  connection.textContent = `DockPanda is unavailable: ${error.message}`;
  connection.dataset.state = "error";
}
