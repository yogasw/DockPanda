// Run with DOCKPANDA_TOKEN set (Settings -> Local API) while DockPanda is open.
import { DockPandaClient } from "../../sdk/src/index.js";

const client = new DockPandaClient({ token: process.env.DOCKPANDA_TOKEN });

// 1. A hand-written manifest, checked without saving it.
const draft = {
  name: "Status wall",
  url: "https://status.example.com",
  display: { standalone: true, autoHideHeader: true },
  shortcuts: [{ key: "ctrl+r", action: "reload" }],
};
const report = await client.manifest.validate(draft);
console.log("valid:", report.valid, report.errors);

// 2. A shortcut from a template; overrides is a merge patch on the template.
const { templates } = await client.templates.list();
console.log("templates:", templates.map((template) => template.id).join(", "));
const shortcut = await client.shortcuts.createFromTemplate("kiosk", { name: draft.name, url: draft.url });

// 3. Change one setting; everything else in the manifest stays.
const manifest = await client.manifest.patch(shortcut.id, { display: { autoHideSidebar: false } });
console.log(manifest.name, manifest.display);

// 4. A bad manifest is rejected with a JSON pointer and nothing is stored.
try {
  await client.manifest.set(shortcut.id, { name: "x", url: "https://status.example.com", shortcuts: [{ key: "Ctrl+R", action: "explode" }] });
} catch (error) {
  console.log(error.code, error.details);
}
