const NATIVE_APP_ID = "com.example.pelicandown.safariprobe";
const PAGE_MENU_ID = "pelican-down-page";
const LINK_MENU_ID = "pelican-down-link";

async function sendNative(payload) {
  try {
    return await browser.runtime.sendNativeMessage(NATIVE_APP_ID, payload);
  } catch (error) {
    return { ok: false, error: String(error) };
  }
}

async function withPelicanDown(payload) {
  const ready = await sendNative({ command: "wake" });
  if (!ready || !ready.ok || !ready.authorized) {
    return {
      ok: false,
      error: (ready && ready.error) || "Pelican Down is not available or authorized."
    };
  }
  return sendNative(payload);
}

browser.runtime.onInstalled.addListener(() => {
  browser.contextMenus.removeAll().then(() => {
    browser.contextMenus.create({
      id: PAGE_MENU_ID,
      title: "Send Page to Pelican Down",
      contexts: ["page"]
    });
    browser.contextMenus.create({
      id: LINK_MENU_ID,
      title: "Download Link with Pelican Down",
      contexts: ["link"]
    });
  }).catch(error => {
    console.error("Pelican Down Safari: failed to create context-menu items.", error);
  });
});

browser.runtime.onMessage.addListener(message => {
  if (!message || typeof message.type !== "string") {
    return undefined;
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
    return sendNative({ command: "wake" });
  }
  if (message.type === "pelican-down:settings") {
    return sendNative({ command: "ping" });
  }
  return undefined;
});

browser.contextMenus.onClicked.addListener(async (info, tab) => {
  const isLink = info.menuItemId === LINK_MENU_ID;
  const url = isLink
    ? info.linkUrl
    : (info.pageUrl || (tab && tab.url) || "");
  if (!url || !/^(https?|ftp):/i.test(url)) {
    return;
  }

  try {
    const response = await withPelicanDown({
      command: "add",
      url,
      referer: info.pageUrl || (tab && tab.url) || "",
      ua: navigator.userAgent || ""
    });
    if (!response || !response.ok) {
      console.error(
        "Pelican Down Safari: context-menu submission failed.",
        response && response.error ? response.error : response
      );
    }
  } catch (error) {
    console.error("Pelican Down Safari: native messaging failed.", error);
  }
});
