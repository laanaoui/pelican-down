// Shows a "Download this video" bar at the top right of videos.
(() => {
  if (globalThis.pdmPanel) return;
  globalThis.pdmPanel = true;
  const ask = m => { try { return chrome.runtime.sendMessage(m).catch(() => null); } catch { return Promise.resolve(null); } };
  const MIN_W = 200, MIN_H = 110;
  const closed = new WeakMap(); // video -> the address it was closed for
  let host, root, video, menu, timer, open = false;

  addEventListener("click", e => {
    const name = e.altKey ? "Alt" : e.ctrlKey ? "Ctrl" : e.shiftKey ? "Shift" : "";
    if (name && e.isTrusted) ask({ cmd: "key", name });
  }, true);

  chrome.runtime.onMessage.addListener((m, s, done) => {
    if (m.cmd === "links") {
      let as = [...document.links];
      if (m.sel) { const x = getSelection(); as = as.filter(a => x.containsNode(a, true)); }
      done([...new Set(as.map(a => a.href).filter(h => /^(https?|ftp):/.test(h)))].slice(0, 2000));
    } else if (m.cmd === "note") note(m.text);
    else if (m.cmd === "changed" && open) fill();
  });

  function note(text) {
    const b = document.createElement("div");
    const r = b.attachShadow({ mode: "closed" });
    const t = document.createElement("div");
    t.textContent = text;
    t.setAttribute("role", "status");
    t.style.cssText = "position:fixed;z-index:2147483647;right:16px;top:16px;max-width:320px;padding:10px 14px;background:#1c2128;color:#fff;border-radius:8px;font:13px 'Segoe UI',sans-serif";
    r.append(t);
    document.documentElement.append(b);
    setTimeout(() => b.remove(), 4000);
  }
  function button(text, title, cls, act) {
    const b = document.createElement("button");
    b.textContent = text;
    b.className = cls;
    if (title) { b.title = title; b.setAttribute("aria-label", title); }
    b.onclick = e => { e.preventDefault(); e.stopPropagation(); if (e.isTrusted) act(); };
    return b;
  }
  function hide() { if (host) host.remove(); host = root = video = menu = null; open = false; }
  function place() {
    if (!host || !video) return;
    const r = video.getBoundingClientRect();
    if (!video.isConnected || r.width < MIN_W || r.height < MIN_H || r.bottom < 40 || r.top > innerHeight || r.right < 60) { host.style.display = "none"; return; }
    host.style.display = "block";
    const w = host.offsetWidth || 190, tall = 34;
    // above the picture when there is room, otherwise just inside its corner
    host.style.left = Math.max(4, Math.min(innerWidth - w - 4, r.right - w)) + "px";
    host.style.top = (r.top >= tall + 60 ? r.top - tall : Math.max(4, r.top + 6)) + "px";
  }
  function build(v) {
    hide();
    video = v;
    host = document.createElement("div");
    host.style.cssText = "all:initial;position:fixed;z-index:2147483647;visibility:hidden";
    root = host.attachShadow({ mode: "closed" });
    const css = document.createElement("link");
    css.rel = "stylesheet";
    css.href = chrome.runtime.getURL("panel.css");
    const me = host;
    css.onload = () => { me.style.visibility = "visible"; place(); };
    const bar = document.createElement("div");
    bar.className = "bar";
    const go = button("", "", "go", () => { open = !open; open ? fill() : drop(); });
    go.append(document.createElement("i"), "Download this video");
    go.setAttribute("aria-haspopup", "menu");
    bar.append(go,
      button("?", "About this bar", "small", () => { open = true; show([words("Pick a version to hand it to Parallel Download Manager. The bar can be turned off there, in Options, General.")]); }),
      button("×", "Close", "small", () => { closed.set(video, key(video)); hide(); }));
    root.append(css, bar);
    (document.fullscreenElement && document.fullscreenElement.contains(v) && document.fullscreenElement !== v ? document.fullscreenElement : document.documentElement).append(host);
    place();
  }
  const key = v => location.href + "|" + (v.currentSrc || "");
  const words = t => { const p = document.createElement("p"); p.textContent = t; return p; };
  function drop() { if (menu) menu.remove(); menu = null; }
  function show(nodes) {
    if (!root) return;
    drop();
    menu = document.createElement("div");
    menu.className = "menu";
    menu.append(...nodes);
    root.append(menu);
  }
  const clean = t => (t || "video").replace(/^\(\d+\)\s*/, "").replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 100) || "video";
  const mb = n => n ? ", " + (n / 1048576).toFixed(1) + " MB" : "";
  async function fill() {
    const v = video;
    const info = await ask({ cmd: "panel" });
    if (!root || v !== video) return;
    if (!info) return show([words("The add-on was updated. Reload this page to use it.")]);
    if (!info.app) return show([words("Parallel Download Manager isn't running. Start it and try again.")]);
    const list = info.media.slice();
    const src = /^https?:/.test(v.currentSrc || "") ? v.currentSrc : "";
    if (src && !list.some(x => x.url === src)) list.unshift({ url: src, kind: (/\.(\w{2,4})(\?|$)/.exec(src) || [])[1]?.toUpperCase() || "MP4", h: 0, size: 0 });
    for (const x of list) if (x.url === src && !x.h) x.h = v.videoHeight;
    if (!list.length) return show([words("This site sends the video in protected or split pieces, so there is no single file to download.")]);
    const title = clean(info.title || document.title);
    const ext = x => x.kind.toLowerCase();
    const send = async x => {
      open = false; drop();
      if (!await ask({ cmd: "send", url: x.url, name: title + (x.h ? " " + x.h + "p" : "") + "." + ext(x) })) note("Parallel Download Manager didn't answer.");
    };
    const nodes = [];
    if (list.length > 1) {
      nodes.push(button("Download all", "", "", async () => {
        open = false; drop();
        if (!await ask({ cmd: "sendall", links: list.map(x => x.url) })) note("Parallel Download Manager didn't answer.");
      }), document.createElement("hr"));
    }
    list.forEach((x, k) => {
      const t = `${k + 1}. ${title}, ${x.kind} file${x.h ? ", quality " + x.h + "p" + (x.h >= 720 ? " HD" : "") : ""}${mb(x.size)}${x.only ? " (no sound)" : ""}`;
      const b = button(t, "", "", () => send(x));
      b.title = t;
      nodes.push(b);
    });
    show(nodes);
  }
  async function scan() {
    timer = 0;
    if (host && !host.isConnected) hide();
    let best, area = 0;
    for (const v of document.querySelectorAll("video")) {
      const r = v.getBoundingClientRect();
      const a = Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0));
      const ready = v.currentSrc || v.srcObject || v.readyState > 0;
      if (ready && r.width >= MIN_W && r.height >= MIN_H && a > area && closed.get(v) !== key(v)) { best = v; area = a * (v.paused ? 1 : 2); }
    }
    if (!best) { if (host && !open) hide(); return; }
    if (best !== video) {
      const info = await ask({ cmd: "panel" });
      if (info && info.on && best.isConnected && best !== video && closed.get(best) !== key(best)) build(best);
      return;
    }
    place();
  }
  function soon(ms = 250) { if (!timer) timer = setTimeout(scan, ms); }
  for (const e of ["play", "playing", "loadedmetadata", "emptied", "resize"]) document.addEventListener(e, () => soon(), true);
  let frame = 0;
  const move = () => { if (host && !frame) frame = requestAnimationFrame(() => { frame = 0; place(); }); soon(400); };
  addEventListener("scroll", move, { passive: true, capture: true });
  addEventListener("resize", move, { passive: true });
  document.addEventListener("fullscreenchange", () => { hide(); soon(100); });
  addEventListener("pointerdown", e => { if (open && host && !e.composedPath().includes(host)) { open = false; drop(); } }, true);
  addEventListener("keydown", e => { if (open && e.key === "Escape") { open = false; drop(); } }, true);
  // only pages with a video pay for the slow check that follows layout changes
  setInterval(() => { if (!document.hidden && (host || document.querySelector("video"))) soon(0); }, 1200);
  soon(600);
})();
