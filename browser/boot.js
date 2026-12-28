// static/site.typ puts this script after the static page.
(async () => {
  const query = new URLSearchParams(location.search);
  if (query.has("static") || !window.WebAssembly?.compile) return;

  const started = performance.now();
  function log(message) {
    if (query.has("verbose"))
      console.log(
        `apex: ${message} after ${Math.round(performance.now() - started)} ms`,
      );
  }

  async function download(path) {
    const response = await fetch(path);
    if (!response.ok) throw new Error(`${path}: ${response.status}`);
    return response;
  }

  async function compile() {
    const response = await download("/apex_bg.wasm");
    return WebAssembly.compileStreaming &&
      response.headers.get("content-type") === "application/wasm"
      ? WebAssembly.compileStreaming(response)
      : WebAssembly.compile(await response.arrayBuffer());
  }

  try {
    const font = new FontFace(
      "Commit Mono",
      "url(/CommitMono-400-Regular.woff2)",
    );
    document.fonts.add(font);
    const [{ default: start }, wasm, css] = await Promise.all([
      import("/apex.js"),
      compile(),
      download("/dynamic.css").then((response) => response.text()),
      font
        .load()
        .catch((error) => console.warn("apex: using fallback font", error)),
    ]);
    log("ready");
    const shell = document.createElement("div");
    shell.id = "dynamic-shell";
    shell.innerHTML =
      '<div id="screen"><div id="viewport"></div><canvas id="overlay"></canvas><canvas id="rail"></canvas>' +
      '<canvas id="lichen-pixels" width="320" height="200"></canvas></div>' +
      '<canvas id="grid"></canvas>' +
      '<pre id="selectable-text"></pre>' +
      '<div id="cell-cursor" aria-hidden="true"></div>' +
      '<div id="selection-highlights" aria-hidden="true"></div>' +
      '<svg width="0" height="0" aria-hidden="true" style="position:absolute"><defs>' +
      '<filter id="lichen-light-tones" color-interpolation-filters="sRGB"><feComponentTransfer>' +
      '<feFuncR type="table" tableValues="0 .25 .5 1 1"></feFuncR>' +
      '<feFuncG type="table" tableValues="0 .25 .5 1 1"></feFuncG>' +
      '<feFuncB type="table" tableValues="0 .25 .5 1 1"></feFuncB>' +
      "</feComponentTransfer></filter></defs></svg>";
    // Rust needs the canvases during startup. Keep the static page until it succeeds.
    shell.hidden = true;
    document.body.appendChild(shell);
    await start({ module_or_path: wasm });
    document.head.querySelector("style").textContent = css;
    document.body.replaceChildren(shell);
    shell.hidden = false;
    const cursor = document.createElement("script");
    cursor.src = "/cursor.js";
    document.head.appendChild(cursor);
    log("started");
  } catch (error) {
    document.querySelector("#dynamic-shell[hidden]")?.remove();
    console.warn("apex: the dynamic version did not start", error);
  }
})();
