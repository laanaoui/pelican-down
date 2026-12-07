const NATIVE_APP_ID = "com.example.pelicandown.safariprobe";
const PAGE_MENU_ID = "pelican-down-page";
const LINK_MENU_ID = "pelican-down-link";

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

browser.contextMenus.onClicked.addListener(async (info, tab) => {
  const isLink = info.menuItemId === LINK_MENU_ID;
  const url = isLink
    ? info.linkUrl
    : (info.pageUrl || (tab && tab.url) || "");
  if (!url || !/^(https?|ftp):/i.test(url)) {
    return;
  }

  try {
    const response = await browser.runtime.sendNativeMessage(NATIVE_APP_ID, {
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
