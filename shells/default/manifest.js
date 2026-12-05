// Pure helpers for the app manifest (dockpanda.manifest/v1): key chords and a
// readable summary of validation problems. The host validates every manifest;
// nothing here is a security check.

const NAMED = { arrowleft: "Left", arrowright: "Right", arrowup: "Up", arrowdown: "Down", " ": "Space", esc: "Escape" };

/** Splits a canonical chord such as "Ctrl+Shift+R" into modifiers and a key. */
export function parseChord(text) {
  const parts = String(text).split("+");
  const key = parts.pop();
  const mods = new Set(parts.map((part) => part.toLowerCase()));
  return { ctrl: mods.has("ctrl"), alt: mods.has("alt"), shift: mods.has("shift"), meta: mods.has("meta"), mod: mods.has("mod"), key };
}

/** The key of a keyboard event in the manifest's spelling (letters upper-case, Left/Right/Space, F1...). */
export function eventKey(event) {
  const raw = event.key;
  if (raw.length === 1 && raw !== " ") return raw.toUpperCase();
  return NAMED[raw.toLowerCase()] ?? raw;
}

/** True when the keyboard event is exactly the chord. `Mod` is Cmd on macOS and Ctrl elsewhere. */
export function matchesChord(event, chord, mac = false) {
  if (eventKey(event) !== chord.key) return false;
  const wantCtrl = chord.ctrl || (chord.mod && !mac);
  const wantMeta = chord.meta || (chord.mod && mac);
  return event.ctrlKey === wantCtrl && event.metaKey === wantMeta && event.altKey === chord.alt && event.shiftKey === chord.shift;
}

/** Finds the action bound to a keyboard event, or null. */
export function actionFor(event, bindings, mac = false) {
  for (const binding of bindings ?? []) if (matchesChord(event, parseChord(binding.key), mac)) return binding.action;
  return null;
}

/** One line per problem, at most `limit` of them, for a status area. */
export function describeProblems(errors, limit = 3) {
  const lines = errors.slice(0, limit).map((problem) => (problem.pointer ? `${problem.pointer}: ${problem.message}` : problem.message));
  if (errors.length > limit) lines.push(`and ${errors.length - limit} more`);
  return lines.join("\n");
}

/** Where an auto-hidden part of the chrome stands: collapsed unless the pointer or focus revealed it. */
export function chromeSizes(display, override, reveal) {
  const wantSidebar = override.sidebar ?? Boolean(display && display.autoHideSidebar);
  const wantHeader = override.header ?? Boolean(display && display.autoHideHeader);
  return { wantSidebar, wantHeader, sidebar: wantSidebar && !reveal.sidebar, header: wantHeader && !reveal.header };
}
