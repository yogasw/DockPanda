// What the shell chrome looks like, as a pure function of its inputs: no DOM, no clock. main.js feeds it the
// manifest flags, the edge-reveal state and the window state, and draws the result; the state matrix is
// tested in tests/chrome-state.test.mjs.
//
// Four parts can be hidden:
//   header          the toolbar        manifest display.autoHideHeader (or the Hide header shortcut)
//   sidebar         the app rail       manifest display.autoHideSidebar (or the Hide sidebar shortcut)
//   windowControls  minimize, maximize and close of the custom title bar (display.hideWindowControls)
//   panelIcons      back, forward, reload and the menu button (display.hidePanelIcons)
//
// The window controls and the panel icons live in the header. While hidden they come back together with the
// header's reveal (the pointer on the header or its edge, only with revealOnEdge on, or a keyboard action) and
// go away with it. Fullscreen counts as "hide the window controls": the window has no frame to control.
//
// Escape hatch: `restored` shows every part for good, whatever the manifest says (F11). Nothing can be hidden
// while it is on, so a user can never lock themselves out of the menu.

export const HINT_TEXT = "Press F11 to show the bars";

/**
 * @param {object} input
 * @param {{ autoHideHeader?: boolean, autoHideSidebar?: boolean, hideWindowControls?: boolean, hidePanelIcons?: boolean }} input.declared manifest flags
 * @param {{ header?: boolean | null, sidebar?: boolean | null }} [input.override] explicit toggles (true: hide, false: show), null: follow the manifest
 * @param {{ header?: boolean, sidebar?: boolean }} [input.reveal] parts the edge reveal currently shows
 * @param {boolean} [input.restored] the escape hatch is on
 * @param {boolean} [input.fullscreen] the window is fullscreen
 * @param {boolean} [input.frameless] the shell draws the window controls (a custom title bar)
 * @param {boolean} [input.mobile] no keyboard to bring panel icons back: they stay
 */
export function chromeState({ declared = {}, override = {}, reveal = {}, restored = false, fullscreen = false, frameless = false, mobile = false } = {}) {
  const want = (key, flag) => !restored && Boolean(override[key] ?? declared[flag]);
  const wantHeader = want("header", "autoHideHeader");
  const wantSidebar = want("sidebar", "autoHideSidebar");
  const header = { wanted: wantHeader, hidden: wantHeader && !reveal.header };
  const sidebar = { wanted: wantSidebar, hidden: wantSidebar && !reveal.sidebar };
  // The header's reveal (or the escape hatch) brings the parts that live in it back.
  const engaged = restored || Boolean(reveal.header);
  const windowControls = { present: frameless, hidden: frameless && !restored && (Boolean(declared.hideWindowControls) || fullscreen) && !engaged };
  const panelIcons = { hidden: !restored && !mobile && Boolean(declared.hidePanelIcons) && !engaged };
  return { header, sidebar, windowControls, panelIcons, anyHidden: header.hidden || sidebar.hidden || windowControls.hidden || panelIcons.hidden };
}

/**
 * What F11 does. When the manifest or the window can hide something, it toggles the escape hatch (it brings
 * every part back, and hides them again on the next press); when nothing can be hidden it is plain fullscreen.
 * @returns {"restore" | "rehide" | "fullscreen"}
 */
export function f11Action(input) {
  if (input.restored) return "rehide";
  return chromeState({ ...input, reveal: {}, restored: false }).anyHidden ? "restore" : "fullscreen";
}
