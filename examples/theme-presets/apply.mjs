// Applies a theme preset to the running DockPanda shell through the SDK.
//   DOCKPANDA_TOKEN=<token> node apply.mjs ocean      (or midnight)
//   DOCKPANDA_TOKEN=<token> node apply.mjs reset
// The token is the local API token (Settings → Local API); a connected app uses its own grant instead.
import { readFile } from "node:fs/promises";
import { DockPandaClient } from "../../sdk/src/index.js";

const name = process.argv[2];
const token = process.env.DOCKPANDA_TOKEN;
if (!token || !["ocean", "midnight", "reset"].includes(name)) {
  console.error("usage: DOCKPANDA_TOKEN=<token> node apply.mjs ocean|midnight|reset");
  process.exit(2);
}
const client = new DockPandaClient({ token });
const theme = name === "reset"
  ? await client.theme.reset()
  : await client.theme.set(JSON.parse(await readFile(new URL(`./${name}.json`, import.meta.url), "utf8")));
console.log(`Theme is now ${theme.mode}${Object.keys(theme.tokens).length ? ` with ${Object.keys(theme.tokens).length} tokens` : ""}`);
