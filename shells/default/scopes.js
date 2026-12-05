// What the shell tells the user about the extra permissions (scopes) an app asks for or holds. Pure, so the
// wording is tested in tests/scopes.test.mjs. An unknown scope is shown as its raw name rather than hidden.
const WORDS = {
  "apps.launch": { ask: "Start the apps installed on this computer", held: "Can start installed apps" },
};

/** One line per scope for the Allow card. */
export function scopeAsks(scopes) {
  return (scopes ?? []).map((scope) => WORDS[scope]?.ask ?? `Use the ${scope} permission`);
}

/** A short summary for the Connected apps list, empty when the app holds no extra permission. */
export function scopeSummary(scopes) {
  return (scopes ?? []).map((scope) => WORDS[scope]?.held ?? scope).join(", ");
}
