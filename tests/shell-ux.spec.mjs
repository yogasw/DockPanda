// Automated UI/UX acceptance for the built-in shell (launcher-plan.md section 15).
// It serves shells/default in a plain browser, where preview.js stands in for the
// desktop host, and drives it with Playwright.
//
//   node --test tests/shell-ux.spec.mjs
//
// Environment:
//   PLAYWRIGHT_MODULE        path to the playwright package entry (default: `playwright`)
//   PLAYWRIGHT_CHROMIUM_PATH Chromium executable to use instead of the downloaded one
//   SHELL_UX_SCREENSHOTS     directory for screenshots (default: tests/.out/shell-ux)
import test, { before, after } from "node:test";
import assert from "node:assert/strict";
import http from "node:http";
import { mkdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../shells/default");
const shots = path.resolve(process.env.SHELL_UX_SCREENSHOTS ?? path.join(path.dirname(fileURLToPath(import.meta.url)), ".out/shell-ux"));
mkdirSync(shots, { recursive: true });

const VIEWPORTS = {
  small: { width: 800, height: 600 },
  desktop: { width: 1440, height: 900 },
  mobile: { width: 390, height: 844 },
};
const SCHEMES = ["light", "dark"];
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json" };
// The preview host serves the manifest schema from contracts/, the one file the whole feature is generated from.
const repoRoot = path.resolve(root, "..", "..");
const SCHEMA_URL = "/contracts/manifest.schema.json";

let server, base, chromium, browser;

before(async () => {
  server = http.createServer((request, response) => {
    const name = new URL(request.url, "http://x").pathname.replace(/^\/$/, "/index.html");
    let content;
    const file = name === SCHEMA_URL ? path.join(repoRoot, "contracts", "manifest.schema.json") : path.join(root, path.normalize(name));
    try {
      if (name !== SCHEMA_URL && !file.startsWith(root + path.sep)) throw new Error("outside the shell folder");
      content = readFileSync(file);
    } catch {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream" });
    response.end(content);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  base = `http://127.0.0.1:${server.address().port}/index.html`;
  ({ chromium } = await import(process.env.PLAYWRIGHT_MODULE ? pathToFileURL(process.env.PLAYWRIGHT_MODULE).href : "playwright"));
  browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_PATH || undefined });
});
after(async () => {
  await browser?.close();
  await new Promise((resolve) => (server ? server.close(resolve) : resolve()));
});

/** A page with a fresh profile, so seeded data never leaks between cases. */
async function open({ viewport = "desktop", scheme = "light", reducedMotion = "no-preference", hash = "" } = {}) {
  const mobile = viewport === "mobile";
  const context = await browser.newContext({
    viewport: VIEWPORTS[viewport],
    colorScheme: scheme,
    reducedMotion,
    isMobile: mobile,
    hasTouch: mobile,
  });
  const page = await context.newPage();
  // Fail fast: a broken shell should cost seconds, not minutes of 30 s timeouts.
  page.setDefaultTimeout(8000);
  const problems = [];
  page.on("pageerror", (error) => problems.push(error.message));
  await page.goto(base + hash);
  await page.waitForSelector("#shortcuts, #shortcuts-empty", { state: "attached" });
  await page.waitForFunction(() => window.__calls?.includes("list_shortcuts"));
  await page.waitForTimeout(150);
  return { page, context, problems, close: () => context.close() };
}
/** Opens the three-dot menu with the pointer. Inside an app the panel icons are hidden until the header is revealed, so rest the pointer on it first. */
async function openMenu(page) {
  if (await page.evaluate(() => document.body.classList.contains("panel-icons-hidden"))) {
    await page.mouse.move(150, 26);
    await page.waitForFunction(() => !document.body.classList.contains("panel-icons-hidden"));
  }
  await page.click("#menu-button");
}
const shot = (page, name) => page.screenshot({ path: path.join(shots, `${name}.png`) });

/** Describes the focused element, and whether the keyboard focus is visible on it. */
const focusState = (page) => page.evaluate(() => {
  const node = document.activeElement;
  if (!node || node === document.body) return null;
  const rect = node.getBoundingClientRect();
  const style = getComputedStyle(node);
  const ring = (style.outlineStyle !== "none" && parseFloat(style.outlineWidth) > 0) || (style.boxShadow && style.boxShadow !== "none");
  const label = node.getAttribute("aria-label") || node.textContent.trim().slice(0, 40) || node.id;
  return {
    id: node.id, label, tag: node.tagName.toLowerCase(), type: node.type,
    visible: rect.width > 0 && rect.height > 0 && rect.right > 0 && rect.bottom > 0 && rect.left < innerWidth && rect.top < innerHeight,
    ring: Boolean(ring),
  };
});

for (const scheme of SCHEMES) {
  test(`start page: focus on load and a visible Tab order (${scheme})`, async () => {
    const { page, problems, close } = await open({ scheme });
    try {
      const first = await focusState(page);
      assert.equal(first?.id, "home-address", "the address field has focus on load");
      const order = [];
      // Tab through the whole cycle: out of the page at the end, back in at the top, until the field again.
      for (let step = 0; step < 40; step += 1) {
        await page.keyboard.press("Tab");
        const state = await focusState(page);
        if (state?.id === "home-address") break;
        if (!state) continue;
        assert.ok(state.visible, `${state.label} is inside the viewport when focused`);
        assert.ok(state.ring, `${state.label} shows a visible focus indicator`);
        order.push(state.label);
      }
      assert.ok(order.length >= 6, `the page has a real Tab cycle: ${order.join(" > ")}`);
      assert.ok(order.includes("Menu") && order.includes("Home"), `toolbar and rail are in the cycle: ${order.join(" > ")}`);
      const at = (label) => order.indexOf(label);
      assert.ok(at("Open") !== -1 && at("Add server") !== -1, `Open and Add server are reachable: ${order.join(" > ")}`);
      assert.ok(at("Open") < order.indexOf("Add server", at("Open")), "Open comes before the Add server action");
      await page.keyboard.press("Shift+Tab");
      assert.ok(await focusState(page), "Shift+Tab moves backwards");
      await shot(page, `start-${scheme}-desktop`);
      assert.deepEqual(problems, []);
    } finally { await close(); }
  });
}

test("Enter opens the typed address and a focused app", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await page.fill("#home-address", "https://docs.example.com");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#stage[data-view=panel]");
    assert.ok(await page.evaluate(() => window.__calls.includes("open_web_window")), "the address was opened");
    await page.click("#rail-home");
    await page.waitForSelector("#stage[data-view=start]");
    await page.focus(".card-open");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#stage[data-view=panel]");
    assert.ok(await page.evaluate(() => window.__calls.includes("open_shortcut")), "the saved app was opened");
    assert.equal((await page.textContent("#identity-name")).length > 0, true);
    await shot(page, "app-open-light-desktop");
  } finally { await close(); }
});

for (const viewport of Object.keys(VIEWPORTS)) {
  test(`icon buttons have accessible names (${viewport})`, async () => {
    const { page, close } = await open({ viewport, hash: "#seed" });
    try {
      const unnamed = () => page.evaluate(() => [...document.querySelectorAll("button, [role=button], input, select, a[href]")]
        .filter((node) => node.offsetParent !== null || node.closest("dialog[open]") || node.closest(".popover:not([hidden])"))
        .filter((node) => !node.closest("[hidden]") && getComputedStyle(node).visibility !== "hidden")
        .filter((node) => {
          const labelled = node.getAttribute("aria-label")?.trim() || node.getAttribute("aria-labelledby")
            || (node.labels && [...node.labels].some((label) => label.textContent.trim()))
            || (node.tagName !== "INPUT" && node.tagName !== "SELECT" && node.textContent.trim())
            || node.getAttribute("title")?.trim()
            || (node.type === "submit" && node.value) || node.getAttribute("placeholder")?.trim();
          return !labelled;
        }).map((node) => node.outerHTML.slice(0, 100)));
      assert.deepEqual(await unnamed(), [], "start page");
      await openMenu(page);
      assert.deepEqual(await unnamed(), [], "menu");
      await page.keyboard.press("Escape");
      await page.click("#rail-add");
      assert.deepEqual(await unnamed(), [], "Add server dialog");
      await page.click("#server-cancel");
      await openMenu(page);
      await page.click("#menu-about");
      assert.deepEqual(await unnamed(), [], "About dialog");
    } finally { await close(); }
  });
}

for (const viewport of Object.keys(VIEWPORTS)) {
  test(`dense dock: 20 apps with long names are reachable by keyboard (${viewport})`, async () => {
    const { page, close } = await open({ viewport, hash: "#seed" });
    try {
      const names = await page.$$eval("#rail-apps .rail-btn", (nodes) => nodes.map((node) => node.getAttribute("aria-label")));
      assert.equal(names.length, 20);
      assert.ok(names.some((name) => name.length > 40), "a long app name is present");
      await page.focus("#rail-home");
      const reached = new Set();
      for (let step = 0; step < 45 && reached.size < 20; step += 1) {
        await page.keyboard.press("Tab");
        const info = await page.evaluate(() => {
          const node = document.activeElement;
          if (!node?.closest("#rail-apps")) return null;
          const rect = node.getBoundingClientRect();
          return { label: node.getAttribute("aria-label"), inside: rect.left >= 0 && rect.top >= 0 && rect.right <= innerWidth && rect.bottom <= innerHeight };
        });
        if (info) {
          assert.ok(info.inside, `${info.label} is scrolled into view when focused`);
          reached.add(info.label);
        }
      }
      assert.equal(reached.size, 20, "every app in the dock gets keyboard focus");
      await shot(page, `dock-dense-light-${viewport}`);
    } finally { await close(); }
  });
}

test("a failed load keeps the address and offers Retry", async () => {
  const { page, close } = await open();
  try {
    await page.fill("#home-address", "https://fail.example.com/app");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#stage[data-view=error]");
    assert.equal(await page.textContent("#error-url"), "https://fail.example.com/app", "the failing address is shown");
    assert.equal(await page.inputValue("#address"), "https://fail.example.com/app", "the address field keeps the address");
    assert.ok((await page.textContent("#error-message")).trim().length > 0, "a short reason is shown");
    const retry = page.locator("#error-retry");
    assert.equal(await retry.isVisible(), true);
    assert.equal((await retry.textContent()).trim(), "Retry");
    await shot(page, "error-light-desktop");
    await retry.focus();
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => window.__calls.filter((call) => call === "open_web_window").length >= 2);
    assert.equal(await page.getAttribute("#stage", "data-view"), "error", "still failing, still recoverable");
    assert.equal(await page.inputValue("#address"), "https://fail.example.com/app");
    // A narrow window keeps the address field and the menu reachable.
    await page.setViewportSize(VIEWPORTS.small);
    assert.equal(await page.locator("#address").isVisible(), true);
    assert.equal(await page.locator("#menu-button").isVisible(), true);
  } finally { await close(); }
});

test("reduced motion removes animation and transitions", async () => {
  const measure = async (reducedMotion) => {
    const { page, close } = await open({ reducedMotion, hash: "#seed" });
    try {
      await page.evaluate(() => document.body.classList.add("is-loading"));
      await openMenu(page);
      return await page.evaluate(() => ({
        progress: getComputedStyle(document.querySelector("#progress"), "::before").animationName,
        popover: getComputedStyle(document.querySelector("#menu")).animationName,
        rail: getComputedStyle(document.querySelector(".rail-btn")).transitionDuration,
      }));
    } finally { await close(); }
  };
  const motion = await measure("no-preference");
  const reduced = await measure("reduce");
  assert.notEqual(motion.progress, "none", "the loading bar animates by default");
  assert.notEqual(motion.popover, "none", "popovers animate by default");
  assert.equal(reduced.progress, "none");
  assert.equal(reduced.popover, "none");
  assert.match(reduced.rail, /^0s(, 0s)*$/);
});

for (const viewport of Object.keys(VIEWPORTS)) {
  test(`no horizontal overflow (${viewport})`, async () => {
    const { page, close } = await open({ viewport, hash: "#seed" });
    const overflow = () => page.evaluate(() => ({
      document: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      body: document.body.scrollWidth - document.body.clientWidth,
    }));
    try {
      const check = async (label) => {
        const found = await overflow();
        assert.ok(found.document <= 0 && found.body <= 0, `${label} overflows horizontally: ${JSON.stringify(found)}`);
      };
      await check("start page");
      await shot(page, `start-seeded-light-${viewport}`);
      await openMenu(page);
      await page.waitForTimeout(400); // measure after the popover animation
      await check("menu");
      const box = await page.locator("#menu").boundingBox();
      assert.ok(box.x >= 0 && box.x + box.width <= VIEWPORTS[viewport].width, "the menu stays inside the window");
      await page.keyboard.press("Escape");
      await page.click("#rail-add");
      await page.waitForTimeout(400);
      await check("Add server dialog");
      await shot(page, `dialog-light-${viewport}`);
      await page.click("#server-cancel");
      await page.waitForSelector("#server-dialog", { state: "hidden" });
      await page.fill("#home-address", "https://fail.example.com");
      await page.keyboard.press("Enter");
      await page.waitForSelector("#stage[data-view=error]").catch(async (error) => {
        const state = await page.evaluate(() => ({
          view: document.querySelector("#stage")?.dataset.view,
          dialogOpen: [...document.querySelectorAll("dialog")].filter((d) => d.open).map((d) => d.id),
          popoverOpen: [...document.querySelectorAll("#menu, #profile-pop")].filter((p) => !p.hidden).map((p) => p.id),
          address: document.querySelector("#home-address")?.value,
          active: document.activeElement?.id || document.activeElement?.tagName,
          calls: (window.__calls || []).slice(-12),
        }));
        throw new Error(`${error.message.split("\n")[0]} state=${JSON.stringify(state)}`);
      });
      await check("error state");
    } finally { await close(); }
  });
}

/** Contrast of every visible text node against its effective background. */
function measureContrast() {
  const parse = (value) => {
    const rgb = value.match(/^rgba?\(([^)]+)\)$/);
    if (rgb) {
      const parts = rgb[1].split(/[ ,/]+/).filter(Boolean).map(Number);
      return { r: parts[0], g: parts[1], b: parts[2], a: parts[3] ?? 1 };
    }
    const srgb = value.match(/^color\(srgb ([^)]+)\)$/);
    if (srgb) {
      const parts = srgb[1].split(/[ /]+/).filter(Boolean).map(Number);
      return { r: parts[0] * 255, g: parts[1] * 255, b: parts[2] * 255, a: parts[3] ?? 1 };
    }
    throw new Error(`unsupported colour ${value}`);
  };
  const over = (top, bottom) => {
    const a = top.a + bottom.a * (1 - top.a);
    const mix = (x, y) => (x * top.a + y * bottom.a * (1 - top.a)) / (a || 1);
    return { r: mix(top.r, bottom.r), g: mix(top.g, bottom.g), b: mix(top.b, bottom.b), a };
  };
  const luminance = ({ r, g, b }) => {
    const channel = (value) => { const s = value / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; };
    return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
  };
  const background = (node) => {
    const layers = [];
    for (let current = node; current; current = current.parentElement) {
      const style = getComputedStyle(current);
      if (style.backgroundImage !== "none") return null;
      layers.push(parse(style.backgroundColor));
      if (layers.at(-1).a === 1) break;
    }
    return layers.reduceRight((below, layer) => over(layer, below), { r: 255, g: 255, b: 255, a: 1 });
  };
  const failures = [];
  let checked = 0;
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let text = walker.nextNode(); text; text = walker.nextNode()) {
    if (!text.textContent.trim()) continue;
    const node = text.parentElement;
    if (!node || node.closest("[hidden], [aria-hidden=true], .sr-only, script, style, svg, dialog:not([open])") || node.closest("[disabled]")) continue;
    const style = getComputedStyle(node);
    if (style.visibility === "hidden" || style.display === "none" || node.offsetParent === null && style.position !== "fixed") continue;
    const bg = background(node);
    if (!bg) continue;
    let opacity = 1;
    for (let current = node; current; current = current.parentElement) opacity *= Number(getComputedStyle(current).opacity);
    const fg = over({ ...parse(style.color), a: parse(style.color).a * opacity }, bg);
    const [light, dark] = [luminance(fg), luminance(bg)].sort((x, y) => y - x);
    const ratio = (light + 0.05) / (dark + 0.05);
    checked += 1;
    if (ratio < 4.5) failures.push(`${ratio.toFixed(2)} "${text.textContent.trim().slice(0, 30)}" <${node.tagName.toLowerCase()}${node.id ? `#${node.id}` : ""}.${[...node.classList].join(".")}>`);
  }
  return { checked, failures };
}

for (const scheme of SCHEMES) {
  test(`body text contrast is at least 4.5:1 (${scheme})`, async () => {
    const { page, close } = await open({ scheme, hash: "#seed" });
    try {
      const start = await page.evaluate(measureContrast);
      assert.ok(start.checked > 15, `measured ${start.checked} text nodes on the start page`);
      assert.deepEqual(start.failures, [], "start page");
      await openMenu(page);
      await page.waitForTimeout(400); // let the popover animation finish: text is measured at full opacity
      const menu = await page.evaluate(measureContrast);
      assert.deepEqual(menu.failures, [], "menu");
      await page.keyboard.press("Escape");
      await page.fill("#home-address", "https://fail.example.com");
      await page.keyboard.press("Enter");
      await page.waitForSelector("#stage[data-view=error]");
      assert.deepEqual((await page.evaluate(measureContrast)).failures, [], "error state");
      await page.click("#rail-add");
      await page.waitForTimeout(400);
      assert.deepEqual((await page.evaluate(measureContrast)).failures, [], "Add server dialog");
      await shot(page, `dialog-${scheme}-desktop`);
    } finally { await close(); }
  });
}

/* ---------- theme: set through the SDK or from the menu ---------- */

const LIGHT_BG = "rgb(243, 245, 250)";
const DARK_BG = "rgb(14, 19, 31)";
const themeState = (page) => page.evaluate(() => ({
  attribute: document.documentElement.getAttribute("data-theme"),
  inline: document.documentElement.getAttribute("style") ?? "",
  bg: getComputedStyle(document.body).backgroundColor,
  styles: [...document.querySelectorAll("style#custom-theme")].map((node) => node.textContent),
  scheme: getComputedStyle(document.documentElement).colorScheme,
}));
const hostTheme = (page, theme) => page.evaluate((payload) => window.__previewEmit("theme-changed", payload), theme);
const menuTheme = async (page, label) => {
  await openMenu(page);
  await page.click(label);
  await page.waitForSelector("#menu", { state: "hidden" });
  // The host answers asynchronously; the shell applies the theme it returns.
  const mode = label.match(/data-theme-mode="(\w+)"/)[1];
  await page.waitForFunction((wanted) => document.querySelector("#theme-modes [aria-checked=true]")?.dataset.themeMode === wanted, mode);
};

test("the default look is unchanged: no theme attribute, inline variables or custom style", async () => {
  for (const [scheme, bg] of [["light", LIGHT_BG], ["dark", DARK_BG]]) {
    const { page, close } = await open({ scheme });
    try {
      const state = await themeState(page);
      assert.equal(state.attribute, null, scheme);
      assert.equal(state.inline, "", scheme);
      assert.deepEqual(state.styles, [], scheme);
      assert.equal(state.bg, bg, scheme);
    } finally { await close(); }
  }
});

for (const viewport of ["desktop", "mobile"]) {
  test(`the Theme menu row switches System, Light and Dark without leaving the page (${viewport})`, async () => {
    const { page, close, problems } = await open({ viewport, scheme: "light", hash: "#seed" });
    try {
      await openMenu(page);
      assert.equal(await page.locator("#menu-theme-label").textContent(), "Theme");
      const fits = await page.evaluate(() => {
        const label = document.querySelector("#menu-theme-label");
        const group = document.querySelector(".menu-theme");
        return label.scrollWidth <= label.clientWidth && group.scrollWidth <= group.clientWidth;
      });
      assert.ok(fits, "the Theme label and its three buttons fit in the menu");
      assert.equal(await page.locator("#theme-modes [aria-checked=true]").textContent(), "System");
      assert.equal(await page.locator("#theme-reset").isDisabled(), true, "nothing to reset yet");
      await page.keyboard.press("Escape");

      await menuTheme(page, '[data-theme-mode="dark"]');
      let state = await themeState(page);
      assert.deepEqual([state.attribute, state.bg, state.scheme], ["dark", DARK_BG, "dark"], "Dark wins over a light OS");
      assert.equal(await page.locator("#stage").getAttribute("data-view"), "start", "the menu does not switch the page");

      await openMenu(page);
      assert.equal(await page.locator("#theme-modes [aria-checked=true]").textContent(), "Dark");
      assert.equal(await page.locator("#theme-reset").isDisabled(), false);
      await page.waitForTimeout(300);
      await shot(page, `theme-menu-dark-${viewport}`);
      await page.keyboard.press("Escape");

      await menuTheme(page, '[data-theme-mode="light"]');
      state = await themeState(page);
      assert.deepEqual([state.attribute, state.bg], ["light", LIGHT_BG]);

      await menuTheme(page, '[data-theme-mode="system"]');
      state = await themeState(page);
      assert.deepEqual([state.attribute, state.bg], [null, LIGHT_BG], "System follows the OS again");
      assert.deepEqual(problems, []);
    } finally { await close(); }
  });
}

test("Light mode wins over a dark OS and the choice survives a reload", async () => {
  const { page, close } = await open({ scheme: "dark" });
  try {
    assert.equal((await themeState(page)).bg, DARK_BG);
    await menuTheme(page, '[data-theme-mode="light"]');
    assert.equal((await themeState(page)).bg, LIGHT_BG);
    await page.reload();
    await page.waitForFunction(() => document.documentElement.getAttribute("data-theme") === "light");
    assert.equal((await themeState(page)).bg, LIGHT_BG, "stored in the host settings, applied on boot");
  } finally { await close(); }
});

test("a theme from a connected app sets mode, every token and one style element", async () => {
  const { page, close, problems } = await open({ scheme: "light", hash: "#seed" });
  try {
    await hostTheme(page, {
      mode: "dark",
      tokens: { "--accent": "#ff6600", "--accent-contrast": "#000000", "--bg": "#202040" },
      css: "#start-title { letter-spacing: 3px; }",
    });
    const state = await themeState(page);
    assert.equal(state.attribute, "dark");
    for (const part of ["--accent: #ff6600", "--accent-contrast: #000000", "--bg: #202040"]) assert.ok(state.inline.includes(part), `${part} in ${state.inline}`);
    assert.equal(state.bg, "rgb(32, 32, 64)", "a token wins over the mode palette");
    assert.deepEqual(state.styles, ["#start-title { letter-spacing: 3px; }"]);
    assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector("#start-title")).letterSpacing), "3px");
    assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector(".btn-primary")).backgroundColor), "rgb(255, 102, 0)");
    await shot(page, "theme-custom-desktop");

    // A new theme replaces the old one completely.
    await hostTheme(page, { mode: "light", tokens: { "--accent": "#00aa88" }, css: "#start-title { letter-spacing: 1px; }" });
    const next = await themeState(page);
    assert.equal(next.attribute, "light");
    assert.ok(!next.inline.includes("--bg") && !next.inline.includes("--accent-contrast"), `old tokens removed: ${next.inline}`);
    assert.ok(next.inline.includes("--accent: #00aa88"));
    assert.deepEqual(next.styles, ["#start-title { letter-spacing: 1px; }"], "still a single style element");

    // No css removes the element.
    await hostTheme(page, { mode: "system", tokens: {} });
    const bare = await themeState(page);
    assert.deepEqual([bare.attribute, bare.inline, bare.styles], [null, "", []]);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("Reset web app theme removes mode, tokens and css, and is only enabled when there is something to reset", async () => {
  const { page, close } = await open({ scheme: "light" });
  try {
    await hostTheme(page, { mode: "dark", tokens: { "--accent": "#ff6600" }, css: "body { outline: 0; }" });
    await openMenu(page);
    assert.equal(await page.locator("#theme-reset").isDisabled(), false);
    await page.click("#theme-reset");
    await page.waitForFunction(() => !document.getElementById("custom-theme"));
    const state = await themeState(page);
    assert.deepEqual([state.attribute, state.inline, state.styles, state.bg], [null, "", [], LIGHT_BG]);
    assert.ok(await page.evaluate(() => window.__calls.includes("reset_theme")));
    assert.equal(await page.evaluate(() => localStorage.getItem("dockpanda.theme")), null, "the cached copy is dropped too");
    await openMenu(page);
    assert.equal(await page.locator("#theme-reset").isDisabled(), true);
    // Also after a reload: the host stores nothing.
    await page.keyboard.press("Escape");
    await page.reload();
    await page.waitForFunction(() => window.__calls?.includes("get_theme"));
    await page.waitForTimeout(200);
    assert.deepEqual((await themeState(page)).styles, []);
  } finally { await close(); }
});

test("theme css and token values are data: markup and unknown names never reach the page", async () => {
  const { page, close, problems } = await open({ scheme: "light" });
  try {
    await hostTheme(page, {
      mode: "light",
      tokens: { "--ok": "red", "NotAToken": "red", "--Bad": "red", "--num": 5 },
      css: "</style><img id=injected src=x onerror=\"window.__pwned=1\"><style>",
    });
    await page.waitForTimeout(200);
    const result = await page.evaluate(() => ({
      injected: Boolean(document.getElementById("injected")),
      pwned: window.__pwned ?? null,
      inline: document.documentElement.getAttribute("style") ?? "",
      styles: document.querySelectorAll("style#custom-theme").length,
    }));
    assert.deepEqual([result.injected, result.pwned, result.styles], [false, null, 1]);
    assert.equal(result.inline.trim(), "--ok: red;");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

for (const scheme of SCHEMES) {
  test(`the Theme menu keeps body text contrast above 4.5:1 (${scheme})`, async () => {
    const { page, close } = await open({ scheme, hash: "#seed" });
    try {
      await openMenu(page);
      await page.waitForTimeout(400);
      assert.deepEqual((await page.evaluate(measureContrast)).failures, [], "menu with the Theme row");
      await shot(page, `theme-menu-${scheme}-desktop`);
    } finally { await close(); }
  });
}

for (const preset of ["ocean", "midnight"]) {
  for (const viewport of ["desktop", "mobile"]) {
    test(`the ${preset} example theme keeps text readable and applies every token (${viewport})`, async () => {
      const theme = JSON.parse(readFileSync(new URL(`../examples/theme-presets/${preset}.json`, import.meta.url), "utf8"));
      const { page, close, problems } = await open({ viewport, scheme: preset === "ocean" ? "dark" : "light", hash: "#seed" });
      try {
        await hostTheme(page, theme);
        const state = await themeState(page);
        assert.equal(state.attribute, theme.mode);
        for (const [name, value] of Object.entries(theme.tokens)) assert.ok(state.inline.includes(`${name}: ${value}`), `${name} applied`);
        assert.deepEqual(state.styles, [theme.css]);
        const start = await page.evaluate(measureContrast);
        assert.ok(start.checked > 15);
        assert.deepEqual(start.failures, [], "start page");
        await openMenu(page);
        await page.waitForTimeout(400);
        assert.deepEqual((await page.evaluate(measureContrast)).failures, [], "menu");
        await shot(page, `theme-${preset}-${viewport}`);
        await page.keyboard.press("Escape");
        await page.click("#rail-add");
        await page.waitForTimeout(400);
        assert.deepEqual((await page.evaluate(measureContrast)).failures, [], "Add server dialog");
        assert.deepEqual(problems, []);
      } finally { await close(); }
    });
  }
}

/* ---------- whole-look themes: separate surfaces, gradients, no flash on boot ---------- */

const oceanTheme = () => JSON.parse(readFileSync(new URL("../examples/theme-presets/ocean.json", import.meta.url), "utf8"));
const surfaces = (page) => page.evaluate(() => {
  const look = (selector) => {
    const node = document.querySelector(selector);
    const style = getComputedStyle(node);
    return {
      background: style.backgroundColor,
      image: style.backgroundImage,
      color: style.color,
      border: style.borderTopColor + style.borderRightColor + style.borderBottomColor + style.borderLeftColor,
      shadow: style.boxShadow,
      radius: style.borderTopLeftRadius,
    };
  };
  return {
    page: look("body"), header: look(".toolbar"), rail: look(".rail"), menu: look("#menu"),
    card: look(".card-open"), input: look("#home-address"), font: getComputedStyle(document.body).fontFamily,
  };
});

test("applying the ocean example re-tones the header, menu, rail, cards and inputs independently", async () => {
  const { page, close, problems } = await open({ scheme: "light", hash: "#seed" });
  try {
    await openMenu(page); // the menu has to be visible to be measured
    const before = await surfaces(page);
    await page.keyboard.press("Escape");
    await hostTheme(page, oceanTheme());
    await openMenu(page);
    await page.waitForTimeout(400);
    const after = await surfaces(page);
    for (const part of ["header", "rail", "menu", "card", "input"]) {
      assert.notDeepEqual(after[part], before[part], `${part} changed`);
    }
    assert.equal(after.header.background, "rgb(11, 95, 110)", "header fill");
    assert.equal(after.header.color, "rgb(255, 255, 255)", "header text");
    assert.match(after.rail.image, /linear-gradient/, "the rail is a gradient");
    assert.equal(after.menu.background, "rgb(244, 251, 252)", "menu fill");
    assert.equal(after.menu.radius, "16px", "menu radius");
    assert.equal(after.card.radius, "20px", "card radius");
    assert.match(after.page.image, /linear-gradient/, "the page background is a gradient");
    assert.match(after.font, /Trebuchet/, "font family");
    // The parts are independent: a menu-only change leaves the header and rail alone.
    const keep = { header: after.header, rail: after.rail, card: after.card };
    await hostTheme(page, { ...oceanTheme(), tokens: { ...oceanTheme().tokens, "--menu-bg": "#ffeedd", "--menu-fg": "#220000" } });
    const next = await surfaces(page);
    assert.equal(next.menu.background, "rgb(255, 238, 221)");
    assert.deepEqual({ header: next.header, rail: next.rail, card: next.card }, keep);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("gradient tokens apply and the default look still has none", async () => {
  const { page, close } = await open({ scheme: "dark" });
  try {
    assert.equal((await surfaces(page)).page.image, "none");
    await hostTheme(page, { mode: "dark", tokens: { "--page-bg": "radial-gradient(600px 400px at 20% 0%, #1b1840 0%, #0b0b14 70%)", "--header-bg": "linear-gradient(90deg, #11112a, #1e1e3a)" } });
    const look = await surfaces(page);
    assert.match(look.page.image, /radial-gradient/);
    assert.match(look.header.image, /linear-gradient/);
    await hostTheme(page, { mode: "system", tokens: {} });
    assert.equal((await surfaces(page)).page.image, "none");
  } finally { await close(); }
});

test("the stored theme is on the page before the first paint, without waiting for main.js", async () => {
  const theme = { mode: "dark", tokens: { "--accent": "#ff6600", "--page-bg": "linear-gradient(180deg, #101030, #000010)" }, css: "#start-title { letter-spacing: 2px; }" };
  const context = await browser.newContext({ viewport: VIEWPORTS.desktop, colorScheme: "light" });
  await context.addInitScript((value) => localStorage.setItem("dockpanda.theme", value), JSON.stringify(theme));
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  try {
    // main.js, which asks the host for the theme, is held back; the boot script must not need it.
    await page.route("**/main.js", async (route) => { await new Promise((resolve) => setTimeout(resolve, 1500)); await route.continue(); });
    await page.goto(base, { waitUntil: "commit" });
    await page.waitForFunction(() => document.documentElement.getAttribute("data-theme") === "dark" && document.getElementById("custom-theme"), null, { timeout: 1200 });
    const early = await page.evaluate(() => ({
      mainRan: Boolean(window.__calls),
      accent: document.documentElement.style.getPropertyValue("--accent"),
      image: getComputedStyle(document.body).backgroundImage,
      css: document.getElementById("custom-theme").textContent,
    }));
    assert.equal(early.mainRan, false, "main.js has not run yet");
    assert.equal(early.accent, "#ff6600");
    assert.match(early.image, /linear-gradient/);
    assert.equal(early.css, theme.css);
    // Once main.js runs, the host (no theme stored) is authoritative and clears the cached look.
    await page.waitForFunction(() => window.__calls?.includes("get_theme"));
    await page.waitForFunction(() => document.documentElement.getAttribute("data-theme") === null);
    assert.equal(await page.evaluate(() => localStorage.getItem("dockpanda.theme")), null);
  } finally { await context.close(); }
});

/* ---------- app manifest: editor, templates, auto-hide and shortcut keys ---------- */

const bodyClasses = (page) => page.evaluate(() => [...document.body.classList].sort());
/** The size of a bar once its slide has finished (it animates when an auto-hidden bar comes or goes). */
const settledSize = (page, selector, axis) => page.evaluate(({ selector, axis }) => new Promise((resolve) => {
  const read = () => Math.round(document.querySelector(selector).getBoundingClientRect()[axis]);
  let last = read();
  let since = performance.now();
  const tick = () => {
    const now = read();
    if (now !== last) { last = now; since = performance.now(); }
    if (performance.now() - since >= 300) resolve(now); else requestAnimationFrame(tick);
  };
  tick();
}), { selector, axis });
const railWidth = (page) => settledSize(page, "#rail", "width");
const toolbarHeight = (page) => settledSize(page, "#toolbar", "height");
const lastChrome = (page) => page.evaluate(() => window.__callArgs.filter((item) => item.command === "set_chrome_layout").at(-1)?.args);
const calls = (page, name) => page.evaluate((command) => window.__calls.filter((item) => item === command).length, name);

/** Types the address and waits for the site check to finish, so the dialog stops moving under the pointer. */
async function typeAddress(page, url) {
  await page.fill("#server-url", url);
  await page.press("#server-url", "Tab");
  await page.waitForFunction(() => !document.querySelector("#app-preview").hidden && !/Checking/.test(document.querySelector("#app-preview-name").textContent));
}

/** Adds a server from the Kiosk template through the dialog and opens it. */
async function addKiosk(page) {
  await page.click("#rail-add");
  await typeAddress(page, "https://wall.example.com");
  await page.click("#manifest-advanced > summary");
  await page.selectOption("#manifest-template", "kiosk");
  await page.click("#server-save-open");
  await page.waitForFunction(() => document.body.dataset.mode === "app");
}

const revealed = (page, part) => page.evaluate((name) => document.body.classList.contains(`reveal-${name}`), part);

test("edge reveal: hover intent, hot zones, hide delay and the thin strip", async () => {
  const { page, close, problems } = await open({ scheme: "dark" });
  try {
    await addKiosk(page);
    assert.equal(await railWidth(page), 6);

    // A pointer that only grazes the strip never reveals the rail.
    await page.mouse.move(2, 400);
    await page.waitForTimeout(40);
    await page.mouse.move(700, 450);
    await page.waitForTimeout(500);
    assert.equal(await revealed(page, "sidebar"), false, "the pointer must rest for the hover intent");

    // The left 16px and the top 24px are hot zones, wider than the 6px strip.
    await page.mouse.move(12, 400);
    await page.waitForFunction(() => document.body.classList.contains("reveal-sidebar"));
    assert.equal(await railWidth(page), 64);
    assert.deepEqual(await lastChrome(page), { rail: 64, toolbar: 6, bar: 56, scale: 1 }, "the panel is inset by the real rail width (the bottom bar size only counts on narrow windows)");

    // The rail stays while the pointer is on it, goes about 600ms after the pointer leaves.
    await page.mouse.move(30, 400);
    await page.waitForTimeout(900);
    assert.equal(await revealed(page, "sidebar"), true);
    await page.mouse.move(700, 450);
    await page.waitForTimeout(300);
    assert.equal(await revealed(page, "sidebar"), true, "still there before the hide delay is over");
    await page.waitForFunction(() => !document.body.classList.contains("reveal-sidebar"));
    assert.equal(await railWidth(page), 6, "the strip is left");
    assert.deepEqual(await lastChrome(page), { rail: 6, toolbar: 6, bar: 6, scale: 1 }, "and the panel gets the room back");

    await page.mouse.move(700, 20);
    await page.waitForFunction(() => document.body.classList.contains("reveal-header"));
    assert.equal(await toolbarHeight(page), 58);
    assert.equal((await lastChrome(page)).toolbar, 58, "the panel is inset by the real header height");
    await page.mouse.move(700, 450);
    await page.waitForFunction(() => !document.body.classList.contains("reveal-header"));
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("edge reveal: an open menu keeps the revealed header until it closes", async () => {
  const { page, close, problems } = await open({ scheme: "light" });
  try {
    await addKiosk(page);
    await page.mouse.move(700, 2);
    await page.waitForFunction(() => document.body.classList.contains("reveal-header"));
    await openMenu(page);
    await page.waitForSelector("#menu:not([hidden])");
    await page.mouse.move(700, 600);
    await page.waitForTimeout(1500);
    assert.equal(await revealed(page, "header"), true, "nothing hides while a menu is open");
    await page.mouse.click(700, 620); // a click outside closes the menu; the header goes once nothing holds it
    await page.waitForSelector("#menu", { state: "hidden" });
    await page.waitForFunction(() => !document.body.classList.contains("reveal-header"));
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("edge reveal: with Reveal on edge off the pointer reveals nothing, only the keyboard does", async () => {
  const { page, close, problems } = await open({ scheme: "dark" });
  try {
    await page.click("#rail-add");
    await typeAddress(page, "https://wall.example.com");
    await page.click("#manifest-advanced > summary");
    await page.selectOption("#manifest-template", "kiosk");
    await page.click('#manifest-advanced .me-tab[data-tab="json"]');
    const draft = JSON.parse(await page.inputValue("#manifest-json"));
    draft.display = { ...draft.display, revealOnEdge: false };
    await page.fill("#manifest-json", JSON.stringify(draft));
    await page.click("#server-save-open");
    await page.waitForFunction(() => document.body.dataset.mode === "app");
    await page.waitForFunction(() => document.body.classList.contains("autohide-sidebar"));
    await page.mouse.move(2, 400);
    await page.waitForTimeout(600);
    await page.mouse.move(700, 2);
    await page.waitForTimeout(600);
    assert.deepEqual((await bodyClasses(page)).filter((name) => /reveal/.test(name)), [], "touching the edges does nothing");
    assert.equal(await railWidth(page), 6);
    assert.equal(await toolbarHeight(page), 6);
    // The kiosk template's shortcut key shows the header for good, so the keyboard still gets it back.
    await page.keyboard.press("Control+Shift+H");
    await page.waitForFunction(() => !document.body.classList.contains("autohide-header"));
    assert.equal(await toolbarHeight(page), 58);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("Advanced: manifest stays in sync with the simple fields and validates live", async () => {
  const { page, close, problems } = await open({ scheme: "dark" });
  try {
    await page.click("#rail-add");
    await typeAddress(page, "https://board.example.com");
    await page.fill("#server-name", "Board");
    await page.click("#manifest-advanced > summary");
    await page.click('#manifest-advanced .me-tab[data-tab="json"]');
    const draft = async () => JSON.parse(await page.inputValue("#manifest-json"));
    assert.equal((await draft()).name, "Board");
    assert.equal((await draft()).display.addressBar, false);
    await page.check("#server-address");
    assert.equal((await draft()).display.addressBar, true, "a switch updates the JSON");
    await page.waitForFunction(() => document.querySelector("#manifest-status").textContent.startsWith("Valid"));

    // Editing the JSON updates the fields, and unknown keys are kept with a warning.
    await page.fill("#manifest-json", JSON.stringify({ name: "Renamed", url: "https://board.example.com", display: { addressBar: false, fullscreen: true }, "x-future": 1 }));
    await page.waitForFunction(() => document.querySelector("#server-name").value === "Renamed");
    assert.equal(await page.isChecked("#server-fullscreen"), true);
    assert.equal(await page.isChecked("#server-address"), false);
    await page.waitForFunction(() => /\/x-future: not a manifest field/.test(document.querySelector("#manifest-status").textContent));
    await shot(page, "manifest-add-dark-desktop");

    // Problems come with their JSON pointer; broken JSON says so; Save & open refuses.
    await page.fill("#manifest-json", JSON.stringify({ name: "x", url: "https://board.example.com", display: { sidebar: true }, shortcuts: [{ key: "Ctrl+R", action: "explode" }] }));
    await page.waitForFunction(() => /\/display\/sidebar: not a manifest field/.test(document.querySelector("#manifest-status").textContent));
    assert.match(await page.textContent("#manifest-status"), /\/shortcuts\/0\/action/);
    await page.fill("#manifest-json", "{ nope");
    await page.waitForFunction(() => /Not valid JSON/.test(document.querySelector("#manifest-status").textContent));
    await page.click("#server-save-open");
    await page.waitForFunction(() => document.querySelector("#server-status").textContent === "Fix the manifest first.");
    assert.equal(await calls(page, "create_from_manifest"), 0);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

for (const scheme of SCHEMES) {
  test(`a kiosk template hides the rail and header until the pointer touches the edge (${scheme})`, async () => {
    const { page, close, problems } = await open({ scheme });
    try {
      await addKiosk(page);
      assert.deepEqual((await bodyClasses(page)).filter((name) => /autohide|reveal/.test(name)), ["autohide-header", "autohide-sidebar"]);
      assert.equal(await railWidth(page), 6, "only a thin strip of the rail is left");
      assert.equal(await toolbarHeight(page), 6, "only a thin strip of the header is left");
      assert.equal(await page.evaluate(() => document.querySelector("#rail-apps").getBoundingClientRect().width > 0 && getComputedStyle(document.querySelector("#rail-apps")).visibility), "hidden");
      assert.ok(await calls(page, "set_chrome_layout") >= 1, "the host is told how big the chrome really is");
      assert.deepEqual(await lastChrome(page), { rail: 6, toolbar: 6, bar: 6, scale: 1 }, "it reports the thin strips, so the panel never covers them");
      await shot(page, `manifest-kiosk-${scheme}-desktop`);

      await page.mouse.move(2, 400);
      await page.waitForFunction(() => document.body.classList.contains("reveal-sidebar"));
      assert.equal(await railWidth(page), 64, "touching the left edge brings the rail back");
      assert.equal((await lastChrome(page)).rail, 64, "the panel is inset by exactly the rail's real width");
      await shot(page, `manifest-kiosk-${scheme}-revealed`);
      await page.mouse.move(700, 450);
      await page.waitForFunction(() => !document.body.classList.contains("reveal-sidebar"));
      assert.equal(await railWidth(page), 6);

      await page.mouse.move(700, 2);
      await page.waitForFunction(() => document.body.classList.contains("reveal-header"));
      assert.equal(await toolbarHeight(page), 58, "touching the top edge brings the header back");
      await page.mouse.move(700, 450);
      await page.waitForFunction(() => !document.body.classList.contains("reveal-header"));

      // The template's shortcut keys: Ctrl+Shift+H shows the header for good, again hides it.
      await page.keyboard.press("Control+Shift+H");
      await page.waitForFunction(() => !document.body.classList.contains("autohide-header"));
      assert.equal(await toolbarHeight(page), 58);
      await page.keyboard.press("Control+Shift+H");
      await page.waitForFunction(() => document.body.classList.contains("autohide-header"));

      // Leaving the app brings the full chrome back.
      await page.mouse.move(2, 400);
      await page.waitForFunction(() => document.body.classList.contains("reveal-sidebar"));
      await page.click("#rail-home");
      await page.waitForFunction(() => document.body.dataset.mode === "home");
      assert.deepEqual((await bodyClasses(page)).filter((name) => /autohide|reveal/.test(name)), []);
      assert.equal(await railWidth(page), 64);
      assert.deepEqual(problems, []);
    } finally { await close(); }
  });
}

test("the kiosk strip works on a phone-sized window too", async () => {
  const { page, close } = await open({ viewport: "mobile", scheme: "dark" });
  try {
    await page.click("#start-add");
    await typeAddress(page, "https://wall.example.com");
    await page.click("#manifest-advanced > summary");
    await page.selectOption("#manifest-template", "kiosk");
    await page.click("#server-save-open");
    await page.waitForFunction(() => document.body.dataset.mode === "app");
    const bar = await settledSize(page, "#rail", "height");
    assert.ok(bar <= 6 + 1, `the bottom bar is a strip (${bar}px)`);
    await shot(page, "manifest-kiosk-dark-mobile");
  } finally { await close(); }
});

test("Edit manifest in the menu changes the app, rejects problems and the menu stays a menu", async () => {
  const { page, close, problems } = await open({ scheme: "light", hash: "#seed" });
  try {
    await page.click('.rail-btn[data-label="Docs"]');
    await page.waitForFunction(() => document.body.dataset.mode === "app");
    await openMenu(page);
    assert.equal(await page.evaluate(() => document.querySelector("#menu").getAttribute("role")), "menu");
    await page.click("#menu-manifest");
    await page.waitForSelector("#manifest-dialog[open]");
    await page.waitForFunction(() => document.querySelector("#manifest-edit-json").value.includes("schema"));
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    const manifest = JSON.parse(await page.inputValue("#manifest-edit-json"));
    assert.equal(manifest.name, "Docs");
    assert.equal(manifest.display.addressBar, true, "the old showAddressBar field is in the manifest");
    await shot(page, "manifest-edit-light-desktop");

    manifest.shortcuts = [{ key: "Ctrl+R", action: "explode" }];
    await page.fill("#manifest-edit-json", JSON.stringify(manifest));
    await page.waitForFunction(() => /^Invalid: \/shortcuts\/0\/action/.test(document.querySelector("#manifest-edit-status").textContent));
    await page.click("#manifest-close");
    await page.waitForFunction(() => !document.querySelector("#manifest-dialog").open);
    assert.equal(await page.evaluate(() => window.__calls.filter((call) => call === "set_manifest").length), 0, "an invalid manifest is never saved");
    await openMenu(page);
    await page.click("#menu-manifest");
    await page.waitForSelector("#manifest-dialog[open]");
    await page.waitForFunction(() => document.querySelector("#manifest-edit-json").value.includes("schema"));
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');

    manifest.shortcuts = [{ key: "Alt+K", action: "focusAddress" }];
    manifest.display.autoHideHeader = true;
    manifest.theme = { mode: "dark", tokens: { "--accent": "#ff6600" } };
    await page.fill("#manifest-edit-json", JSON.stringify(manifest));
    await page.waitForFunction(() => /^Saved/.test(document.querySelector("#manifest-edit-status").textContent));
    assert.equal(await page.evaluate(() => document.querySelector("#manifest-dialog").open), true, "the dialog stays open after a save");
    await page.click("#manifest-close");
    await page.waitForFunction(() => !document.querySelector("#manifest-dialog").open);
    await page.waitForFunction(() => document.body.classList.contains("autohide-header"));
    // The app's own theme applies while it is focused and goes away when the app does.
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "dark");
    assert.match(await page.evaluate(() => document.documentElement.style.cssText), /--accent: #ff6600/);
    await page.keyboard.press("Alt+K");
    await page.waitForFunction(() => document.activeElement && document.activeElement.id === "address");
    await page.click("#rail-home");
    await page.waitForFunction(() => document.body.dataset.mode === "home");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme ?? null), null, "the global look is back");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("a manifest page works in a narrow dark window without horizontal scrolling", async () => {
  const { page, close } = await open({ viewport: "mobile", scheme: "dark", hash: "#seed" });
  try {
    await page.click('.rail-btn[data-label="Docs"]');
    await openMenu(page);
    await page.click("#menu-manifest");
    await page.waitForSelector("#manifest-dialog[open]");
    await page.waitForFunction(() => document.querySelector("#manifest-edit-json").value.includes("schema"));
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    await shot(page, "manifest-edit-dark-mobile");
  } finally { await close(); }
});

/* ---------- generated form and schema autocomplete ---------- */

async function openEdit(page, label = "Docs") {
  await page.click(`.rail-btn[data-label="${label}"]`);
  await page.waitForFunction(() => document.body.dataset.mode === "app");
  await openMenu(page);
  await page.click("#menu-manifest");
  await page.waitForSelector("#manifest-dialog[open]");
  await page.waitForFunction(() => document.querySelector("#manifest-edit-json").value.includes("schema"));
}

test("the Edit manifest form is generated from the schema, and a new schema field needs no shell code", async () => {
  const { page, context, close, problems } = await open({ scheme: "dark", hash: "#seed" });
  try {
    // A brand new field, added to the schema only: a toggle, a select and a color.
    await context.route("**/contracts/manifest.schema.json", async (route) => {
      const response = await route.fetch();
      const schema = await response.json();
      schema.properties.dimWhenIdle = { type: "boolean", title: "Dim when idle", description: "Brand new setting.", default: false, "x-widget": "toggle", "x-group": "display" };
      schema.properties.density = { type: "string", title: "Density", description: "Spacing of the app.", enum: ["cozy", "compact"], "x-group": "look" };
      schema.properties.badgeColor = { type: "string", title: "Badge color", description: "Color of the unread badge.", "x-widget": "color", "x-group": "look" };
      await route.fulfill({ response, json: schema });
    });
    await page.reload();
    await page.waitForFunction(() => window.__calls?.includes("list_shortcuts"));
    await openEdit(page);

    for (const group of ["general", "display", "keys", "window", "look", "advanced", "other"]) assert.equal(await page.locator(`#manifest-edit-editor .sf-group[data-group="${group}"]`).count(), 1, `group ${group}`);
    assert.match(await page.textContent('#manifest-edit-editor [data-path="display.autoHideSidebar"]'), /Auto-hide sidebar/);
    assert.match(await page.textContent('#manifest-edit-editor [data-path="display.autoHideSidebar"]'), /Touch the left edge/, "the description comes from the schema");
    for (const path of ["dimWhenIdle", "density", "badgeColor"]) assert.equal(await page.locator(`#manifest-edit-editor [data-path="${path}"]`).count(), 1, `${path} is rendered with no shell code`);
    assert.deepEqual(await page.locator("#sf-edit-density option").allTextContents(), ["Not set", "cozy", "compact"]);
    await shot(page, "manifest-form-dark-desktop");

    await page.check("#sf-edit-display-autoHideSidebar");
    await page.check("#sf-edit-dimWhenIdle");
    await page.selectOption("#sf-edit-density", "compact");
    await page.fill("#sf-edit-badgeColor", "#ff6600");
    await page.click('#manifest-edit-editor .sf-add');
    await page.fill("#manifest-edit-editor .sf-binding:last-child .sf-key", "Ctrl+Shift+K");
    await page.fill("#manifest-edit-editor .sf-binding:last-child .sf-action", "toggleSidebar");
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    const manifest = JSON.parse(await page.inputValue("#manifest-edit-json"));
    assert.equal(manifest.display.autoHideSidebar, true);
    assert.equal(manifest.dimWhenIdle, true);
    assert.equal(manifest.density, "compact");
    assert.equal(manifest.badgeColor, "#ff6600");
    assert.deepEqual(manifest.shortcuts.at(-1), { key: "Ctrl+Shift+K", action: "toggleSidebar" });

    // A field the host knows nothing about is still stored and shown (unknown fields use a JSON editor).
    await page.click('#manifest-dialog .me-tab[data-tab="form"]');
    await page.fill('#manifest-edit-editor .sf-group[data-group="other"] textarea', '{ "x-note": { "a": 1 } }');
    await page.waitForFunction(() => /^Saved/.test(document.querySelector("#manifest-edit-status").textContent));
    await page.click("#manifest-close");
    await page.waitForFunction(() => !document.querySelector("#manifest-dialog").open);
    await page.waitForFunction(() => document.body.classList.contains("autohide-sidebar"));
    const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("dockpanda-preview")).shortcuts.find((item) => item.name === "Docs").manifest);
    assert.deepEqual(stored["x-note"], { a: 1 }, "unknown fields are kept");
    assert.equal(stored.dimWhenIdle, true, "a field with no registered behaviour is stored as it is");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("chrome and zoom keys are in the generated form with help text, and default to on for a new app", async () => {
  const { page, close, problems } = await open({ scheme: "dark", hash: "#seed" });
  try {
    // A new app: the generated form shows every chrome key and pinch zoom on, without the draft spelling them out.
    await page.click("#rail-add");
    await typeAddress(page, "https://zoom.example.com");
    await page.click("#manifest-advanced > summary");
    for (const [id, title] of [["display-autoHideSidebar", "Auto-hide sidebar"], ["display-autoHideHeader", "Auto-hide header"], ["display-revealOnEdge", "Reveal on edge"], ["display-hideWindowControls", "Hide window controls"], ["display-hidePanelIcons", "Hide panel icons"], ["window-pinchZoom", "Pinch zoom"]]) {
      assert.equal(await page.isChecked(`#sf-add-${id}`), true, `${title} is on for a new app`);
    }
    assert.equal(await page.isChecked("#sf-add-display-startMinimized"), false, "start minimized stays off");
    await page.click("#server-cancel").catch(() => page.keyboard.press("Escape"));
    await page.waitForFunction(() => !document.querySelector("#server-dialog")?.open);

    // An app saved before these keys existed keeps its explicit values; the new keys take the defaults.
    await openEdit(page);
    const field = (path) => `#manifest-edit-editor [data-path="${path}"]`;
    const expected = [
      ["display.revealOnEdge", "Reveal on edge", true], ["display.hideWindowControls", "Hide window controls", true], ["display.hidePanelIcons", "Hide panel icons", true],
      ["window.pinchZoom", "Pinch zoom", true],
    ];
    for (const [path, title, on] of expected) {
      assert.equal(await page.locator(field(path)).count(), 1, `${path} is in the form`);
      assert.match(await page.textContent(field(path)), new RegExp(title));
      assert.equal(await page.isChecked(`#sf-edit-${path.replace(".", "-")}`), on, `${path} is on by default`);
    }
    assert.doesNotMatch(await page.textContent(field("display.revealOnEdge")), /later release/);
    assert.match(await page.textContent(field("display.hideWindowControls")), /custom title bar/);
    assert.match(await page.textContent(field("display.hidePanelIcons")), /Alt\+F/);
    for (const path of ["display.hideWindowControls", "display.hidePanelIcons"]) assert.doesNotMatch(await page.textContent(field(path)), /later release/);
    assert.match(await page.textContent(field("window.pinchZoom")), /Ctrl\+0/);
    assert.equal(await page.isChecked("#sf-edit-display-autoHideSidebar"), false, "an explicit false is kept");
    assert.equal(await page.isChecked("#sf-edit-display-autoHideHeader"), false, "an explicit false is kept");
    await page.locator(field("window.pinchZoom")).scrollIntoViewIfNeeded();
    await shot(page, "manifest-chrome-keys-dark-desktop");

    // The stored-only keys round trip through Save.
    await page.uncheck("#sf-edit-display-hidePanelIcons");
    await page.uncheck("#sf-edit-window-pinchZoom");
    await page.waitForFunction(() => /^Saved/.test(document.querySelector("#manifest-edit-status").textContent));
    await page.click("#manifest-close");
    await page.waitForFunction(() => !document.querySelector("#manifest-dialog").open);
    const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("dockpanda-preview")).shortcuts.find((item) => item.name === "Docs").manifest);
    assert.equal(stored.display.hidePanelIcons, false);
    assert.equal(stored.display.revealOnEdge, true);
    assert.equal(stored.window.pinchZoom, false);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("the menu offers Reset zoom (Ctrl+0) only while the page is zoomed", async () => {
  for (const scheme of SCHEMES) {
    const { page, close, problems } = await open({ scheme, hash: "#seed" });
    try {
      await page.click('.rail-btn[data-label="Docs"]');
      await page.waitForFunction(() => document.body.dataset.mode === "app");
      const menuRow = "#menu-reset-zoom";
      await openMenu(page);
      await page.waitForSelector("#menu:not([hidden])");
      assert.equal(await page.isHidden(menuRow), true, "no row at 100%");
      await page.keyboard.press("Escape");

      await page.evaluate(() => { window.__previewZoom = 1.25; });
      await openMenu(page);
      await page.waitForSelector(`${menuRow}:not([hidden])`);
      assert.match(await page.textContent(menuRow), /Reset zoom/);
      assert.match(await page.textContent(menuRow), /Ctrl\+0/);
      assert.equal(await page.getAttribute(menuRow, "title"), "The page is zoomed to 125%");
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
      await shot(page, `menu-reset-zoom-${scheme}-desktop`);
      await page.click(menuRow);
      await page.waitForFunction(() => window.__calls.includes("reset_active_zoom") && window.__previewZoom === 1);
      await page.waitForSelector("#menu", { state: "hidden" });

      await openMenu(page);
      await page.waitForSelector("#menu:not([hidden])");
      await page.waitForFunction(() => window.__calls.filter((call) => call === "active_panel_zoom").length >= 3);
      await page.waitForTimeout(100);
      assert.equal(await page.isHidden(menuRow), true, "the row goes away once the page is back at 100%");
      assert.deepEqual(problems, []);
    } finally { await close(); }
  }
});

test("Reset zoom fits a narrow window without horizontal scrolling", async () => {
  const { page, close, problems } = await open({ viewport: "mobile", scheme: "dark", hash: "#seed" });
  try {
    await page.click('.rail-btn[data-label="Docs"]');
    await page.waitForFunction(() => document.body.dataset.mode === "app");
    await page.evaluate(() => { window.__previewZoom = 0.8; });
    await openMenu(page);
    await page.waitForSelector("#menu-reset-zoom:not([hidden])");
    assert.equal(await page.getAttribute("#menu-reset-zoom", "title"), "The page is zoomed to 80%", "a zoom below 100% shows the row too");
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    const box = await page.locator("#menu").boundingBox();
    assert.ok(box.x >= 0 && box.x + box.width <= 390, "the menu stays inside the window");
    await shot(page, "menu-reset-zoom-dark-mobile");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

/** Types into the JSON view of the Edit manifest dialog from an empty document. */
async function typeJson(page, text) {
  await page.click('#manifest-dialog .me-tab[data-tab="json"]');
  await page.click("#manifest-edit-json");
  await page.keyboard.press("Control+A");
  await page.keyboard.press("Delete");
  await page.keyboard.type(text);
}
const options = (page) => page.locator("#manifest-edit-json-pop .me-opt strong").allTextContents();

test("the manifest editor completes keys and enum values from the schema, and shows descriptions", async () => {
  const { page, close, problems } = await open({ scheme: "light", hash: "#seed" });
  try {
    await openEdit(page);
    // Typing a quote at a key position opens the key list, filtered as you type, with descriptions.
    await typeJson(page, '{"dis');
    await page.waitForSelector("#manifest-edit-json-pop:not([hidden])");
    assert.deepEqual(await options(page), ["display"]);
    assert.match(await page.textContent("#manifest-edit-json-pop .me-opt small"), /How the app is presented/);
    await shot(page, "manifest-complete-light-desktop");
    await page.keyboard.press("Tab");
    assert.equal(await page.inputValue("#manifest-edit-json"), '{"display": }');

    // Keys already used are not offered again.
    await page.keyboard.type('{"fullscreen": true, "');
    await page.waitForSelector("#manifest-edit-json-pop:not([hidden])");
    const keys = await options(page);
    assert.ok(keys.includes("addressBar") && keys.includes("autoHideHeader") && !keys.includes("fullscreen"), keys.join());

    // true / false for a toggle, with Ctrl+Space.
    await typeJson(page, '{"display": {"addressBar": ');
    await page.keyboard.press("Control+Space");
    await page.waitForSelector("#manifest-edit-json-pop:not([hidden])");
    assert.deepEqual(await options(page), ["true", "false"]);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue("#manifest-edit-json"), '{"display": {"addressBar": false}}');

    // Enum values.
    await typeJson(page, '{"theme": {"mode": "');
    await page.waitForSelector("#manifest-edit-json-pop:not([hidden])");
    assert.deepEqual(await options(page), ["light", "dark", "system"]);
    await page.keyboard.type("da");
    assert.deepEqual(await options(page), ["dark"]);
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue("#manifest-edit-json"), '{"theme": {"mode": "dark"}}');

    // Action examples inside a shortcut entry.
    await typeJson(page, '{"shortcuts": [{"key": "Ctrl+R", "action": "');
    await page.waitForSelector("#manifest-edit-json-pop:not([hidden])");
    assert.ok((await options(page)).includes("toggleSidebar"));
    await page.keyboard.press("Escape");
    assert.equal(await page.locator("#manifest-edit-json-pop").isHidden(), true);
    assert.equal(await page.evaluate(() => document.querySelector("#manifest-dialog").open), true, "Escape closes the list, not the dialog");

    // Hovering a key shows its description.
    await page.fill("#manifest-edit-json", '{\n  "display": {\n    "addressBar": true\n  }\n}');
    const where = await page.evaluate(() => { const area = document.querySelector("#manifest-edit-json"); const style = getComputedStyle(area); const rect = area.getBoundingClientRect(); return { x: rect.left + parseFloat(style.paddingLeft) + 6 * 7.83, y: rect.top + parseFloat(style.paddingTop) + 1.5 * parseFloat(style.lineHeight) }; });
    await page.mouse.move(where.x, where.y);
    await page.waitForFunction(() => /How the app is presented/.test(document.querySelector("#manifest-edit-json").title));
    assert.match(await page.textContent("#manifest-edit-json-hint"), /display: Display/);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("a stale blur does not close the completion list the editor just opened", async () => {
  const { page, close } = await open({ scheme: "light", hash: "#seed" });
  try {
    await openEdit(page);
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    await page.click("#manifest-edit-json");
    // Leave the editor and come straight back: the first blur's delayed close must not hit the new list.
    const popupHiddenAfter = await page.evaluate(async () => {
      const area = document.querySelector("#manifest-edit-json");
      const pop = document.querySelector("#manifest-edit-json-pop");
      area.blur();
      area.focus();
      area.value = '{"';
      area.setSelectionRange(2, 2);
      area.dispatchEvent(new KeyboardEvent("keydown", { key: " ", code: "Space", ctrlKey: true, bubbles: true, cancelable: true }));
      const openedNow = !pop.hidden;
      await new Promise((resolve) => setTimeout(resolve, 300));
      return { openedNow, hiddenLater: pop.hidden };
    });
    assert.deepEqual(popupHiddenAfter, { openedNow: true, hiddenLater: false });
  } finally { await close(); }
});

test("closing a dialog does not pull focus back from a field the user already moved to", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await page.click("#rail-add");
    await page.waitForSelector("#server-dialog[open]");
    const active = await page.evaluate(async () => {
      document.querySelector("#server-dialog").close();
      document.querySelector("#home-address").focus(); // typed into before the close event is delivered
      await new Promise((resolve) => setTimeout(resolve, 100));
      return document.activeElement?.id;
    });
    assert.equal(active, "home-address");
  } finally { await close(); }
});

test("invalid fields are marked on their line from the validator's JSON pointer", async () => {
  const { page, close } = await open({ scheme: "dark", hash: "#seed" });
  try {
    await openEdit(page);
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    const text = ["{", '  "name": "Docs",', '  "url": "https://docs.example.com",', '  "shortcuts": [', '    { "key": "Ctrl+R", "action": "explode" }', "  ],", '  "display": { "sidebar": true }', "}"].join("\n");
    await page.fill("#manifest-edit-json", text);
    await page.waitForFunction(() => document.querySelectorAll(".me-mark").length >= 2);
    const marks = await page.evaluate(() => [...document.querySelectorAll("#manifest-dialog .me-mark")].map((mark) => [Number(mark.dataset.line), mark.title]));
    const byLine = new Map(marks);
    assert.match(byLine.get(4), /\/shortcuts\/0\/action/, "the action error is on its own line");
    assert.match(byLine.get(6), /\/display\/sidebar: not a manifest field/);
    await shot(page, "manifest-errors-dark-desktop");
    await page.fill("#manifest-edit-json", text.replace("explode", "reload").replace('"sidebar"', '"autoHideSidebar"'));
    await page.waitForFunction(() => document.querySelectorAll("#manifest-dialog .me-mark").length === 0);
  } finally { await close(); }
});

/* ---------- popovers: the app page stays visible while the menu is open ---------- */

/** Panel commands sent since `from`, in order, with their arguments. */
const panelCalls = (page, from = 0) => page.evaluate((start) => window.__callArgs.slice(start)
  .filter((call) => ["hide_active_panel", "show_active_panel", "inset_active_panel"].includes(call.command)), from);
const callCount = (page) => page.evaluate(() => window.__callArgs.length);
async function openApp(page) {
  await page.fill("#home-address", "https://docs.example.com");
  await page.keyboard.press("Enter");
  await page.waitForSelector("#stage[data-view=panel]");
  await page.waitForTimeout(200);
}

test("the menu shrinks the app page instead of hiding it, and closing restores it", async () => {
  const { page, close, problems } = await open({ hash: "#seed" });
  try {
    await openApp(page);
    const before = await callCount(page);
    await openMenu(page);
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "inset_active_panel"), before);
    const opened = await panelCalls(page, before);
    assert.deepEqual(opened.map((call) => call.command), ["inset_active_panel"], "opening the menu only insets the panel");
    const { left, right } = opened[0].args;
    const box = await page.locator("#menu").boundingBox();
    const area = await page.evaluate(() => document.querySelector(".main").getBoundingClientRect().right);
    assert.equal(left, 0);
    assert.ok(right >= Math.ceil(area - box.x), "the inset covers the whole menu");
    assert.ok(right <= area - box.x + 16, "the inset leaves the rest of the page visible");

    const mid = await callCount(page);
    await page.keyboard.press("Escape");
    await page.waitForSelector("#menu", { state: "hidden" });
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "inset_active_panel"), mid);
    const closed = await panelCalls(page, mid);
    assert.deepEqual(closed.map((call) => call.command), ["inset_active_panel"], "closing the menu does not hide or re-show the page");
    assert.deepEqual(closed[0].args, { left: 0, right: 0 }, "closing resets the inset");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("switching from the menu to the profile popover keeps the page shrunk without a flash", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openApp(page);
    await openMenu(page);
    await page.waitForTimeout(300);
    const before = await callCount(page);
    await page.click("#menu-profile-switch");
    await page.waitForSelector("#profile-pop:not([hidden])");
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "inset_active_panel"), before);
    await page.waitForTimeout(300);
    const calls = await panelCalls(page, before);
    assert.deepEqual(calls.map((call) => call.command), ["inset_active_panel"], "no reset between the two popovers");
    assert.ok(calls[0].args.right > 0, "room is left for the profile popover");
    await page.keyboard.press("Escape");
    await page.waitForFunction((start) => window.__callArgs.slice(start).filter((call) => call.command === "inset_active_panel").length >= 2, before);
    assert.deepEqual((await panelCalls(page, before)).at(-1).args, { left: 0, right: 0 });
  } finally { await close(); }
});

test("a window too narrow for the menu falls back to hiding the page", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openApp(page);
    await page.setViewportSize({ width: 420, height: 700 });
    await page.waitForTimeout(150);
    const before = await callCount(page);
    await openMenu(page);
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "hide_active_panel"), before);
    const opened = await panelCalls(page, before);
    assert.deepEqual(opened.map((call) => call.command), ["hide_active_panel"], "a narrow window hides the page, as before");
    const mid = await callCount(page);
    await page.keyboard.press("Escape");
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "show_active_panel"), mid);
    const closed = await panelCalls(page, mid);
    assert.deepEqual(closed.map((call) => call.command), ["show_active_panel"]);
  } finally { await close(); }
});

test("resizing with the menu open recomputes the inset, and widening restores the shrink", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openApp(page);
    const before = await callCount(page);
    await openMenu(page);
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "inset_active_panel"), before);
    await page.setViewportSize({ width: 420, height: 700 });
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "hide_active_panel"), before);
    await page.setViewportSize({ width: 1200, height: 800 });
    await page.waitForFunction((start) => window.__callArgs.slice(start).filter((call) => call.command === "show_active_panel").length >= 1, before);
    const order = (await panelCalls(page, before)).map((call) => call.command);
    assert.deepEqual(order, ["inset_active_panel", "hide_active_panel", "inset_active_panel", "show_active_panel"],
      "inset, then hide when narrow, then inset again and show when wide");
  } finally { await close(); }
});

test("a dialog opened from the menu still hides the page, and closing it shows it again", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openApp(page);
    await openMenu(page);
    await page.waitForTimeout(150);
    const before = await callCount(page);
    await page.click("#menu-about");
    await page.waitForSelector("dialog[open]");
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "hide_active_panel"), before);
    const mid = await callCount(page);
    await page.keyboard.press("Escape");
    await page.waitForFunction((start) => window.__callArgs.slice(start).some((call) => call.command === "show_active_panel"), mid);
    const after = (await panelCalls(page, before)).at(-1);
    assert.equal(after.command, "show_active_panel");
  } finally { await close(); }
});

/* ---------- menu: one Profile row, a tidy order, scrolls on small windows ---------- */

test("the menu has one Profile row with the current name, and the profile popover ends with Manage profiles", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openMenu(page);
    assert.equal(await page.locator("#menu-profiles").count(), 0, "the separate Profiles row is gone");
    const row = page.locator("#menu-profile-switch");
    assert.equal((await row.locator("#menu-profile-label").textContent()).trim(), "Profile");
    assert.ok((await row.locator("#menu-profile-name").textContent()).trim().length > 0, "the current profile name is shown on the right");
    assert.equal(await row.locator(".menu-chevron").count(), 1, "a chevron marks the submenu");
    assert.equal(await row.getAttribute("aria-haspopup"), "menu");
    await row.click();
    await page.waitForSelector("#profile-pop:not([hidden])");
    const last = await page.evaluate(() => [...document.querySelectorAll("#profile-pop > [role=menuitem]")].map((item) => item.id));
    assert.deepEqual(last, ["profile-new", "profile-manage"], "New profile, then Manage profiles last");
    await page.click("#profile-manage");
    await page.waitForSelector("#profile-dialog[open]");
    await page.keyboard.press("Escape");
    await page.waitForSelector("#profile-dialog", { state: "hidden" });
  } finally { await close(); }
});

test("the menu keeps Profile reachable by keyboard: Enter opens the popover, Escape returns to the menu button", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openMenu(page);
    await page.focus("#menu-profile-switch");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#profile-pop:not([hidden])");
    assert.ok(await page.evaluate(() => document.activeElement.closest("#profile-pop") !== null), "focus moves into the popover");
    await page.keyboard.press("Escape");
    await page.waitForSelector("#profile-pop", { state: "hidden" });
    assert.equal(await page.evaluate(() => document.activeElement.id), "menu-button");
  } finally { await close(); }
});

test("menu order: Home, Add server, Profile | app (address bar, its profiles, desktop shortcut, manifest) | Window with Fullscreen | Theme | Site permissions, Updates | Exit, About", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await page.focus(".card-open");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#stage[data-view=panel]");
    await page.waitForTimeout(200);
    await openMenu(page);
    const order = (await page.evaluate(() => [...document.querySelectorAll("#menu hr, #menu button.menu-item")]
      .filter((node) => node.offsetParent !== null)
      .map((node) => (node.matches("hr") ? "|" : node.id)))).join(" ");
    assert.equal(order, "menu-home menu-add-server menu-profile-switch | menu-address menu-app-profiles menu-desktop menu-clear-offline menu-manifest | setting-tray setting-minimized fullscreen | theme-reset | menu-update | menu-exit menu-about");
    assert.ok(!/^\||\|$|\|\s\|/.test(order), "separators never lead, trail or double up");
    const colors = await page.evaluate(() => ["#menu-exit", "#menu-about"].map((id) => getComputedStyle(document.querySelector(id)).color));
    assert.equal(colors[0], colors[1], "Exit is styled like any other row, not as an alarm");
  } finally { await close(); }
});

test("a short window keeps the whole menu reachable by scrolling it", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openApp(page);
    await page.setViewportSize({ width: 800, height: 360 });
    await openMenu(page);
    await page.waitForTimeout(300);
    const fit = await page.evaluate(() => {
      const menu = document.querySelector("#menu");
      const box = menu.getBoundingClientRect();
      return { bottom: box.bottom, height: innerHeight, scrolls: menu.scrollHeight > menu.clientHeight, overflowY: getComputedStyle(menu).overflowY, overflowX: menu.scrollWidth > menu.clientWidth };
    });
    assert.ok(fit.bottom <= fit.height, "the menu stays inside the window");
    assert.ok(fit.scrolls && fit.overflowY === "auto", "what does not fit scrolls inside the menu");
    assert.equal(fit.overflowX, false, "no sideways scrolling");
    await page.focus("#menu-about");
    assert.ok(await page.evaluate(() => { const item = document.querySelector("#menu-about").getBoundingClientRect(); return item.bottom <= innerHeight + 1; }), "keyboard focus scrolls the last row into view");
  } finally { await close(); }
});

/* ---------- custom title bar, window controls and panel icons ---------- */

const hiddenParts = async (page) => (await bodyClasses(page)).filter((name) => /hidden$|^autohide|^reveal/.test(name));
const frameCalls = (page, action) => page.evaluate((wanted) => window.__callArgs.filter((item) => item.command === "shell_window" && item.args?.action === wanted).length, action);

test("custom title bar: window controls, drag, double click and the system title bar switch", async () => {
  const { page, close, problems } = await open({ hash: "#frameless" });
  try {
    await addKiosk(page);
    await page.waitForFunction(() => document.body.classList.contains("custom-titlebar"));
    assert.equal(await page.locator("#window-controls").isHidden(), false, "the header carries the window controls");
    // The manifest default hides the controls and the panel icons until the header is revealed.
    await page.waitForFunction(() => ["#wc-close", "#menu-button"].every((id) => getComputedStyle(document.querySelector(id)).visibility === "hidden"));
    await page.mouse.move(150, 2);
    await page.waitForFunction(() => !document.body.classList.contains("window-controls-hidden") && !document.body.classList.contains("panel-icons-hidden"));
    for (const id of ["#wc-minimize", "#wc-maximize", "#wc-close", "#back", "#forward", "#reload", "#menu-button"]) assert.equal(await page.locator(id).isVisible(), true, `${id} is back with the header`);
    assert.equal(await toolbarHeight(page), 58, "the header has finished sliding in");
    const close_ = await page.locator("#wc-close").boundingBox();
    const bar = await page.locator("#toolbar").boundingBox();
    assert.ok(Math.abs(close_.x + close_.width - 1440) < 1.5, "the controls sit flush against the right edge");
    assert.ok(Math.abs(close_.height - bar.height) < 1.5, "and are as tall as the header");
    await shot(page, "titlebar-frameless-light");

    await page.click("#wc-maximize");
    await page.waitForFunction(() => document.querySelector("#wc-maximize").getAttribute("aria-label") === "Restore");
    assert.equal(await frameCalls(page, "toggleMaximize"), 1);
    await page.click("#wc-minimize");
    assert.equal(await frameCalls(page, "minimize"), 1);

    // An empty part of the header drags the window; a double click toggles maximize; a button never drags.
    const spacer = await page.locator("#toolbar-spacer").boundingBox();
    await page.mouse.move(spacer.x + spacer.width / 2, spacer.y + spacer.height / 2);
    await page.mouse.down(); await page.mouse.up();
    assert.equal(await frameCalls(page, "drag"), 1);
    await page.mouse.dblclick(spacer.x + spacer.width / 2, spacer.y + spacer.height / 2);
    await page.waitForFunction(() => document.querySelector("#wc-maximize").getAttribute("aria-label") === "Maximize");
    assert.equal(await frameCalls(page, "toggleMaximize"), 2);
    const drags = await frameCalls(page, "drag");
    await page.click("#reload");
    assert.equal(await frameCalls(page, "drag"), drags, "pressing a button does not move the window");

    // Use system title bar: stored now, applied by the host on the next start.
    await openMenu(page);
    assert.equal(await page.locator("#setting-titlebar").isVisible(), true);
    await page.click("#setting-titlebar");
    await page.waitForFunction(() => /Restart DockPanda/.test(document.querySelector("#toast").textContent));
    assert.equal(await page.getAttribute("#setting-titlebar", "aria-checked"), "true");
    await page.reload();
    await page.waitForFunction(() => window.__calls?.includes("shell_window"));
    await page.waitForTimeout(200);
    assert.equal(await page.locator("#window-controls").isHidden(), true, "with the system title bar the shell draws no controls");
    assert.equal(await page.evaluate(() => document.body.classList.contains("custom-titlebar")), false);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("custom title bar: no window controls without a frameless window", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    assert.equal(await page.locator("#window-controls").isHidden(), true);
    assert.equal(await page.locator("#setting-titlebar").isHidden(), true, "the option only exists where the host starts frameless");
    assert.equal(await frameCalls(page, "state") >= 1, true);
  } finally { await close(); }
});

for (const [viewport, scheme] of [["desktop", "light"], ["desktop", "dark"], ["mobile", "light"], ["mobile", "dark"]]) {
  test(`hidden panel icons and window controls come back with the header, F11 and Alt+F always work (${viewport}, ${scheme})`, async () => {
    const { page, close, problems } = await open({ viewport, scheme, hash: "#frameless" });
    try {
      await addKiosk(page);
      const expectHidden = ["autohide-header", "autohide-sidebar", "panel-icons-hidden", "window-controls-hidden"];
      assert.equal(await page.evaluate(() => document.body.classList.contains("custom-titlebar")), true);
      assert.deepEqual((await hiddenParts(page)).sort(), expectHidden.sort());
      // The first time anything is hidden the user is told how to get it back, once.
      assert.equal(await page.textContent("#toast"), "Press F11 to show the bars");
      assert.equal(await page.evaluate(() => localStorage.getItem("dockpanda.barsHintShown")), "1");
      await shot(page, `titlebar-hidden-${scheme}-${viewport}`);

      // The pointer on the header brings the controls (and the icons) back with it, and they go away together.
      await page.mouse.move(viewport === "mobile" ? 200 : 700, 2);
      await page.waitForFunction(() => document.body.classList.contains("reveal-header") && !document.body.classList.contains("window-controls-hidden"));
      assert.equal(await page.locator("#wc-close").isVisible(), true);
      assert.equal(await page.locator("#menu-button").isVisible(), true);
      await shot(page, `titlebar-revealed-${scheme}-${viewport}`);
      await page.mouse.move(viewport === "mobile" ? 200 : 700, 450);
      await page.waitForFunction(() => document.body.classList.contains("window-controls-hidden"));

      // Alt+F opens the menu although its button is hidden.
      await page.keyboard.press("Alt+F");
      await page.waitForSelector("#menu:not([hidden])");
      assert.equal(await page.locator("#menu-button").isVisible(), true, "the header reveal brought the button back");
      await page.keyboard.press("Escape");
      await page.waitForSelector("#menu", { state: "hidden" });
      // Focus is back on the menu button, which keeps the header open for the keyboard; let go of it.
      await page.evaluate(() => document.activeElement.blur());
      await page.mouse.move(viewport === "mobile" ? 200 : 700, 450);
      await page.waitForFunction(() => document.body.classList.contains("autohide-header") && !document.body.classList.contains("reveal-header"));

      // F11 restores every hidden part, for good; the next press hides them again.
      await page.keyboard.press("F11");
      await page.waitForFunction(() => !document.body.classList.contains("autohide-header"));
      assert.deepEqual(await hiddenParts(page), [], "nothing is hidden after F11");
      assert.equal(await toolbarHeight(page), 58);
      if (viewport !== "mobile") assert.equal(await railWidth(page), 64);
      assert.equal(await page.locator("#wc-close").isVisible(), true);
      assert.equal(await page.locator("#menu-button").isVisible(), true);
      await page.keyboard.press("F11");
      await page.waitForFunction(() => document.body.classList.contains("autohide-header"));
      assert.deepEqual((await hiddenParts(page)).sort(), expectHidden.sort());
      assert.deepEqual(problems, []);
    } finally { await close(); }
  });
}

test("with Reveal on edge off only the keyboard brings the title bar parts back, and the notice is shown once", async () => {
  const { page, close, problems } = await open({ scheme: "dark", hash: "#frameless" });
  try {
    await page.click("#rail-add");
    await typeAddress(page, "https://wall.example.com");
    await page.click("#manifest-advanced > summary");
    await page.selectOption("#manifest-template", "kiosk");
    await page.click('#manifest-advanced .me-tab[data-tab="json"]');
    const draft = JSON.parse(await page.inputValue("#manifest-json"));
    draft.display = { ...draft.display, revealOnEdge: false };
    await page.fill("#manifest-json", JSON.stringify(draft));
    await page.click("#server-save-open");
    await page.waitForFunction(() => document.body.dataset.mode === "app");
    await page.waitForFunction(() => document.body.classList.contains("window-controls-hidden"));
    await page.mouse.move(700, 2);
    await page.waitForTimeout(600);
    assert.deepEqual((await hiddenParts(page)).filter((name) => /reveal|-hidden/.test(name)).sort(), ["panel-icons-hidden", "window-controls-hidden"], "the pointer reveals nothing");
    await page.keyboard.press("F11");
    await page.waitForFunction(() => !document.body.classList.contains("window-controls-hidden"));
    assert.deepEqual(await hiddenParts(page), []);
    await page.keyboard.press("F11");
    await page.waitForFunction(() => document.body.classList.contains("window-controls-hidden"));
    await page.keyboard.press("Alt+F");
    await page.waitForSelector("#menu:not([hidden])");
    await page.keyboard.press("Escape");

    // Remembered: a new session does not repeat the notice.
    await page.reload();
    await page.waitForSelector("#rail-apps button");
    await page.click("#rail-apps button");
    await page.waitForFunction(() => document.body.dataset.mode === "app" && document.body.classList.contains("window-controls-hidden"));
    await page.waitForTimeout(300);
    assert.equal(await page.locator("#toast").isHidden(), true, "the one-time notice is not shown again");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("F11 is plain fullscreen when nothing can be hidden", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    assert.equal(await calls(page, "shell_fullscreen"), 0);
    await page.keyboard.press("F11");
    await page.waitForFunction(() => document.querySelector("#fullscreen").getAttribute("aria-checked") === "true");
  } finally { await close(); }
});

/* ---------- autosave and the JSON editor's editing helpers ---------- */

const setCalls = (page) => page.evaluate(() => window.__calls.filter((call) => call === "set_manifest").length);
const editStatus = (page) => page.textContent("#manifest-edit-status");
/** Waits until `count` saves reached the host and the status line says Saved. */
const savedTimes = (page, count) => page.waitForFunction((n) => window.__calls.filter((call) => call === "set_manifest").length >= n && /^Saved/.test(document.querySelector("#manifest-edit-status").textContent), count);
const storedManifest = (page, name) => page.evaluate((who) => JSON.parse(localStorage.getItem("dockpanda-preview")).shortcuts.find((item) => item.name === who)?.manifest ?? null, name);

test("Edit manifest saves by itself: toggles at once, text after a pause, and the dialog never closes on save", async () => {
  for (const scheme of SCHEMES) {
    const { page, close, problems } = await open({ scheme, hash: "#seed" });
    try {
      await openEdit(page);
      assert.equal(await page.locator("#manifest-save, #manifest-edit-cancel").count(), 0, "no Save or Cancel");
      assert.deepEqual(await page.locator("#manifest-dialog .dlg-actions button").allTextContents(), ["Close"], "a single Close");
      assert.match(await page.textContent("#manifest-edit-note"), /Changes apply as you edit/);
      assert.equal(await setCalls(page), 0, "opening the dialog saves nothing");

      await page.setChecked("#sf-edit-display-autoHideSidebar", true);
      await savedTimes(page, 1);
      assert.equal((await storedManifest(page, "Docs")).display.autoHideSidebar, true, "a toggle is stored at once");
      assert.equal(await page.evaluate(() => document.querySelector("#manifest-dialog").open), true);

      await page.fill("#sf-edit-name", "Docs two");
      assert.equal(await editStatus(page), "Typing…");
      assert.equal(await setCalls(page), 1, "text waits for a pause after the last keystroke");
      await savedTimes(page, 2);
      assert.equal((await storedManifest(page, "Docs two")).name, "Docs two");
      await shot(page, `manifest-autosave-${scheme}-desktop`);

      // Closing flushes a change that is still waiting.
      await page.fill("#sf-edit-name", "Docs three");
      await page.click("#manifest-close");
      await page.waitForFunction(() => !document.querySelector("#manifest-dialog").open);
      await page.waitForFunction(() => JSON.parse(localStorage.getItem("dockpanda-preview")).shortcuts.some((item) => item.name === "Docs three"));
      assert.deepEqual(problems, []);
    } finally { await close(); }
  }
});

test("the JSON view never saves half-typed text, shows Typing… then Invalid, and saves once it is valid", async () => {
  const { page, close, problems } = await open({ scheme: "light", hash: "#seed" });
  try {
    await openEdit(page);
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    const manifest = JSON.parse(await page.inputValue("#manifest-edit-json"));
    await page.fill("#manifest-edit-json", '{"name": "Docs", ');
    assert.equal(await editStatus(page), "Typing…");
    assert.equal(await page.evaluate(() => document.querySelector("#manifest-edit-status").classList.contains("is-error")), false, "no red flash while typing");
    await page.waitForFunction(() => /^Invalid: /.test(document.querySelector("#manifest-edit-status").textContent));
    assert.equal(await page.evaluate(() => document.querySelector("#manifest-edit-status").classList.contains("is-error")), true);
    await shot(page, "manifest-invalid-light-desktop");

    manifest.name = "Docs json";
    await page.fill("#manifest-edit-json", JSON.stringify(manifest));
    assert.equal(await editStatus(page), "Typing…");
    await savedTimes(page, 1);
    assert.equal(await setCalls(page), 1, "only the valid text was saved");
    assert.equal((await storedManifest(page, "Docs json")).name, "Docs json");

    // A pending valid change is flushed when the view changes, before the 800 ms pause is over.
    manifest.name = "Docs json two";
    await page.fill("#manifest-edit-json", JSON.stringify(manifest));
    await page.click('#manifest-dialog .me-tab[data-tab="form"]');
    await page.waitForFunction(() => window.__calls.filter((call) => call === "set_manifest").length >= 2, null, { timeout: 600 });
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("the JSON editor keeps indentation, indents with Tab, closes brackets and quotes and removes pairs", async () => {
  const { page, close, problems } = await open({ scheme: "dark", hash: "#seed" });
  try {
    await openEdit(page);
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    const area = "#manifest-edit-json";
    const caret = () => page.evaluate((id) => document.querySelector(id).selectionStart, area);
    await page.click(area);
    await page.keyboard.press("Control+A");
    await page.keyboard.press("Delete");

    await page.keyboard.type("{");
    assert.equal(await page.inputValue(area), "{}", "a brace closes itself");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue(area), "{\n  \n}", "{|} splits onto three lines with one extra level");
    assert.equal(await caret(), 4);
    await page.keyboard.type('"name": "Docs",');
    assert.equal(await page.inputValue(area), '{\n  "name": "Docs",\n}', "quotes close and are typed over");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue(area), '{\n  "name": "Docs",\n  \n}', "Enter keeps the indentation");
    await page.keyboard.press("Tab");
    assert.equal(await page.inputValue(area), '{\n  "name": "Docs",\n    \n}');
    await page.keyboard.press("Shift+Tab");
    assert.equal(await page.inputValue(area), '{\n  "name": "Docs",\n  \n}');

    await page.keyboard.type('"shortcuts": [');
    assert.equal(await page.inputValue(area), '{\n  "name": "Docs",\n  "shortcuts": []\n}');
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue(area), '{\n  "name": "Docs",\n  "shortcuts": [\n    \n  ]\n}', "[|] splits too");

    // Backspace between an empty pair removes both.
    await page.keyboard.press("Control+A");
    await page.keyboard.press("Delete");
    await page.keyboard.type('{"');
    assert.equal(await page.inputValue(area), '{""}');
    await page.keyboard.press("Backspace");
    assert.equal(await page.inputValue(area), "{}");
    await page.keyboard.press("Backspace");
    assert.equal(await page.inputValue(area), "");

    // Tab and Shift+Tab work on a whole selection.
    await page.fill(area, '{\n"a": 1,\n"b": 2\n}');
    await page.keyboard.press("Control+A");
    await page.keyboard.press("Tab");
    assert.equal(await page.inputValue(area), '  {\n  "a": 1,\n  "b": 2\n  }');
    await page.keyboard.press("Shift+Tab");
    assert.equal(await page.inputValue(area), '{\n"a": 1,\n"b": 2\n}');
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("Format and Ctrl+Shift+F reformat the JSON with two spaces, and say why when they cannot", async () => {
  const { page, close } = await open({ scheme: "light", hash: "#seed" });
  try {
    await openEdit(page);
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    const area = "#manifest-edit-json";
    const pretty = '{\n  "name": "Docs",\n  "display": {\n    "addressBar": true\n  }\n}';
    await page.fill(area, '{"name":"Docs","display":{"addressBar":true}}');
    await page.click("#manifest-edit-json-format");
    assert.equal(await page.inputValue(area), pretty);
    await page.fill(area, '{"name":"Docs","display":{"addressBar":true}}');
    await page.focus(area);
    await page.keyboard.press("Control+Shift+F");
    assert.equal(await page.inputValue(area), pretty, "the shortcut does the same");
    await page.fill(area, '{ "name": ');
    await page.click("#manifest-edit-json-format");
    assert.match(await editStatus(page), /^Invalid: Cannot format/);
    assert.equal(await page.inputValue(area), '{ "name": ', "a text that does not parse is left alone");
  } finally { await close(); }
});

test("the completion list opens by itself in key position and after a colon, and an unknown key reads 'not a manifest field'", async () => {
  const { page, close, problems } = await open({ scheme: "light", hash: "#seed" });
  try {
    await openEdit(page);
    await page.click('#manifest-dialog .me-tab[data-tab="json"]');
    const area = "#manifest-edit-json";
    await page.click(area);
    await page.keyboard.press("Control+A");
    await page.keyboard.press("Delete");
    await page.keyboard.type('{"theme": {"');
    await page.waitForSelector("#manifest-edit-json-pop:not([hidden])");
    assert.ok((await options(page)).includes("mode"), "a quote in key position opens the keys by itself");
    await page.keyboard.type('mode"');
    await page.keyboard.type(":");
    await page.waitForSelector("#manifest-edit-json-pop:not([hidden])");
    assert.deepEqual(await options(page), ["light", "dark", "system"], "a colon opens the enum values by itself");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue(area), '{"theme": {"mode":"light"}}');

    // A setting that lives in the engine, typed as if it were a manifest field.
    const manifest = JSON.parse('{"name":"Docs","url":"https://docs.example.com","display":{"sidebar":true}}');
    await page.fill(area, JSON.stringify(manifest));
    await page.waitForFunction(() => /^Invalid: /.test(document.querySelector("#manifest-edit-status").textContent));
    assert.equal(await editStatus(page), "Invalid: /display/sidebar: not a manifest field");
    assert.equal(await setCalls(page), 0);
    await page.waitForFunction(() => /not a manifest field/.test(document.querySelector("#manifest-dialog .me-mark")?.title ?? ""));
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("the autosaving dialog fits a narrow window in both themes without horizontal scrolling", async () => {
  for (const scheme of SCHEMES) {
    const { page, close } = await open({ viewport: "mobile", scheme, hash: "#seed" });
    try {
      await openEdit(page);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
      await page.locator("#manifest-edit-editor .sf-toggles").first().scrollIntoViewIfNeeded();
      await shot(page, `manifest-form-${scheme}-mobile`);
      await page.click('#manifest-dialog .me-tab[data-tab="json"]');
      const box = await page.locator("#manifest-close").boundingBox();
      assert.ok(box.x >= 0 && box.x + box.width <= 390, "Close stays inside the window");
      assert.equal(await page.evaluate(() => { const dialog = document.querySelector("#manifest-dialog"); return dialog.scrollWidth <= dialog.clientWidth; }), true);
      await shot(page, `manifest-json-${scheme}-mobile`);
    } finally { await close(); }
  }
});

/* ---------- per-app profiles ---------- */

const sentCommands = (page, name) => page.evaluate((command) => window.__callArgs.filter((call) => call.command === command).map((call) => call.args), name);

test("an app opens with a profile picked on its card, without editing the app", async () => {
  const { page, close, problems } = await open({ hash: "#seed" });
  try {
    const card = page.locator("#shortcuts li.card").first();
    await card.hover();
    await card.locator(".card-profiles").click();
    await page.waitForSelector("#app-profile-pop:not([hidden])");
    assert.equal((await page.locator("#app-profile-pop-label").textContent()).trim(), "Open Wick with");
    const names = await page.locator("#app-profile-list .menu-item span:nth-child(2)").allTextContents();
    assert.deepEqual(names, ["work"], "an app from before per-app profiles holds just its default");
    assert.equal((await page.locator("#app-profile-list .menu-meta").textContent()).trim(), "default");
    await page.locator("#app-profile-list .menu-item").first().click();
    await page.waitForFunction(() => window.__callArgs.some((call) => call.command === "open_shortcut"));
    assert.deepEqual(await sentCommands(page, "open_shortcut"), [{ id: "s0", profile: "work" }]);
    assert.deepEqual(await sentCommands(page, "update_shortcut"), [], "opening never edits the app");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("an app can hold several profiles: add one, open with it, make it the default, remove one", async () => {
  const { page, close, problems } = await open({ hash: "#seed" });
  try {
    await page.locator("#shortcuts li.card").first().locator(".card-open").click();
    await page.waitForSelector("#stage[data-view=panel]");
    await openMenu(page);
    await page.click("#menu-app-profiles");
    await page.waitForSelector("#app-profile-dialog[open]");
    assert.equal((await page.locator("#app-profile-title").textContent()).trim(), "Profiles of Wick");
    assert.equal(await page.locator("#app-profile-rows li").count(), 1);
    assert.equal(await page.locator("#app-profile-rows .btn-quiet-danger").isDisabled(), true, "the last profile cannot be removed");
    await page.fill("#app-profile-name", "support");
    await page.click("#app-profile-form button[type=submit]");
    await page.waitForFunction(() => document.querySelectorAll("#app-profile-rows li").length === 2);
    assert.deepEqual(await sentCommands(page, "add_app_profile"), [{ id: "s0", name: "support" }]);
    const rows = await page.locator("#app-profile-rows strong").allTextContents();
    assert.deepEqual(rows, ["work", "support"]);
    await page.getByRole("button", { name: "Make support the default of Wick" }).click();
    await page.waitForFunction(() => document.querySelector("#app-profile-rows strong")?.textContent === "support");
    await page.getByRole("button", { name: "Remove work from Wick" }).click();
    await page.waitForFunction(() => document.querySelectorAll("#app-profile-rows li").length === 1);
    assert.equal(await page.locator("#app-profile-rows .btn-quiet-danger").isDisabled(), true);
    await page.keyboard.press("Escape");
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("the header profile is the main window's: a focused app is not switched and the label says websites", async () => {
  const { page, close, problems } = await open({ hash: "#seed" });
  try {
    await page.locator("#shortcuts li.card").first().locator(".card-open").click();
    await page.waitForSelector("#stage[data-view=panel]");
    const before = await callCount(page);
    await openMenu(page);
    assert.equal((await page.locator("#menu-profile-name").textContent()).trim(), "default", "the app's own profile (work) is not shown here");
    await page.click("#menu-profile-switch");
    await page.waitForSelector("#profile-pop:not([hidden])");
    assert.equal((await page.locator("#profile-pop-label").textContent()).trim(), "Profile for websites");
    await page.locator("#profile-list .menu-item", { hasText: "work" }).click();
    await page.waitForTimeout(200);
    const after = await page.evaluate((start) => window.__callArgs.slice(start).map((call) => call.command), before);
    assert.ok(!after.includes("update_shortcut") && !after.includes("open_shortcut"), `no app change or reopen: ${after}`);
    assert.deepEqual(problems, []);
  } finally { await close(); }
});

test("the app profile picker and dialog fit every viewport in both themes", async () => {
  for (const viewport of ["desktop", "mobile"]) {
    for (const scheme of SCHEMES) {
      const { page, close } = await open({ viewport, scheme, hash: "#seed" });
      try {
        const card = page.locator("#shortcuts li.card").first();
        await card.hover();
        await card.locator(".card-profiles").click();
        await page.waitForSelector("#app-profile-pop:not([hidden])");
        const box = await page.locator("#app-profile-pop").boundingBox();
        assert.ok(box.x >= 0 && box.x + box.width <= VIEWPORTS[viewport].width, "the picker stays inside the window");
        await shot(page, `app-profile-pop-${scheme}-${viewport}`);
        await page.keyboard.press("Escape");
        await page.locator("#shortcuts li.card").first().locator(".card-open").click();
        await page.waitForSelector("#stage[data-view=panel]");
        await openMenu(page);
        await page.click("#menu-app-profiles");
        await page.waitForSelector("#app-profile-dialog[open]");
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
        await shot(page, `app-profile-dialog-${scheme}-${viewport}`);
      } finally { await close(); }
    }
  }
});

test("the menu has one This site toggle for the open page and no token, endpoint or Connected apps screen", async () => {
  const { page, close } = await open({ hash: "#seed" });
  try {
    await openApp(page);
    await page.evaluate(() => { document.querySelector("#address").value = "https://wick.example.com/chat"; });
    await openMenu(page);
    await page.waitForSelector("#menu-site:not([hidden])");
    assert.match(await page.innerText("#menu-site"), /wick\.example\.com/);
    assert.match(await page.innerText("#menu-site"), /Allowed/);
    const text = await page.evaluate(() => document.body.innerText + document.documentElement.innerHTML);
    assert.ok(!/loopback|master token|Connected apps|Paired websites|Local API/i.test(text), "no leftover API screens");
    await page.click("#menu-site");
    await openMenu(page);
    await page.waitForFunction(() => document.querySelector("#menu-site-state").textContent === "Blocked");
    await page.click("#menu-site");
    await openMenu(page);
    await page.waitForFunction(() => document.querySelector("#menu-site-state").textContent === "Allowed");
  } finally { await close(); }
});

test("one permission card per origin: Don't allow is remembered and shown by the toggle", async () => {
  const { page, close } = await open({ hash: "#seed-ask" });
  try {
    await page.waitForSelector("#ask-dialog[open]");
    assert.match(await page.innerText("#ask-dialog"), /wick\.example\.com/);
    assert.ok(!/scope|token/i.test(await page.innerText("#ask-dialog")));
    await page.keyboard.press("Escape");
    assert.ok(await page.locator("#ask-dialog[open]").count(), "Escape does not dismiss the card");
    await page.click("#ask-deny");
    await page.waitForFunction(() => !document.querySelector("#ask-dialog").open);
    const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("dockpanda-preview")).origins);
    assert.deepEqual(stored.find((o) => o.origin === "https://wick.example.com")?.policy, "block");
  } finally { await close(); }
});

test("an unreachable server shows Connecting with a plain hint, retries by itself and opens when it answers", async () => {
  const { page, close } = await open();
  try {
    await page.fill("#home-address", "https://wiki-down.example.com");
    await page.press("#home-address", "Enter");
    await page.waitForSelector("#error-state:not([hidden])");
    assert.equal(await page.innerText("#error-title"), "Connecting…");
    assert.match(await page.innerText("#error-message"), /Check your VPN connection or the server/);
    assert.equal(await page.getAttribute("#error-state", "data-kind"), "connecting");
    assert.ok(await page.isVisible("#error-retry"), "Retry now stays available");
    // The mock answers on the third probe; the shell retries by itself (2 s, then 4 s) and recovers.
    await page.waitForSelector("#stage[data-view=panel]", { timeout: 15000 });
  } finally { await close(); }
});

test("an app with an offline copy opens it while its server is down, shows the badge and hides it once the host is live again", async () => {
  const { page, close } = await open();
  try {
    await page.evaluate(() => localStorage.setItem("dockpanda-preview", JSON.stringify({
      profiles: [{ id: "p1", name: "default" }],
      shortcuts: [{ id: "s1", name: "Docs", url: "https://docs-cached-down.example.com", profileId: "p1", iconId: null, savedChrome: true, standalone: true }],
      origins: [],
    })));
    await page.reload();
    await page.waitForSelector('.rail-btn[data-label="Docs"]');
    await page.click('.rail-btn[data-label="Docs"]');
    await page.waitForSelector("#stage[data-view=panel]");
    assert.equal(await page.isVisible("#error-state"), false, "no Connecting screen: the copy opened");
    assert.ok(await page.evaluate(() => window.__calls.includes("offline_ready")));
    // The host announces the copy; the badge sits in the header.
    await page.evaluate(() => window.__previewEmit("panel-snapshot", { windowId: "panel-preview", state: "connecting", hint: "Check your VPN connection or the server." }));
    await page.waitForSelector("#offline-badge:not([hidden])");
    assert.equal(await page.innerText("#offline-badge-text"), "Offline copy · Connecting…");
    await page.evaluate(() => window.__previewEmit("panel-snapshot", { windowId: "panel-preview", state: "offline", hint: "" }));
    assert.equal(await page.innerText("#offline-badge-text"), "Offline copy · You are offline");
    await shot(page, "offline-copy-badge");
    await page.click("#offline-badge");
    await page.waitForSelector("#offline-badge", { state: "hidden" });
    assert.ok(await page.evaluate(() => window.__calls.includes("reconnect_snapshot")), "the badge asks the host to try now");
    // The menu clears the cache of the app's profile.
    await openMenu(page);
    await page.click("#menu-clear-offline");
    await page.waitForFunction(() => /Offline cache cleared \(2\.0 KB\)/.test(document.querySelector("#toast").textContent));
    assert.ok(await page.evaluate(() => window.__calls.includes("clear_offline_cache")));
  } finally { await close(); }
});

test("an app without a cached copy still shows Connecting", async () => {
  const { page, close } = await open();
  try {
    await page.evaluate(() => localStorage.setItem("dockpanda-preview", JSON.stringify({
      profiles: [{ id: "p1", name: "default" }],
      shortcuts: [{ id: "s1", name: "Docs", url: "https://docs-down.example.com", profileId: "p1", iconId: null, savedChrome: true, standalone: true }],
      origins: [],
    })));
    await page.reload();
    await page.waitForSelector('.rail-btn[data-label="Docs"]');
    await page.click('.rail-btn[data-label="Docs"]');
    await page.waitForSelector("#error-state:not([hidden])");
    assert.equal(await page.innerText("#error-title"), "Connecting…");
    assert.equal(await page.isVisible("#offline-badge"), false);
  } finally { await close(); }
});

test("no network says plainly that the app is offline and Retry probes again", async () => {
  const { page, close } = await open();
  try {
    await page.fill("#home-address", "https://nonet.example.com");
    await page.press("#home-address", "Enter");
    await page.waitForSelector("#error-state:not([hidden])");
    assert.equal(await page.innerText("#error-title"), "You are offline");
    assert.match(await page.innerText("#error-message"), /reconnects when the network is back/);
    const before = await page.evaluate(() => window.__calls.filter((c) => c === "probe_server").length);
    await page.click("#error-retry");
    await page.waitForFunction((n) => window.__calls.filter((c) => c === "probe_server").length > n, before);
  } finally { await close(); }
});
