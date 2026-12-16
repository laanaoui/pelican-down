(() => {
  const previous = globalThis.pelicanDownSafariMedia;
  if (previous && typeof previous.stop === "function") {
    previous.stop();
  }
  document.querySelectorAll("pelican-down-media, pelican-down-bar").forEach(element => element.remove());

  const MIN_WIDTH = 180;
  const VIDEO_HEIGHT = 90;
  const MEDIA_EXTENSIONS = new Set([
    "3g2", "3gp", "aac", "ac3", "aiff", "alac", "amr", "ape", "asf",
    "avi", "dts", "flac", "flv", "m2ts", "m4a", "m4b", "m4p", "m4v",
    "mka", "mkv", "mov", "mp2", "mp3", "mp4", "mpeg", "mpg", "mts",
    "oga", "ogg", "ogv", "opus", "rm", "rmvb", "wav", "weba", "webm",
    "wma", "wmv"
  ]);
  let host = null;
  let shadow = null;
  let player = null;
  let ui = null;
  let trigger = null;
  let menu = null;
  let open = false;
  let intervalId = 0;
  let scanTimeout = 0;
  let requestId = 0;
  let stopped = false;
  let settings = null;
  let settingsAuthorized = false;
  let settingsChecked = false;
  const dismissed = new WeakMap();
  const prefetchedPages = new Set();
  const waitingPages = new Set();

  globalThis.pelicanDownSafariMedia = {
    stop() {
      stopped = true;
      clearInterval(intervalId);
      clearTimeout(scanTimeout);
      observer.disconnect();
      host?.remove();
    }
  };

  const style = document.createElement("style");
  style.textContent = `
    :host { all: initial; position: fixed; z-index: 2147483647; display: block; }
    * { box-sizing: border-box; }
    .ui { --bg: #faf9f7; --ink: #111113; --soft: #5c5c58; --line: #cecdcb; --hover: #e9e8e4; --sel: #dde5f0; --accent: #1659c4; --on: #fff; --link: #1659c4; --bad: #b42318; color: var(--ink); font: 12px/1.35 "Segoe UI", system-ui, sans-serif; text-align: left; -webkit-font-smoothing: antialiased; position: relative; width: max-content; max-width: calc(100vw - 8px); }
    .ui.dark { --bg: #242422; --ink: #ececea; --soft: #a6a6a1; --line: #3d3d3a; --hover: #2d2d2a; --sel: #22304a; --accent: #6c9cf5; --on: #10131a; --link: #6c9cf5; --bad: #ff8f80; }
    button { all: unset; box-sizing: border-box; display: flex; align-items: center; cursor: pointer; border-radius: 7px; color: inherit; transition: background-color .08s; }
    button:hover, button[aria-expanded=true] { background: var(--hover); }
    button:active { background: var(--sel); }
    button:focus-visible { outline: 2px solid var(--link); outline-offset: -2px; }
    svg { display: block; flex: none; width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
    .bar, .menu { box-sizing: border-box; background: var(--bg); border: 1px solid var(--line); box-shadow: 0 4px 14px #00000026; }
    .bar { display: flex; align-items: center; gap: 1px; height: 32px; padding: 2px; border-radius: 10px; }
    .go { height: 26px; gap: 8px; padding: 0 9px 0 3px; font-weight: 600; white-space: nowrap; }
    .tile { display: grid; place-items: center; width: 22px; height: 22px; border-radius: 6px; background: var(--accent); color: var(--on); }
    .logo { display: block; flex: none; width: 22px; height: 22px; border-radius: 6px; }
    .small { width: 26px; height: 26px; justify-content: center; color: var(--soft); }
    .small:hover { color: var(--ink); }
    .menu { position: absolute; top: calc(100% + 4px); right: 0; width: min(340px, calc(100vw - 16px)); border-radius: 12px; overflow: hidden; display: flex; flex-direction: column; }
    .menu.up { top: auto; bottom: calc(100% + 4px); }
    .head { padding: 10px 12px 8px; border-bottom: 1px solid var(--line); }
    .head b, .name { display: block; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .soft { color: var(--soft); }
    .list { overflow: auto; overscroll-behavior: contain; padding: 4px; scrollbar-width: thin; scrollbar-color: var(--line) transparent; }
    .list button { width: 100%; min-height: 32px; padding: 0 8px; gap: 8px; }
    .list .q { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; }
    .list .q b { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .tag { flex: none; padding: 0 5px; border-radius: 4px; background: var(--sel); color: var(--link); font: 600 10px/16px "Segoe UI", system-ui, sans-serif; }
    .kind { width: 40px; color: var(--soft); }
    .size { width: 68px; text-align: right; color: var(--soft); font-variant-numeric: tabular-nums; white-space: nowrap; }
    .list svg { color: var(--soft); }
    .list button:hover svg, .list button:focus-visible svg { color: var(--link); }
    .group { padding: 8px 8px 4px; color: var(--soft); font-weight: 600; }
    .foot { padding: 4px; border-top: 1px solid var(--line); }
    .foot button { width: 100%; min-height: 32px; padding: 0 8px; gap: 8px; font-weight: 600; color: var(--link); }
    .say { margin: 0; padding: 12px 14px; line-height: 1.45; color: var(--soft); }
    .say.error { color: var(--bad); }
    .load { height: 3px; overflow: hidden; background: var(--hover); }
    .load::after { content: ""; display: block; width: 35%; height: 100%; border-radius: 2px; background: var(--accent); animation: go 1.1s ease-in-out infinite; }
    @keyframes go { from { transform: translateX(-100%); } to { transform: translateX(290%); } }
    @media (pointer: coarse) { .bar { height: 44px; } .go, .small { height: 38px; } .small { width: 38px; } .list button, .foot button { min-height: 44px; } }
    @media (prefers-color-scheme: dark) {
      .ui:not(.light):not(.dark) { --bg: #242422; --ink: #ececea; --soft: #a6a6a1; --line: #3d3d3a; --hover: #2d2d2a; --sel: #22304a; --accent: #6c9cf5; --on: #10131a; --link: #6c9cf5; --bad: #ff8f80; }
    }
    @media (prefers-reduced-motion: reduce) { .load::after { width: 100%; opacity: .6; animation: none; } }
  `;

  function mediaKind(url, mime, audio) {
    const extension = (() => {
      try {
        return new URL(url).pathname.split(".").pop().toLowerCase();
      } catch {
        return "";
      }
    })();
    const byMime = {
      "audio/aac": "AAC",
      "audio/flac": "FLAC",
      "audio/mpeg": "MP3",
      "audio/mp4": "M4A",
      "audio/ogg": "OGG",
      "audio/wav": "WAV",
      "video/mp2t": "TS",
      "video/mp4": "MP4",
      "video/quicktime": "MOV",
      "video/webm": "WEBM",
      "video/x-matroska": "MKV"
    };
    const normalizedMime = mime.split(";")[0].trim().toLowerCase();
    if (byMime[normalizedMime]) {
      return byMime[normalizedMime];
    }
    if (MEDIA_EXTENSIONS.has(extension)) {
      return extension.toUpperCase();
    }
    if (/^[a-z0-9]{2,5}$/.test(extension)) {
      return extension.toUpperCase();
    }
    const subtype = normalizedMime.split("/")[1]?.replace(/^x-/, "").split("+")[0] || "";
    if (/^[a-z0-9]{2,8}$/.test(subtype)) {
      return subtype.toUpperCase();
    }
    return audio ? "AUDIO" : "VIDEO";
  }

  function sourceChoices(element) {
    const sources = [...element.querySelectorAll("source")].map(source => ({
      url: source.src,
      type: source.type || ""
    }));
    const currentType = sources.find(source => source.url === element.currentSrc)?.type || "";
    const candidates = [
      { url: element.currentSrc, type: currentType },
      { url: element.src, type: "" },
      ...sources
    ];
    const seen = new Set();
    return candidates.flatMap(candidate => {
      if (!candidate.url) {
        return [];
      }
      try {
        const url = new URL(candidate.url, location.href);
        const extension = url.pathname.split(".").pop().toLowerCase();
        if (!["http:", "https:"].includes(url.protocol) ||
            ["m3u8", "mpd", "m4s", "ts"].includes(extension) ||
            seen.has(url.href)) {
          return [];
        }
        seen.add(url.href);
        const audio = element.localName === "audio";
        const kind = mediaKind(url.href, candidate.type, audio);
        return [{ url: url.href, kind, h: audio ? 0 : element.videoHeight || 0 }];
      } catch {
        return [];
      }
    });
  }

  function visible(element) {
    const rect = element.getBoundingClientRect();
    if (rect.width < MIN_WIDTH ||
        rect.height < (element.localName === "audio" ? 20 : VIDEO_HEIGHT) ||
        rect.bottom <= 0 || rect.top >= innerHeight ||
        rect.right <= 0 || rect.left >= innerWidth) {
      return null;
    }
    const computed = getComputedStyle(element);
    if (computed.display === "none" || computed.visibility === "hidden") {
      return null;
    }
    return rect;
  }

  browser.runtime.onMessage.addListener(message => {
    if (!message || message.type !== "pelican-down:get-media") {
      return undefined;
    }

    const items = new Map();
    for (const element of document.querySelectorAll("video, audio[controls]")) {
      if (!visible(element)) {
        continue;
      }
      for (const choice of sourceChoices(element)) {
        if (!items.has(choice.url)) {
          items.set(choice.url, {
            url: choice.url,
            kind: choice.kind,
            h: choice.h,
            size: 0
          });
        }
      }
    }
    return [...items.values()].slice(0, 20);
  });

  function skippedSite(hostname, rawList) {
    return (rawList || "").split(/\s+/).filter(Boolean).some(pattern => {
      if (pattern.includes("*")) {
        const escaped = pattern.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*");
        return new RegExp(`^${escaped}$`, "i").test(hostname);
      }
      const domain = pattern.replace(/^\*\./, "").toLowerCase();
      return hostname === domain || hostname.endsWith(`.${domain}`);
    });
  }

  function ensureUi() {
    if (host) {
      return;
    }
    host = document.createElement("pelican-down-media");
    host.style.setProperty("position", "fixed", "important");
    host.style.setProperty("z-index", "2147483647", "important");
    host.style.setProperty("margin", "0", "important");
    shadow = host.attachShadow({ mode: "closed" });
    shadow.append(style);
    document.documentElement.append(host);
  }

  function setPosition(rect) {
    const width = host.offsetWidth || 210;
    const height = host.offsetHeight || 32;
    const left = Math.max(4, Math.min(innerWidth - width - 4, rect.right - width));
    const top = rect.top >= height + 8
      ? rect.top - height - 4
      : Math.min(innerHeight - height - 4, rect.top + 6);
    host.style.setProperty("left", `${left}px`, "important");
    host.style.setProperty("top", `${Math.max(4, top)}px`, "important");
    if (menu) {
      fitMenu();
    }
  }

  const ICONS = {
    get: "M8 2v8M4.5 6.5 8 10l3.5-3.5M3 13.5h10",
    help: "M6 6.2a2 2 0 1 1 2.9 1.8c-.6.3-.9.7-.9 1.4M8 11.7v.1M8 1.8a6.2 6.2 0 1 0 0 12.4A6.2 6.2 0 0 0 8 1.8",
    close: "M4 4l8 8M12 4l-8 8",
    text: "M3 4.5h10M3 8h10M3 11.5h6"
  };

  function el(tag, className, ...children) {
    const element = document.createElement(tag);
    if (className) {
      element.className = className;
    }
    element.append(...children);
    return element;
  }

  function icon(name) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const path = document.createElementNS(svg.namespaceURI, "path");
    svg.setAttribute("viewBox", "0 0 16 16");
    svg.setAttribute("aria-hidden", "true");
    path.setAttribute("d", ICONS[name]);
    svg.append(path);
    return svg;
  }

  function makeButton(className, title, action, ...children) {
    const element = el("button", className, ...children);
    element.type = "button";
    if (title) {
      element.title = title;
      element.setAttribute("aria-label", title);
    }
    element.addEventListener("click", event => {
      event.preventDefault();
      event.stopPropagation();
      if (event.isTrusted) {
        action(event);
      }
    });
    return element;
  }

  function appLogo() {
    const image = document.createElement("img");
    image.className = "logo";
    image.alt = "";
    image.src = browser.runtime.getURL("icon48.png");
    return image;
  }

  function fitMenu() {
    if (!host || !menu) {
      return;
    }
    const bounds = host.getBoundingClientRect();
    const below = innerHeight - bounds.bottom - 12;
    const above = bounds.top - 12;
    const up = below < 220 && above > below;
    menu.classList.toggle("up", up);
    const maxHeight = Math.max(120, Math.min(420, up ? above : below));
    menu.style.maxHeight = `${maxHeight}px`;
    const list = menu.querySelector(".list");
    if (list) {
      list.style.maxHeight = `${Math.max(100, maxHeight - 76)}px`;
    }
  }

  function showPanel(title, count) {
    if (!ui) {
      return null;
    }
    menu?.remove();
    menu = el("div", "menu");
    menu.setAttribute("role", "menu");
    menu.setAttribute("aria-label", "Media download options");
    const heading = el("div", "head");
    const titleEl = el("b", "", title);
    titleEl.title = title;
    heading.append(titleEl);
    if (count) {
      heading.append(el("span", "soft", count));
    }
    menu.append(heading);
    ui.append(menu);
    open = true;
    trigger?.setAttribute("aria-expanded", "true");
    fitMenu();
    return menu;
  }

  function showMessage(panel, text, busy = false, isError = false) {
    if (!panel) {
      return;
    }
    const heading = panel.querySelector(".head");
    const message = el("p", isError ? "say error" : "say", text);
    message.setAttribute("role", isError ? "alert" : "status");
    panel.replaceChildren(heading, message);
    if (busy) {
      panel.append(el("div", "load"));
    }
    fitMenu();
  }

  function closeMenu() {
    requestId += 1;
    menu?.remove();
    menu = null;
    open = false;
    trigger?.setAttribute("aria-expanded", "false");
  }

  function cleanName(value) {
    return (value || "video").replace(/^\(\d+\)\s*/, "").replace(/ - YouTube$/, "")
      .replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 100) || "video";
  }

  function prefetch(element) {
    const page = location.href;
    if (!settingsAuthorized || !settings?.prefetch ||
        prefetchedPages.has(page) || waitingPages.has(page) ||
        sourceChoices(element).length) {
      return;
    }

    const request = () => {
      if (page !== location.href || stopped || sourceChoices(element).length) {
        waitingPages.delete(page);
        return;
      }
      waitingPages.delete(page);
      prefetchedPages.add(page);
      browser.runtime.sendMessage({ type: "pelican-down:video", url: page }).catch(error => {
        console.error("Pelican Down Safari: media prefetch failed.", error);
      });
    };

    const after = Number(settings.prefetch_after) || 0;
    if (after <= 0) {
      request();
      return;
    }

    waitingPages.add(page);
    const onTime = () => {
      if (page !== location.href) {
        element.removeEventListener("timeupdate", onTime);
        waitingPages.delete(page);
      } else if (!element.paused && element.currentTime >= after) {
        element.removeEventListener("timeupdate", onTime);
        request();
      }
    };
    element.addEventListener("timeupdate", onTime);
    onTime();
  }

  function mediaSize(bytes) {
    if (!bytes) return "";
    if (bytes >= 1073741824) return `${(bytes / 1073741824).toFixed(2)} GB`;
    if (bytes >= 10485760) return `${Math.round(bytes / 1048576)} MB`;
    return `${(bytes / 1048576).toFixed(1)} MB`;
  }

  function quality(height) {
    if (height >= 4320) return "8K";
    if (height >= 2160) return "4K";
    if (height >= 1440) return "2K";
    if (height >= 720) return "HD";
    return "";
  }

  function normalizeChoices(choices) {
    return choices.map(choice => ({
      ...choice,
      h: Number(choice.h ?? choice.height) || 0,
      size: Number(choice.size) || 0,
      kind: String(choice.kind || "VIDEO").toUpperCase()
    }));
  }

  async function sendDownload(choice, title, panel) {
    const filename = choice.url.includes("#pelican-down=")
      ? ""
      : `${title}${choice.h ? ` ${choice.h}p` : ""}.${choice.kind.toLowerCase()}`;
    try {
      const response = await browser.runtime.sendMessage({
        type: "pelican-down:add",
        url: choice.url,
        referer: location.href,
        filename,
        ua: navigator.userAgent || ""
      });
      if (!response || !response.ok) {
        throw new Error((response && response.error) || "Could not send this media to Pelican Down.");
      }
      showMessage(panel, "Sent to Pelican Down. Confirm the download in the app.");
    } catch (error) {
      showMessage(panel, String(error), false, true);
    }
  }

  async function extractedChoices(element, panel, id) {
    showMessage(panel, "Checking Pelican Down and finding media formats…", true);
    const ready = await browser.runtime.sendMessage({ type: "pelican-down:wake" });
    if (!ready || !ready.ok || !ready.authorized) {
      throw new Error((ready && ready.error) || "Pelican Down is not available or authorized.");
    }

    let response;
    for (let attempt = 0; attempt < 140; attempt += 1) {
      if (stopped || id !== requestId || !element.isConnected) {
        return [];
      }
      response = await browser.runtime.sendMessage({
        type: "pelican-down:video",
        url: location.href
      });
      if (!response || !response.ok) {
        throw new Error((response && response.error) || "Pelican Down could not inspect this page.");
      }
      const result = response.result || {};
      if (!result.wait) {
        if (Array.isArray(result.rows) && result.rows.length) {
          return normalizeChoices(result.rows);
        }
        if (result.helper === false) {
          throw new Error("Install the video helper in Pelican Down to read this media.");
        }
        throw new Error(result.error || "No downloadable media formats were found.");
      }
      showMessage(panel, result.getting
        ? `Preparing the video helper: ${result.getting}`
        : "Finding media formats…", true);
      await new Promise(resolve => setTimeout(resolve, 700));
    }
    throw new Error("Pelican Down took too long to find media formats.");
  }

  function renderChoices(panel, choices, isAudio, title, element) {
    const heading = panel.querySelector(".head");
    const count = heading.querySelector(".soft");
    const countText = choices.length === 1 ? "1 version" : `${choices.length} versions`;
    if (count) {
      count.textContent = countText;
    } else {
      heading.append(el("span", "soft", countText));
    }

    const list = el("div", "list");
    const renderRow = choice => {
      const main = choice.note || (choice.h ? `${choice.h}p` : isAudio ? "Sound" : "Video");
      const tags = [choice.h && quality(choice.h), choice.only && "No sound"]
        .filter(Boolean)
        .map(tag => el("span", "tag", tag));
      const label = el("span", "q", el("b", "", main), ...tags);
      const row = makeButton("", "", () => sendDownload(choice, title, panel),
        icon(choice.kind === "TTML" ? "text" : "get"),
        label,
        el("span", "kind", choice.kind),
        el("span", "size", mediaSize(choice.size)));
      row.setAttribute("role", "menuitem");
      row.title = title;
      return row;
    };

    const films = choices.filter(choice => choice.kind !== "TTML");
    const subtitles = choices.filter(choice => choice.kind === "TTML");
    list.append(...films.map(renderRow));
    if (subtitles.length) {
      list.append(el("div", "group", "Subtitles"), ...subtitles.map(renderRow));
    }

    panel.replaceChildren(heading, list);
    if (choices.length > 1) {
      const all = makeButton("", "", async () => {
        try {
          const response = await browser.runtime.sendMessage({
            type: "pelican-down:add-all",
            links: choices.map(choice => choice.url),
            referer: location.href,
            ua: navigator.userAgent || ""
          });
          if (!response || !response.ok) {
            throw new Error((response && response.error) || "Could not send all media versions.");
          }
          showMessage(panel, "All versions sent to Pelican Down. Confirm them in the app.");
        } catch (error) {
          showMessage(panel, String(error), false, true);
        }
      }, icon("get"), "Download all");
      all.setAttribute("role", "menuitem");
      panel.append(el("div", "foot", all));
    }
    fitMenu();
  }

  async function openChoices(element) {
    const id = ++requestId;
    const isAudio = element.localName === "audio";
    const title = cleanName(document.title);
    const panel = showPanel(title);
    let choices = normalizeChoices(sourceChoices(element));
    if (!choices.length) {
      try {
        choices = await extractedChoices(element, panel, id);
      } catch (error) {
        if (id === requestId) {
          showMessage(panel, String(error), true);
        }
        return;
      }
    }
    if (id !== requestId || !choices.length) {
      if (id === requestId) {
        showMessage(panel, "No downloadable media formats were found.", false, true);
      }
      return;
    }
    renderChoices(panel, choices, isAudio, title, element);
  }

  function showHelp() {
    requestId += 1;
    const panel = showPanel(cleanName(document.title));
    showMessage(panel, "Select a version to download it. To hide this bar, open Pelican Down, Settings, General.");
  }

  function dismissPlayer(element) {
    dismissed.set(element, `${location.href}|${element.currentSrc || element.src || ""}`);
    requestId += 1;
    host?.remove();
    host = shadow = ui = trigger = menu = null;
    player = null;
    open = false;
  }

  function render(element, rect) {
    ensureUi();
    if (player !== element) {
      player = element;
      requestId += 1;
    } else {
      setPosition(rect);
      prefetch(element);
      return;
    }
    const isAudio = element.localName === "audio";
    const title = isAudio ? "Download this sound" : "Download this video";
    const bar = el("div", "bar");
    trigger = makeButton("go", "", () => {
      if (open) {
        closeMenu();
      } else {
        openChoices(element);
      }
    }, el("span", "tile", appLogo()), el("span", "", title));
    trigger.setAttribute("aria-label", title);
    trigger.setAttribute("aria-haspopup", "menu");
    trigger.setAttribute("aria-expanded", "false");
    bar.append(
      trigger,
      makeButton("small", "Help", showHelp, icon("help")),
      makeButton("small", "Close", () => dismissPlayer(element), icon("close"))
    );
    const dark = settings && typeof settings.dark === "boolean"
      ? settings.dark
      : matchMedia("(prefers-color-scheme: dark)").matches;
    ui = el("div", dark ? "ui dark" : "ui light", bar);
    ui.addEventListener("keydown", event => {
      if (event.key === "Escape" && open) {
        event.preventDefault();
        closeMenu();
        trigger?.focus();
      }
    });
    shadow.replaceChildren(style, ui);
    setPosition(rect);
    prefetch(element);
  }

  function scan() {
    if (stopped) {
      return;
    }
    if (host && !host.isConnected) {
      host = shadow = ui = trigger = menu = null;
      player = null;
      open = false;
    }
    if (!settingsChecked) {
      return;
    }
    if (settings && (
      !settings.panels ||
      skippedSite(location.hostname, settings.skip) ||
      skippedSite(location.hostname, settings.panel_skip)
    )) {
      host?.remove();
      host = null;
      shadow = null;
      player = null;
      return;
    }
    let selected = null;
    let area = 0;
    for (const element of document.querySelectorAll("video, audio[controls]")) {
      const rect = visible(element);
      if (!rect || (!element.controls && !element.currentSrc && !element.src)) {
        continue;
      }
      const size = rect.width * rect.height;
      if (size > area) {
        selected = { element, rect };
        area = size;
      }
    }
    if (!selected) {
      host?.remove();
      host = null;
      shadow = null;
      player = null;
      return;
    }
    const key = `${location.href}|${selected.element.currentSrc || selected.element.src || ""}`;
    if (dismissed.get(selected.element) === key) {
      host?.remove();
      host = shadow = ui = trigger = menu = null;
      player = null;
      open = false;
      return;
    }
    render(selected.element, selected.rect);
  }

  function scheduleScan() {
    clearTimeout(scanTimeout);
    scanTimeout = setTimeout(scan, 250);
  }

  const observer = new MutationObserver(scheduleScan);
  observer.observe(document.documentElement, {
    childList: true,
    subtree: true
  });
  for (const event of ["loadedmetadata", "play", "playing", "emptied", "resize"]) {
    document.addEventListener(event, scheduleScan, true);
  }
  addEventListener("scroll", scheduleScan, { passive: true, capture: true });
  addEventListener("resize", scheduleScan, { passive: true });
  addEventListener("pointerdown", event => {
    if (open && host && !event.composedPath().includes(host)) {
      closeMenu();
    }
  }, { capture: true });
  intervalId = setInterval(scan, 1200);
  browser.runtime.sendMessage({ type: "pelican-down:settings" }).then(response => {
    settings = response && response.app ? response.app : null;
    settingsAuthorized = !!(response && response.ok && response.authorized);
    settingsChecked = true;
    scheduleScan();
  }).catch(error => {
    console.error("Pelican Down Safari: could not read panel settings.", error);
    settingsChecked = true;
    scheduleScan();
  });
  scheduleScan();
})();
