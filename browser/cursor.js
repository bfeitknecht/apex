/* The cell cursor and the selection highlights, drawn over the canvas. */
(() => {
  const root = document.documentElement;
  const layer = document.getElementById("selectable-text");
  const cursor = document.getElementById("cell-cursor");
  const highlights = document.getElementById("selection-highlights");
  let point = null;
  let queued = false;

  function cell() {
    const style = getComputedStyle(layer);
    return [
      parseFloat(style.getPropertyValue("--cell-width")),
      parseFloat(style.getPropertyValue("--cell-height")),
    ];
  }

  function hide() {
    point = null;
    cursor.style.display = "none";
  }

  // The pointer left the page: give the browser its own cursor back.
  function leave() {
    hide();
    root.classList.remove("cell-cursor");
  }

  function show() {
    queued = false;
    const selection = window.getSelection();
    const [width, height] = cell();
    // Over a link the lit link is the cursor.
    const overLink =
      getComputedStyle(layer).display !== "none" &&
      layer.dataset.clickable === "true";
    if (
      !point ||
      !width ||
      !height ||
      overLink ||
      (selection && !selection.isCollapsed)
    ) {
      cursor.style.display = "none";
      return;
    }
    const origin = layer.getBoundingClientRect().top;
    Object.assign(cursor.style, {
      display: "block",
      width: width + "px",
      height: height + "px",
      left: Math.floor(point.x / width) * width + "px",
      top: Math.floor((point.y - origin) / height) * height + "px",
    });
  }

  function move(event) {
    point = { x: event.clientX, y: event.clientY };
    root.classList.add("cell-cursor");
    if (!queued) {
      queued = true;
      requestAnimationFrame(show);
    }
  }

  document.addEventListener("mousemove", move);
  // Fires when the pointer comes back, before it moves.
  document.addEventListener("mouseover", move);
  document.addEventListener("mouseout", (event) => {
    if (!event.relatedTarget) {
      leave();
    }
  });
  window.addEventListener("blur", leave);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      leave();
    }
  });
  // Typing and scrolling hide the cell cursor until the pointer moves.
  document.addEventListener("keydown", (event) => {
    if (!["Shift", "Control", "Alt", "Meta"].includes(event.key)) {
      hide();
      layer.dataset.clickable = "false";
    }
  });
  document.addEventListener("wheel", hide, { passive: true });
  // The page scrolls on a touch screen. That also clears a selection.
  document.addEventListener(
    "scroll",
    () => {
      hide();
      const selected = window.getSelection();
      if (selected && !selected.isCollapsed) {
        selected.removeAllRanges();
      }
    },
    { passive: true },
  );

  // One rect per row, snapped to cells: overlaps would invert twice.
  function selection() {
    show();
    highlights.replaceChildren();
    const selected = window.getSelection();
    if (
      !selected ||
      selected.isCollapsed ||
      !selected.rangeCount ||
      !layer.contains(selected.anchorNode) ||
      !layer.contains(selected.focusNode)
    ) {
      return;
    }
    const [width, height] = cell();
    if (!width || !height) {
      return;
    }
    const origin = layer.getBoundingClientRect().top;
    const rows = new Map();
    for (const rect of selected.getRangeAt(0).getClientRects()) {
      if (rect.width <= 0 || rect.height <= 0) {
        continue;
      }
      const row = Math.floor((rect.top - origin + rect.height / 2) / height);
      const a = Math.round(rect.left / width);
      const b = Math.round(rect.right / width);
      if (b <= a) {
        continue;
      }
      const span = rows.get(row);
      rows.set(
        row,
        span ? [Math.min(span[0], a), Math.max(span[1], b)] : [a, b],
      );
    }
    for (const [row, [a, b]] of rows) {
      const rect = document.createElement("div");
      rect.className = "selection-rect";
      Object.assign(rect.style, {
        left: a * width + "px",
        top: row * height + "px",
        width: (b - a) * width + "px",
        height: height + "px",
      });
      highlights.appendChild(rect);
    }
  }
  document.addEventListener("selectionchange", selection);
  // WebKit can replace the selected text without a selectionchange event.
  new MutationObserver(() => highlights.replaceChildren()).observe(layer, {
    childList: true,
  });
  window.addEventListener("resize", selection);
})();
