(() => {
  const previous = globalThis.pelicanDownSafariMedia;
  if (previous && typeof previous.stop === "function") {
    previous.stop();
  }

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
  let intervalId = 0;
  let scanTimeout = 0;
  let requestId = 0;
  let stopped = false;
  let settings = null;
  let settingsChecked = false;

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
    :host { all: initial; position: fixed; z-index: 2147483647; }
    * { box-sizing: border-box; }
    .wrap { display: flex; flex-direction: column; align-items: flex-end; color: #181a1f; font: 13px/1.35 -apple-system, BlinkMacSystemFont, sans-serif; }
    .trigger, .choice, .close {
      border: 1px solid #d8dce3; background: #fff; color: inherit;
      font: inherit; cursor: pointer; box-shadow: 0 3px 12px #0003;
    }
    .trigger { display: flex; align-items: center; gap: 8px; padding: 8px 11px; border-radius: 8px; white-space: nowrap; }
    .trigger:hover, .choice:hover, .close:hover { background: #edf2fa; }
    .panel { width: min(320px, calc(100vw - 16px)); margin-top: 5px; border: 1px solid #d8dce3; border-radius: 8px; background: #fff; box-shadow: 0 5px 20px #0004; overflow: hidden; }
    .heading { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 9px 10px; border-bottom: 1px solid #e3e5e9; }
    .title { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
    .close { width: 26px; height: 26px; border-radius: 5px; box-shadow: none; }
    .choices { max-height: min(300px, 55vh); overflow: auto; padding: 4px; }
    .choice { display: flex; align-items: center; justify-content: space-between; width: 100%; gap: 8px; margin: 2px 0; padding: 8px; border-radius: 5px; text-align: left; box-shadow: none; }
    .detail { color: #626875; font-size: 11px; white-space: nowrap; }
    .message { margin: 0; padding: 12px; color: #515967; }
    .error { color: #a32118; }
    @media (prefers-color-scheme: dark) {
      .wrap { color: #edf0f5; }
      .trigger, .choice, .close, .panel { border-color: #3a3f49; background: #22252c; color: #edf0f5; }
      .trigger:hover, .choice:hover, .close:hover { background: #303642; }
      .heading { border-color: #3a3f49; }
      .detail, .message { color: #aab2c0; }
      .error { color: #ff887f; }
    }
    @media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation: none !important; transition: none !important; } }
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
        return [{ url: url.href, kind, height: audio ? 0 : element.videoHeight || 0 }];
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
            h: choice.height,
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
    const left = Math.max(4, Math.min(innerWidth - 220, rect.right - 190));
    const top = rect.top > 55 ? rect.top + 6 : Math.min(innerHeight - 48, rect.bottom - 48);
    host.style.setProperty("left", `${left}px`, "important");
    host.style.setProperty("top", `${Math.max(4, top)}px`, "important");
  }

  function showMessage(panel, text, isError = false) {
    const message = document.createElement("p");
    message.className = isError ? "message error" : "message";
    message.setAttribute("role", isError ? "alert" : "status");
    message.textContent = text;
    panel.replaceChildren(message);
  }

  function showPanel(title) {
    const wrap = shadow.querySelector(".wrap");
    let panel = wrap.querySelector(".panel");
    if (!panel) {
      panel = document.createElement("section");
      panel.className = "panel";
      panel.setAttribute("aria-label", "Media download options");
      wrap.append(panel);
    }
    const heading = document.createElement("div");
    heading.className = "heading";
    const titleEl = document.createElement("span");
    titleEl.className = "title";
    titleEl.textContent = title;
    const close = document.createElement("button");
    close.className = "close";
    close.type = "button";
    close.textContent = "×";
    close.setAttribute("aria-label", "Close media options");
    close.addEventListener("click", () => panel.remove());
    heading.append(titleEl, close);
    panel.replaceChildren(heading);
    return panel;
  }

  function cleanName(value) {
    return (value || "media").replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 100) || "media";
  }

  async function sendDownload(choice, button) {
    button.disabled = true;
    button.textContent = "Sending…";
    const filename = choice.url.includes("#pelican-down=")
      ? ""
      : `${cleanName(document.title)}${choice.height ? ` ${choice.height}p` : ""}.${choice.kind.toLowerCase()}`;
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
      const panel = shadow.querySelector(".panel");
      if (panel) {
        showMessage(panel, "Sent to Pelican Down. Confirm the download in the app.");
      }
    } catch (error) {
      button.disabled = false;
      button.textContent = "Try again";
      const panel = shadow.querySelector(".panel");
      if (panel) {
        showMessage(panel, String(error), true);
      }
    }
  }

  async function extractedChoices(element, panel, id) {
    showMessage(panel, "Checking Pelican Down and finding media formats…");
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
          return result.rows;
        }
        if (result.helper === false) {
          throw new Error("Install the video helper in Pelican Down to read this media.");
        }
        throw new Error(result.error || "No downloadable media formats were found.");
      }
      showMessage(panel, result.getting
        ? `Preparing the video helper: ${result.getting}`
        : "Finding media formats…");
      await new Promise(resolve => setTimeout(resolve, 700));
    }
    throw new Error("Pelican Down took too long to find media formats.");
  }

  async function openChoices(element) {
    const id = ++requestId;
    const isAudio = element.localName === "audio";
    const panel = showPanel(cleanName(document.title));
    let choices = sourceChoices(element);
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
      return;
    }
    const list = document.createElement("div");
    list.className = "choices";
    for (const choice of choices) {
      const row = document.createElement("button");
      row.className = "choice";
      row.type = "button";
      const label = document.createElement("span");
      label.textContent = choice.note || (choice.height
        ? `${choice.height}p`
        : isAudio ? "Audio" : choice.kind);
      const detail = document.createElement("span");
      detail.className = "detail";
      detail.textContent = choice.kind || "";
      row.append(label, detail);
      row.addEventListener("click", () => sendDownload(choice, row));
      list.append(row);
    }
    panel.append(list);
  }

  function render(element, rect) {
    ensureUi();
    if (player !== element) {
      player = element;
      requestId += 1;
    } else {
      setPosition(rect);
      return;
    }
    const wrap = document.createElement("div");
    wrap.className = "wrap";
    const trigger = document.createElement("button");
    trigger.className = "trigger";
    trigger.type = "button";
    const isAudio = element.localName === "audio";
    trigger.textContent = isAudio ? "Download this sound" : "Download this video";
    trigger.setAttribute("aria-label", trigger.textContent);
    trigger.addEventListener("click", () => openChoices(element));
    wrap.append(trigger);
    shadow.replaceChildren(style, wrap);
    setPosition(rect);
  }

  function scan() {
    if (stopped) {
      return;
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
  intervalId = setInterval(scan, 1200);
  browser.runtime.sendMessage({ type: "pelican-down:settings" }).then(response => {
    settings = response && response.app ? response.app : null;
    settingsChecked = true;
    scheduleScan();
  }).catch(error => {
    console.error("Pelican Down Safari: could not read panel settings.", error);
    settingsChecked = true;
    scheduleScan();
  });
  scheduleScan();
})();
