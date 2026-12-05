(function () {
  // Reports which static files a page loaded, so the host can keep an offline copy of them.
  // Only URLs leave the page (never bodies, never cookies); the host fetches them itself
  // and keeps only what the offline rules allow.
  if (window.top !== window) return;
  if (!/^https?:$/.test(location.protocol)) return;
  if (Object.prototype.hasOwnProperty.call(window, "__dockpandaOfflineReport")) return;
  Object.defineProperty(window, "__dockpandaOfflineReport", { value: true });
  var open = window.open;
  var MAX_URLS = 150;
  var MAX_URL_LENGTH = 1500;
  var DELAY_MS = 3000;
  var SKIP = { fetch: 1, xmlhttprequest: 1, beacon: 1, other: 0 };
  function collect() {
    var urls = [];
    function add(value) {
      if (typeof value !== "string" || !value || value.length > MAX_URL_LENGTH) return;
      if (urls.length < MAX_URLS && urls.indexOf(value) === -1) urls.push(value);
    }
    try {
      var entries = performance.getEntriesByType("resource");
      for (var i = 0; i < entries.length; i++) {
        if (!SKIP[entries[i].initiatorType]) add(entries[i].name);
      }
    } catch (error) { /* resource timing is optional */ }
    try {
      var nodes = document.querySelectorAll('script[src], link[rel~="stylesheet"], link[rel~="icon"], link[rel="manifest"], img[src]');
      for (var j = 0; j < nodes.length; j++) add(nodes[j].src || nodes[j].href);
    } catch (error) { /* never break the page */ }
    return urls;
  }
  function send() {
    try {
      var urls = collect();
      if (!urls.length) return;
      open.call(window, "dockpanda-offline:?urls=" + encodeURIComponent(JSON.stringify(urls)), "_blank", "noopener");
    } catch (error) { /* never break the page */ }
  }
  function later() { setTimeout(send, DELAY_MS); }
  if (document.readyState === "complete") later(); else window.addEventListener("load", later, { once: true });
})();
