// Replaces the static version with the dynamic one, once its module has loaded.
// `?static` keeps the static version. `?verbose` logs to the console.
(function () {
  "use strict";

  var search = location.search;
  if (/[?&]static(?:[=&]|$)/.test(search)) {
    return;
  }
  if (!(
    "WebAssembly" in window && typeof WebAssembly.instantiate === "function"
  )) {
    return;
  }
  var verbose = /[?&]verbose(?:[=&]|$)/.test(search);
  function log(message) {
    if (verbose) {
      console.log("apex: " + message);
    }
  }

  // Start all downloads at once: the module, the wasm and the font.
  var wasm = fetch("/apex_bg.wasm");
  var font = new FontFace("Commit Mono", "url(/CommitMono-400-Regular.otf)");
  document.fonts.add(font);
  font.load().then(
    function () {
      log("font loaded");
    },
    function (error) {
      console.warn("apex: the font did not load", error);
    },
  );

  // The SVG is the tone map of the colony in the light scheme.
  var shell = document.createElement("div");
  shell.id = "dynamic-shell";
  shell.innerHTML =
    '<canvas id="grid"></canvas>' +
    '<canvas id="lichen-pixels" width="320" height="200"></canvas>' +
    '<pre id="selectable-text"></pre>' +
    '<div id="cell-cursor" aria-hidden="true"></div>' +
    '<div id="selection-highlights" aria-hidden="true"></div>' +
    '<svg width="0" height="0" aria-hidden="true" style="position:absolute"><defs>' +
    '<filter id="lichen-light-tones" color-interpolation-filters="sRGB"><feComponentTransfer>' +
    '<feFuncR type="table" tableValues="0 .25 .5 1 1"></feFuncR>' +
    '<feFuncG type="table" tableValues="0 .25 .5 1 1"></feFuncG>' +
    '<feFuncB type="table" tableValues="0 .25 .5 1 1"></feFuncB>' +
    "</feComponentTransfer></filter></defs></svg>";

  function swap() {
    // Copies: `children` is live and shrinks during removal.
    var old = Array.prototype.slice
      .call(document.body.children)
      .concat(
        Array.prototype.slice.call(
          document.head.querySelectorAll('link[rel="stylesheet"], style'),
        ),
      );
    old.forEach(function (element) {
      element.remove();
    });
    document.body.appendChild(shell);
    var style = document.createElement("link");
    style.rel = "stylesheet";
    style.href = "/dynamic.css";
    document.head.appendChild(style);
    var cursor = document.createElement("script");
    cursor.src = "/cursor.js";
    document.head.appendChild(cursor);
    log("swapped to the dynamic version");
  }

  var started = performance.now();
  import("/apex.js")
    .then(function (module) {
      log(
        "module loaded after " +
          Math.round(performance.now() - started) +
          " ms",
      );
      swap();
      return module.default({ module_or_path: wasm });
    })
    .then(function () {
      log("started after " + Math.round(performance.now() - started) + " ms");
    })
    .catch(function (error) {
      console.warn(
        "apex: the dynamic version did not start, staying on the static version",
        error,
      );
    });
})();
