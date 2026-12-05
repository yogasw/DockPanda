// Applies the stored shell theme before the first paint. A classic script in <head>, so it
// runs before the page renders; main.js then asks the host for the authoritative theme and
// calls the same apply() again on every theme-changed event.
//
// A theme is data: a mode attribute on <html>, inline custom properties, and one
// <style id="custom-theme"> element filled through textContent. The host validates every
// theme before storing it; the checks here are a second line of defense.
(() => {
  const KEY = "dockpanda.theme";
  const root = document.documentElement;
  let applied = [];

  function normalize(value) {
    const input = value && typeof value === "object" ? value : {};
    return {
      mode: input.mode === "light" || input.mode === "dark" ? input.mode : "system",
      tokens: input.tokens && typeof input.tokens === "object" ? input.tokens : {},
      css: typeof input.css === "string" ? input.css : "",
    };
  }
  const isCustom = (theme) => theme.mode !== "system" || Object.keys(theme.tokens).length > 0 || Boolean(theme.css);

  function apply(value, remember = true) {
    const theme = normalize(value);
    if (theme.mode === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", theme.mode);
    for (const name of applied) root.style.removeProperty(name);
    applied = [];
    for (const [name, token] of Object.entries(theme.tokens)) {
      if (!/^--[a-z0-9-]{1,48}$/.test(name) || typeof token !== "string") continue;
      root.style.setProperty(name, token);
      applied.push(name);
    }
    let style = document.getElementById("custom-theme");
    if (theme.css) {
      if (!style) { style = document.createElement("style"); style.id = "custom-theme"; document.head.append(style); }
      style.textContent = theme.css;
    } else if (style) style.remove();
    if (remember) {
      try {
        if (isCustom(theme)) localStorage.setItem(KEY, JSON.stringify(theme));
        else localStorage.removeItem(KEY);
      } catch { /* storage may be blocked */ }
    }
    return theme;
  }

  try { const cached = JSON.parse(localStorage.getItem(KEY) || "null"); if (cached) apply(cached, false); } catch { /* start with the built-in look */ }
  window.dockpandaTheme = { apply, isCustom };
})();
