importScripts("safari-media.js");

const NATIVE_APP_ID = "com.example.pelicandown.safariprobe";
const MENU_ID = "pelican-down";
let waking = null;

async function sendNative(payload) {
  try {
    return await browser.runtime.sendNativeMessage(NATIVE_APP_ID, payload);
  } catch (error) {
    return { ok: false, error: String(error) };
  }
}

function wake() {
  if (!waking) waking = sendNative({ command: "wake" }).finally(() => { waking = null; });
  return waking;
}

async function withPelicanDown(payload) {
  const ready = await wake();
  if (!ready || !ready.ok || !ready.authorized) {
    return {
      ok: false,
      error: (ready && ready.error) || "Pelican Down is not available or authorized."
    };
  }
  if (payload.command === "add" && /^https?:/i.test(payload.url || "")) {
    try {
      const cookies = await browser.cookies.getAll({ url: payload.url });
      payload = { ...payload, cookies: cookies.map(cookie => `${cookie.name}=${cookie.value}`).join("; ") };
    } catch {
      // Public links still work when Safari cannot expose this site's cookies.
    }
  }
  return sendNative(payload);
}

async function applyMenuSettings(response) {
  await browser.contextMenus.update(MENU_ID, {
    visible: !response?.app || !!response.app.menu
  }).catch(() => {});
}

async function updateMenu() {
  await applyMenuSettings(await sendNative({ command: "ping" }));
}

async function injectOpenTabs() {
  const tabs = await browser.tabs.query({ url: ["http://*/*", "https://*/*"] });
  await Promise.allSettled(tabs.filter(tab => !tab.discarded).map(tab =>
    browser.scripting.executeScript({ target: { tabId: tab.id, allFrames: true }, files: ["safari-content.js"] })));
}

browser.runtime.onInstalled.addListener(async () => {
  try {
    await browser.contextMenus.removeAll();
    browser.contextMenus.create({
      id: MENU_ID,
      title: "Download with Pelican Down",
      contexts: ["page", "frame", "link", "image", "video", "audio", "selection"],
      documentUrlPatterns: ["http://*/*", "https://*/*"]
    });
    await updateMenu();
    await injectOpenTabs();
  } catch (error) {
    console.error("Pelican Down Safari: failed to create context-menu items.", error);
  }
});
browser.tabs.onActivated.addListener(updateMenu);
browser.runtime.onStartup.addListener(() => { injectOpenTabs().catch(() => {}); });

browser.runtime.onMessage.addListener((message, sender) => {
  if (!message || typeof message.type !== "string") {
    return undefined;
  }
  if (message.type === "pelican-down:publish-media") {
    return safariMedia.publish(message, sender).then(() => true);
  }
  if (message.type === "pelican-down:media") {
    return safariMedia.list(sender?.tab?.id ?? message.tab);
  }

  if (message.type === "pelican-down:video") {
    return sendNative({ command: "video", url: message.url });
  }
  if (message.type === "pelican-down:add") {
    return withPelicanDown({
      command: "add",
      url: message.url,
      referer: message.referer || "",
      filename: message.filename || "",
      ua: message.ua || ""
    });
  }
  if (message.type === "pelican-down:add-all") {
    return withPelicanDown({
      command: "add",
      url: "",
      links: Array.isArray(message.links) ? message.links.slice(0, 2000) : [],
      referer: message.referer || "",
      ua: message.ua || ""
    });
  }
  if (message.type === "pelican-down:wake") {
    return wake();
  }
  if (message.type === "pelican-down:settings") {
    return sendNative({ command: "ping" }).then(async response => {
      await applyMenuSettings(response);
      return response;
    });
  }
  return undefined;
});
browser.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== MENU_ID) return;
  const referer = info.frameUrl || info.pageUrl || tab?.url || "";
  const url = [info.srcUrl, info.linkUrl].find(value => /^(https?|ftp):/i.test(value || "")) || "";

  try {
    const links = url ? [] : await browser.tabs.sendMessage(tab.id, {
      type: "pelican-down:get-links",
      selection: !!info.selectionText
    }, { frameId: info.frameId || 0 });
    if (!url && (!Array.isArray(links) || !links.length)) {
      throw new Error("No links found. Select links or right-click a download link.");
    }
    const response = await withPelicanDown({
      command: "add",
      url,
      links: links.slice(0, 2000),
      referer,
      ua: navigator.userAgent || ""
    });
    if (!response || !response.ok) {
      throw new Error(response?.error || "Could not send this download to Pelican Down.");
    }
  } catch (error) {
    console.error("Pelican Down Safari: context-menu submission failed.", error);
    if (tab?.id != null) {
      await browser.tabs.sendMessage(tab.id, {
        type: "pelican-down:notice",
        text: String(error)
      }, { frameId: info.frameId || 0 }).catch(() => {});
    }
  }
});
