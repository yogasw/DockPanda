const form = document.querySelector("#address-form");
const address = document.querySelector("#address");
const profile = document.querySelector("#profile");
const status = document.querySelector("#status");
const apiDialog = document.querySelector("#api-dialog");
const apiToken = document.querySelector("#api-token");
const apiStatus = document.querySelector("#api-status");

async function refreshApiInfo(command = "get_api_info") {
  const info = await window.__TAURI__.core.invoke(command);
  document.querySelector("#api-endpoint").value = info.endpoint;
  apiToken.value = info.token;
}

function normalizeUrl(value) {
  const candidate = /^(https?):\/\//i.test(value) ? value : `https://${value}`;
  const parsed = new URL(candidate);
  if (!["http:", "https:"].includes(parsed.protocol)) throw new Error("Only HTTP and HTTPS URLs are supported.");
  return parsed.href;
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  try {
    const url = normalizeUrl(address.value.trim());
    status.textContent = "Opening…";
    await window.__TAURI__.core.invoke("open_web_window", { url, profile: profile.value });
    status.textContent = "Page opened.";
  } catch (error) { status.textContent = String(error); address.focus(); }
});

for (const [id, action] of [["back", "back"], ["forward", "forward"], ["reload", "reload"]]) {
  document.getElementById(id).addEventListener("click", async () => {
    const command = { back: "navigate_back", forward: "navigate_forward", reload: "reload_active" }[action];
    try { await window.__TAURI__.core.invoke(command); status.textContent = ""; }
    catch (error) { status.textContent = String(error); }
  });
}

const fullscreen = document.getElementById("fullscreen");
async function setFullscreen(enabled) {
  try {
    const active = await window.__TAURI__.core.invoke("shell_fullscreen", { enabled });
    fullscreen.setAttribute("aria-pressed", String(active));
  } catch (error) {
    status.textContent = String(error);
  }
}
fullscreen.addEventListener("click", () => { void setFullscreen(null); });
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !document.querySelector("dialog[open]")) {
    void setFullscreen(false);
  }
});

window.__TAURI__.event.listen("panel-opened", ({ payload }) => {
  document.body.classList.add("has-panel");
  address.value = payload.url;
  status.textContent = "";
});
window.__TAURI__.event.listen("panel-navigated", ({ payload }) => { address.value = payload; });

const profileDialog = document.querySelector("#profile-dialog");
document.querySelector("#add-profile").addEventListener("click", () => {
  document.querySelector("#profile-name").value = "";
  void window.__TAURI__.core.invoke("hide_active_panel").then(() => {
    profileDialog.showModal();
    document.querySelector("#profile-name").focus();
  });
});
profileDialog.addEventListener("close", () => { void window.__TAURI__.core.invoke("show_active_panel"); });
document.querySelector("#profile-cancel").addEventListener("click", () => profileDialog.close());
document.querySelector("#profile-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const name = document.querySelector("#profile-name").value.trim();
  try {
    const item = await window.__TAURI__.core.invoke("create_profile", { name });
    const option = new Option(item.name, item.name, true, true);
    profile.add(option);
    profileDialog.close();
  } catch (error) { document.querySelector("#profile-status").textContent = String(error); }
});

document.querySelector("#api-settings").addEventListener("click", async () => {
  try { await window.__TAURI__.core.invoke("hide_active_panel"); await refreshApiInfo(); apiDialog.showModal(); apiStatus.textContent = ""; }
  catch (error) { status.textContent = `Local API is unavailable: ${error}`; }
});
apiDialog.addEventListener("close", () => { void window.__TAURI__.core.invoke("show_active_panel"); });
document.querySelector("#copy-token").addEventListener("click", async () => {
  await navigator.clipboard.writeText(apiToken.value);
  apiStatus.textContent = "Token copied to clipboard.";
});
document.querySelector("#rotate-token").addEventListener("click", async () => {
  try { await refreshApiInfo("rotate_api_token"); apiStatus.textContent = "Previous token revoked."; }
  catch (error) { apiStatus.textContent = `Could not replace token: ${error}`; }
});

try {
  const profiles = await window.__TAURI__.core.invoke("list_profiles");
  for (const item of profiles) { const option = document.createElement("option"); option.value = item.name; option.textContent = item.name; profile.append(option); }
} catch { profile.add(new Option("default", "default")); }

// The toolbar is local. Remote web content never receives the Tauri command bridge.
