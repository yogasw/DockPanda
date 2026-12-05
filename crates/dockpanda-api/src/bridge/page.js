(function () {
  if (window.top !== window) return;
  if (Object.prototype.hasOwnProperty.call(window, "dockpanda")) return;
  var nonce = "__NONCE__";
  var version = "__VERSION__";
  var open = window.open;
  var pending = {};
  var next = 1;
  // Longer than the user's time to answer an Allow / Deny card.
  var LIMIT_MS = 240000;
  function fail(code, message) {
    var error = new Error(message);
    error.code = code;
    return error;
  }
  function settle(id) {
    var entry = pending[id];
    if (entry) {
      delete pending[id];
      clearTimeout(entry.timer);
    }
    return entry;
  }
  function call(op, args) {
    return new Promise(function (resolve, reject) {
      var json;
      try {
        json = JSON.stringify(args === undefined ? {} : args);
      } catch (error) {
        reject(fail("invalid_arguments", "Arguments must be JSON"));
        return;
      }
      var id = next++;
      var timer = setTimeout(function () {
        if (settle(id)) reject(fail("timeout", "DockPanda did not answer in time"));
      }, LIMIT_MS);
      pending[id] = { resolve: resolve, reject: reject, timer: timer };
      var url = "dockpanda-bridge:?n=" + nonce + "&i=" + id + "&op=" + encodeURIComponent(String(op)) + "&a=" + encodeURIComponent(json);
      try {
        open.call(window, url, "_blank", "noopener");
      } catch (error) {
        settle(id);
        reject(fail("unavailable", "DockPanda could not be reached"));
      }
    });
  }
  // DockPanda answers by evaluating a call to this function in the page.
  function reply(id, ok, payload) {
    var entry = settle(id);
    if (!entry) return;
    if (ok) {
      entry.resolve(payload);
      return;
    }
    var error = new Error(payload && payload.message ? payload.message : "The DockPanda call failed");
    error.code = payload && payload.code ? payload.code : "request_failed";
    if (payload && payload.status) error.status = payload.status;
    if (payload && payload.details) error.details = payload.details;
    entry.reject(error);
  }
  var hidden = { enumerable: false, configurable: false, writable: false };
  Object.defineProperty(window, "dockpanda", Object.assign({ value: Object.freeze({ available: true, version: version, call: call }) }, hidden));
  Object.defineProperty(window, "__dockpandaReply", Object.assign({ value: reply }, hidden));
})();
