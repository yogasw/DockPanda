(function () {
  var Native = window.Notification;
  if (typeof Native !== "function" || typeof Proxy !== "function") return;
  if (Object.prototype.hasOwnProperty.call(window, "__dockpandaNotificationShim")) return;
  Object.defineProperty(window, "__dockpandaNotificationShim", { value: true });
  var open = window.open;
  var sent = [];
  var LIMIT = 20;
  var WINDOW_MS = 60000;
  function text(value, max) {
    return value == null ? "" : String(value).slice(0, max);
  }
  function report(title, options) {
    var now = Date.now();
    while (sent.length && now - sent[0] > WINDOW_MS) sent.shift();
    if (sent.length >= LIMIT) return;
    sent.push(now);
    var body = options && typeof options === "object" ? options.body : "";
    var url = "dockpanda-notification:?title=" + encodeURIComponent(text(title, 200)) +
      "&body=" + encodeURIComponent(text(body, 400));
    open.call(window, url, "_blank", "noopener");
  }
  var Wrapped = new Proxy(Native, {
    construct: function (target, args, newTarget) {
      try { report(args[0], args[1]); } catch (error) { /* never break the page */ }
      return Reflect.construct(target, args, newTarget === Wrapped ? target : newTarget);
    }
  });
  Object.defineProperty(window, "Notification", { value: Wrapped, writable: true, configurable: true, enumerable: false });
})();
