import { DockPanda } from "/sdk/index.js";
import { start } from "/app.js";

const connection = document.querySelector("#connection");
try {
  // Inside DockPanda the page has window.dockpanda; the first call asks the user once (Allow / Don't allow).
  await start(await DockPanda.connect(), document);
} catch (error) {
  connection.textContent = DockPanda.available
    ? `DockPanda is unavailable: ${error.message}`
    : "Open this page inside DockPanda (Add server, or Home → address) to use it.";
  connection.dataset.state = "error";
}
