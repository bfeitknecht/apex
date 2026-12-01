// One URL and two versions: static and dynamic.
//
// The document at `/` is the static version that Typst generates from
// `static/`. This script upgrades it in place. If the browser can run
// WebAssembly, the dynamic version (its browser frontend, drawn by Ratzilla)
// replaces the static one at the same URL. The site has no second path and no
// second host. If the browser cannot run WebAssembly, or if scripting is off,
// the static version stays as it is.
//
// The script swaps only after the module of the dynamic version has loaded. A
// failed download therefore leaves the reader on the static version and not on
// a black screen.
(function () {
  "use strict";

  // `?static` keeps the static version, in any browser
  // (https://0xbf.ch/?static).
  if (/[?&]static(?:[=&]|$)/.test(location.search)) {
    return;
  }

  var canRun =
    "WebAssembly" in window && typeof WebAssembly.instantiate === "function";
  if (!canRun) {
    return;
  }

  // The elements the dynamic version draws on (`src/frontends/browser`,
  // `cursor.js`, `dynamic.css`). The SVG holds the tone map of the colony in
  // the light scheme.
  var shell = document.createElement("div");
  shell.id = "dynamic-shell";
  shell.innerHTML =
    '<pre id="selectable-text"></pre>' +
    '<canvas id="lichen-pixels" width="320" height="200"></canvas>' +
    '<canvas id="unicode-glyph"></canvas>' +
    '<div id="cell-cursor" aria-hidden="true"></div>' +
    '<div id="selection-highlights" aria-hidden="true"></div>' +
    '<svg width="0" height="0" aria-hidden="true" style="position:absolute"><defs>' +
    '<filter id="lichen-light-tones" color-interpolation-filters="sRGB"><feComponentTransfer>' +
    '<feFuncR type="table" tableValues="0 .25 .5 1 1"></feFuncR>' +
    '<feFuncG type="table" tableValues="0 .25 .5 1 1"></feFuncG>' +
    '<feFuncB type="table" tableValues="0 .25 .5 1 1"></feFuncB>' +
    "</feComponentTransfer></filter></defs></svg>";

  function link(href) {
    var element = document.createElement("link");
    element.rel = "stylesheet";
    element.href = href;
    document.head.appendChild(element);
  }

  function script(src) {
    var element = document.createElement("script");
    element.src = src;
    element.defer = true;
    document.head.appendChild(element);
  }

  // The dynamic version draws the whole viewport. The code removes everything
  // that the static version brought with it: its text, its links and its
  // footer. Only the elements of the dynamic version stay. If both remained,
  // the mirrored text layer would appear twice and selection would be
  // ambiguous. The inline `<style>` of the static version and any
  // `<link rel=stylesheet>` go too, so the canvas of the
  // dynamic version always fills the viewport.
  //
  // `children` is a live collection. Copy it first: removal in a live loop
  // skips the next element.
  function remove(elements) {
    Array.prototype.slice.call(elements).forEach(function (element) {
      element.remove();
    });
  }

  function swap() {
    remove(document.body.children);
    remove(document.head.querySelectorAll('link[rel="stylesheet"], style'));
    document.body.appendChild(shell);
    link("/dynamic.css");
    script("/cursor.js");
  }

  import("/apex.js")
    .then(function (module) {
      swap();
      // The glue module takes the name of the crate. An explicit wasm path keeps
      // this code independent of how `import.meta.url` resolves behind a proxy.
      return module.default("/apex_bg.wasm");
    })
    .catch(function (error) {
      // Leave the static version alone: it is the fallback, not an error.
      console.warn("apex: the dynamic version did not start, staying on the static version", error);
    });
})();
