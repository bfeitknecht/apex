// Replaces the static version with the dynamic one, once its module has loaded.
(function () {
  "use strict";

  if (/[?&]static(?:[=&]|$)/.test(location.search)) {
    return;
  }

  var canRun =
    "WebAssembly" in window && typeof WebAssembly.instantiate === "function";
  if (!canRun) {
    return;
  }

  // The SVG is the tone map of the colony in the light scheme.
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

  // The copy is needed: `children` is live and shrinks during removal.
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
      return module.default("/apex_bg.wasm");
    })
    .catch(function (error) {
      console.warn(
        "apex: the dynamic version did not start, staying on the static version",
        error,
      );
    });
})();
