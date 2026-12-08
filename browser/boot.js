// Replaces the static version with the dynamic one. static/site.typ inlines
// this script into the static HTML, so it starts without a request.
// `?static` keeps the static version. `?verbose` logs to the console.
(function () {
  "use strict";

  var search = location.search;
  if (/[?&]static(?:[=&]|$)/.test(search)) {
    return;
  }
  if (!("WebAssembly" in window && typeof WebAssembly.compile === "function")) {
    return;
  }
  var verbose = /[?&]verbose(?:[=&]|$)/.test(search);
  var started = performance.now();
  function log(message) {
    if (verbose) {
      console.log(
        "apex: " +
          message +
          " after " +
          Math.round(performance.now() - started) +
          " ms",
      );
    }
  }

  // All downloads start at once. The static version stays until all are ready.
  var wasm = fetch("/apex_bg.wasm").then(function (response) {
    if (!response.ok) {
      throw new Error("/apex_bg.wasm: " + response.status);
    }
    // Compile while it downloads. A wrong MIME type needs the slow path.
    return WebAssembly.compileStreaming &&
      /wasm/.test(response.headers.get("content-type"))
      ? WebAssembly.compileStreaming(response)
      : response.arrayBuffer().then(WebAssembly.compile);
  });
  var css = fetch("/dynamic.css").then(function (response) {
    return response.text();
  });
  var font = new FontFace("Commit Mono", "url(/CommitMono-400-Regular.otf)");
  document.fonts.add(font);
  // Without the font the dynamic version still starts, in the fallback font.
  var fontLoaded = font.load().then(null, function (error) {
    console.warn("apex: the font did not load", error);
  });
  var parsed = new Promise(function (resolve) {
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", resolve);
    } else {
      resolve();
    }
  });

  function swap(style) {
    // Copies: `children` is live and shrinks during removal.
    var old = Array.prototype.slice
      .call(document.body.children)
      .concat(
        Array.prototype.slice.call(document.head.querySelectorAll("style")),
      );
    old.forEach(function (element) {
      element.remove();
    });
    var sheet = document.createElement("style");
    sheet.textContent = style;
    document.head.appendChild(sheet);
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
    document.body.appendChild(shell);
    var cursor = document.createElement("script");
    cursor.src = "/cursor.js";
    document.head.appendChild(cursor);
  }

  Promise.all([import("/apex.js"), wasm, css, fontLoaded, parsed])
    .then(function (ready) {
      log("ready");
      swap(ready[2]);
      return ready[0].default({ module_or_path: ready[1] });
    })
    .then(function () {
      log("started");
    })
    .catch(function (error) {
      console.warn(
        "apex: the dynamic version did not start, staying on the static version",
        error,
      );
    });
})();
