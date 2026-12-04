// Shows a "Download this video" bar at the top right of videos.
(() => {
  // after an update the new script takes over from the one left in the page
  if (globalThis.pdmPanel && globalThis.pdmPanel.stop) globalThis.pdmPanel.stop();
  const life = new AbortController();
  const signal = life.signal;
  globalThis.pdmPanel = { stop() { life.abort(); clearInterval(tick); hide(); } };
  const ask = m => { try { return chrome.runtime.sendMessage(m).catch(() => null); } catch { return Promise.resolve(null); } };
  const MIN_W = 200;
  const sound = v => v.localName === "audio";
  const minH = v => sound(v) ? 20 : 110;
  const closed = new WeakMap(); // video -> the address it was closed for
  let host, where, root, video, menu, timer, tick, open = false;
  // Ad blockers hide boxes that look like pop-up ads by their inline style, so
  // look and place are kept inside, where they also outrank a page's own rules.
  const HOST = ":host { all: initial !important; position: fixed !important; z-index: 2147483647 !important; ";
  const CSS = `
.bar, .menu { font: 12px "Segoe UI", system-ui, sans-serif; color: #111; background: #fafafa; border: 1px solid #c9ced5 }
.bar { display: flex; align-items: center; gap: 2px; padding: 1px 3px; height: 25px; box-sizing: border-box; width: max-content; background: linear-gradient(#e4eefb, #a9c3e8); border-color: #9db4d6 }
button { all: unset; box-sizing: border-box; cursor: pointer; padding: 6px 10px }
button:hover { background: #eef1f4 }
button:focus-visible { outline: 2px solid #0d7490; outline-offset: -2px }
.bar button { height: 20px; border: 1px solid #6f8fc0; border-radius: 4px; background: linear-gradient(#fff, #c5d8f2); padding: 0 }
.bar button:hover { background: linear-gradient(#fff, #e2edfb) }
.go { display: flex; align-items: center; gap: 2px }
.bar .go { padding: 0 10px 0 8px; border-radius: 8px; font: bold 14px Arial, sans-serif; color: #e8501d }
.go i { width: 0; height: 0; border-left: 14px solid #1fb53a; border-top: 7px solid transparent; border-bottom: 7px solid transparent }
.bar .small { width: 16px; font: bold 13px/18px Arial, sans-serif; color: #2f4f86; text-align: center }
.menu { margin-top: 1px; padding: 4px 8px; border-radius: 6px; box-shadow: 0 3px 10px #0003; width: max-content; max-width: 500px; max-height: 320px; overflow: auto; position: absolute; left: 4px }
.menu.back { left: auto; right: 0 }
.menu button { display: block; width: 100%; padding: 3px 28px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; border-radius: 4px }
.menu hr { border: 0; border-top: 1px solid #e2e5e9; margin: 4px }
.menu p { margin: 6px 10px; line-height: 1.4; width: 260px }
@media (prefers-color-scheme: dark) {
  .menu { background: #22262b; color: #e6e9ed; border-color: #3a4047 }
  .menu button:hover { background: #30353c }
  .menu hr { border-color: #3a4047 }
}`;

  addEventListener("click", e => {
    const name = e.altKey ? "Alt" : e.ctrlKey ? "Ctrl" : e.shiftKey ? "Shift" : "";
    if (name && e.isTrusted) ask({ cmd: "key", name });
  }, { capture: true, signal });

  chrome.runtime.onMessage.addListener((m, s, done) => {
    if (m.cmd === "links") {
      let as = [...document.links];
      if (m.sel) { const x = getSelection(); as = as.filter(a => x.containsNode(a, true)); }
      done([...new Set(as.map(a => a.href).filter(h => /^(https?|ftp):/.test(h)))].slice(0, 2000));
    } else if (m.cmd === "note") note(m.text);
    else if (m.cmd === "changed" && open) fill();
  });

  function note(text) {
    const b = document.createElement("pdm-note");
    const r = b.attachShadow({ mode: "closed" });
    const t = document.createElement("div");
    t.textContent = text;
    t.setAttribute("role", "status");
    t.style.cssText = "position:fixed;z-index:2147483647;right:16px;top:16px;max-width:320px;padding:10px 14px;background:#1c2128;color:#fff;border-radius:8px;font:13px 'Segoe UI',sans-serif";
    const look = new CSSStyleSheet();
    look.replaceSync(":host { all: initial !important; display: block !important }");
    r.adoptedStyleSheets = [look];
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
    if (!video.isConnected || r.width < MIN_W || r.height < minH(video) || r.bottom < 40 || r.top > innerHeight || r.right < 60) { where.replaceSync(HOST + "display: none !important }"); return; }
    const w = host.offsetWidth || 224, tall = 25;
    // above the picture when there is room, otherwise just inside its corner
    const x = Math.max(4, Math.min(innerWidth - w - 4, r.right - w));
    const y = r.top >= tall ? r.top - tall : Math.max(4, r.top + 6);
    where.replaceSync(`${HOST}display: block !important; left: ${x}px !important; top: ${y}px !important }`);
  }
  function build(v) {
    hide();
    video = v;
    host = document.createElement("pdm-bar");
    where = new CSSStyleSheet();
    where.replaceSync(HOST + "display: block !important }");
    root = host.attachShadow({ mode: "closed" });
    const css = new CSSStyleSheet();
    css.replaceSync(CSS);
    root.adoptedStyleSheets = [where, css];
    const bar = document.createElement("div");
    bar.className = "bar";
    const go = button("", "", "go", () => { open = !open; open ? fill() : drop(); });
    go.append(document.createElement("i"), sound(v) ? "Download this sound" : "Download this video");
    go.setAttribute("aria-haspopup", "menu");
    bar.append(go,
      button("?", "About this bar", "small", () => { open = true; show([words("Pick a version to hand it to Parallel Download Manager. The bar can be turned off there, in Options, General.")]); }),
      button("×", "Close", "small", () => { closed.set(video, key(video)); hide(); }));
    root.append(bar);
    (document.fullscreenElement && document.fullscreenElement.contains(v) && document.fullscreenElement !== v ? document.fullscreenElement : document.documentElement).append(host);
    place();
  }
  // what the add-on's other half knows; an older one left running answers less
  async function panel(wake) {
    const p = await ask({ cmd: "panel", wake });
    if (p) return p;
    const app = await ask({ cmd: "ping" });
    const media = await ask({ cmd: "media" });
    if (!app && !media) return null;
    return { on: app ? !!app.panels : true, app: !!app, title: document.title, media: (media || []).map(x => ({ h: 0, size: 0, ...x, kind: x.kind || (x.type === "stream" ? "TS" : (x.type || "").split("/")[1] || "MP4").toUpperCase() })) };
  }
  const sources = v => [...new Set([v.currentSrc, v.src, ...[...v.querySelectorAll("source")].map(s => s.src)])].filter(u => /^https?:/.test(u || "") && !/\.(m3u8|mpd)(\?|$)/.test(u));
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
    // the list opens to the right, or back over the page when there is no room
    const at = host.getBoundingClientRect();
    menu.classList.toggle("back", at.left + menu.offsetWidth + 8 > innerWidth);
  }
  const clean = t => (t || "video").replace(/^\(\d+\)\s*/, "").replace(/ - YouTube$/, "").replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 100) || "video";
  const mb = n => n ? ", " + (n / 1048576).toFixed(1) + " MB" : "";
  async function fill() {
    const v = video;
    const info = await panel(true);
    if (!root || v !== video) return;
    if (!info) return show([words("The add-on was updated. Reload this page; if that does not help, press the round arrow on the add-on's card at chrome://extensions.")]);
    if (!info.app) return show([words("Parallel Download Manager couldn't be started. Start it and try again.")]);
    const list = info.media.slice();
    const src = v.currentSrc;
    for (const u of sources(v).reverse()) if (!list.some(x => x.url === u)) list.unshift({ url: u, kind: (/\.(\w{2,4})(\?|$)/.exec(u) || [])[1]?.toUpperCase() || (sound(v) ? "MP3" : "MP4"), h: 0, size: 0 });
    for (const x of list) if (x.url === src && !x.h) x.h = v.videoHeight || 0;
    // nothing whole was seen: the program may know the page's versions
    if (!list.length || list.every(x => x.only)) {
      const page = location.href;
      let r, t = 0, miss = 0;
      do {
        if (t) { show([words(r.getting ? "Setting up the video helper, once only. " + r.getting : r.getting === "" ? "Setting up the video helper, once only." : "Looking for the versions of this video...")]); if (r.getting !== undefined) t = 1; await new Promise(f => setTimeout(f, 700)); }
        r = await ask({ cmd: "video", url: page });
        // a busy program can miss one question
        if (r) miss = 0; else if (++miss < 6) r = { wait: true };
        if (!root || v !== video || !open || page !== location.href) return;
      } while (r && r.wait && ++t < 140);
      if (r && r.rows && r.rows.length) list.splice(0, list.length, ...r.rows);
      else if (!list.length) return show([words(r && r.helper === false ? "This site sends picture and sound in split pieces. That needs the free video helper (yt-dlp): in Parallel Download Manager choose Set up the browser add-on, then Install now."
        : r && r.error ? "No version can be downloaded here. " + r.error : "This site sends the video in protected or split pieces, so there is no single file to download.")]);
    }
    const title = clean(info.title || document.title);
    const ext = x => x.kind.toLowerCase();
    const send = async x => {
      open = false; drop();
      if (!await ask({ cmd: "send", url: x.url, name: x.url.includes("#pdm=") ? "" : title + (x.h ? " " + x.h + "p" : "") + "." + ext(x) })) note("Parallel Download Manager didn't answer.");
    };
    const nodes = [];
    if (list.length > 1) {
      nodes.push(button("Download all", "", "", async () => {
        open = false; drop();
        if (!await ask({ cmd: "sendall", links: list.map(x => x.url) })) note("Parallel Download Manager didn't answer.");
      }), document.createElement("hr"));
    }
    list.forEach((x, k) => {
      const t = `${k + 1}. ${title.length > 36 ? title.slice(0, 35).trim() + "..." : title}, ${x.kind} file${x.h ? ", quality " + x.h + "p" + (x.h >= 720 ? " HD" : "") : ""}${x.note ? ", " + x.note : ""}${mb(x.size)}${x.only ? " (no sound)" : ""}`;
      const b = button(t, "", "", () => send(x));
      b.title = title + ", " + t;
      nodes.push(b);
    });
    show(nodes);
  }
  // players also sit inside open components, which a plain search doesn't enter
  let rooms = [], looked = 0;
  function players() {
    if (Date.now() - looked > 4000) {
      looked = Date.now();
      rooms = [];
      const walk = (r, deep) => {
        for (const e of r.querySelectorAll("*")) if (e.shadowRoot && rooms.length < 300 && deep < 6) { rooms.push(e.shadowRoot); walk(e.shadowRoot, deep + 1); }
      };
      walk(document, 0);
    }
    return [document, ...rooms].flatMap(r => [...r.querySelectorAll("video, audio[controls]")]);
  }
  // a small silent loop without controls is decoration; anything playable counts
  const player = (v, r) => {
    if (sound(v)) return r.width >= MIN_W && r.height >= minH(v);
    if (r.width < MIN_W || r.height < minH(v)) return false;
    const st = getComputedStyle(v);
    if (st.visibility === "hidden") return false;
    return v.controls || v.currentSrc || v.srcObject || v.readyState > 0 || v.poster || sources(v).length > 0;
  };
  async function scan() {
    timer = 0;
    if (signal.aborted) return;
    if (host && !host.isConnected) hide();
    let best, area = 0;
    for (const v of players()) {
      const r = v.getBoundingClientRect();
      const a = Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0));
      if (a > area && player(v, r) && closed.get(v) !== key(v)) { best = v; area = a * (v.paused ? 1 : 2); }
    }
    if (!best) { if (host && !open) hide(); return; }
    if (best !== video) {
      const info = await panel();
      if ((!info || info.on) && best.isConnected && best !== video && closed.get(best) !== key(best)) build(best);
      return;
    }
    place();
  }
  function soon(ms = 250) { if (!timer) timer = setTimeout(scan, ms); }
  for (const e of ["play", "playing", "loadedmetadata", "emptied", "resize"]) document.addEventListener(e, () => soon(), { capture: true, signal });
  let frame = 0;
  const move = () => { if (host && !frame) frame = requestAnimationFrame(() => { frame = 0; place(); }); soon(400); };
  addEventListener("scroll", move, { passive: true, capture: true, signal });
  addEventListener("resize", move, { passive: true, signal });
  document.addEventListener("fullscreenchange", () => { hide(); soon(100); }, { signal });
  addEventListener("pointerdown", e => { if (open && host && !e.composedPath().includes(host)) { open = false; drop(); } }, { capture: true, signal });
  addEventListener("keydown", e => { if (open && e.key === "Escape") { open = false; drop(); } }, { capture: true, signal });
  // only pages with a video pay for the slow check that follows layout changes
  tick = setInterval(() => { if (!document.hidden && (host || players().length)) soon(0); }, 1200);
  soon(600);
})();
