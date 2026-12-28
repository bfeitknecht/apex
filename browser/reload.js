// Only for `just serve`: load the page again after its file or the app changed.
let seen;
setInterval(async () => {
  try {
    const files = await Promise.all(
      [location.pathname, "/apex_bg.wasm"].map((file) =>
        fetch(file, { method: "HEAD", cache: "no-store" }),
      ),
    );
    const now = files.map((file) => file.headers.get("last-modified")).join();
    if (seen && now !== seen) location.reload();
    seen = now;
  } catch {}
}, 1000);
