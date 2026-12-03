const APP = "http://127.0.0.1:41777";
let keys = { name: "", at: 0 };
const media = new Map(); // tab id -> [{url, type, size}]

async function ping() {
  try {
    const r = await fetch(APP + "/ping", { signal: AbortSignal.timeout(1500) });
    const j = await r.json();
    return j.app === "pdm-ok" ? j : null;
  } catch { return null; }
}
async function send(url, referer, filename) {
  let cookies = "";
  try { cookies = (await chrome.cookies.getAll({ url })).map(c => c.name + "=" + c.value).join("; "); } catch {}
  try {
    const r = await fetch(APP + "/add", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url, referer: referer || "", filename: filename || "", cookies, ua: navigator.userAgent })
    });
    return r.ok;
  } catch { return false; }
}
const fileName = p => (p || "").split(/[\\/]/).pop();
const extOf = s => { try { const p = new URL(s).pathname; const i = p.lastIndexOf("."); return i < 0 ? "" : p.slice(i + 1).toLowerCase(); } catch { return ""; } };
const onSite = (host, list) => list.split(/\s+/).filter(Boolean).some(x => { x = x.replace(/^\*\./, ""); return host === x || host.endsWith("." + x); });

chrome.downloads.onCreated.addListener(async d => {
  if (d.state !== "in_progress") return;
  const url = d.finalUrl || d.url;
  if (!/^https?:/.test(url) || d.incognito) return;
  const { paused } = await chrome.storage.local.get("paused");
  if (paused) return;
  const app = await ping();
  if (!app || !app.capture) return;
  const key = Date.now() - keys.at < 4000 ? keys.name : "";
  if (key && key === app.prevent) return;
  const force = key && key === app.force;
  if (!force && onSite(new URL(url).hostname, app.skip || "")) return;
  const name = fileName(d.filename);
  const ext = name.includes(".") ? name.split(".").pop().toLowerCase() : extOf(url);
  if (!force && !app.exts.split(/\s+/).includes(ext)) return;
  // the browser's copy is only cancelled once the program has accepted the link
  if (await send(url, d.referrer, name)) {
    try { await chrome.downloads.cancel(d.id); } catch {}
    try { await chrome.downloads.erase({ id: d.id }); } catch {}
  }
});

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({ id: "one", title: "Download with Parallel Download Manager", contexts: ["link", "image", "video", "audio"] });
  chrome.contextMenus.create({ id: "all", title: "Download all links with Parallel Download Manager", contexts: ["page", "selection", "link"] });
});
chrome.contextMenus.onClicked.addListener(async (i, t) => {
  if (i.menuItemId === "all") {
    const links = await chrome.tabs.sendMessage(t.id, { cmd: "links" }, { frameId: 0 });
    await fetch(APP + "/add", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ links }) }).catch(() => {});
    return;
  }
  send(i.srcUrl || i.linkUrl, i.pageUrl || (t && t.url));
});
async function menus() {
  const a = await ping();
  if (a) for (const id of ["one", "all"]) chrome.contextMenus.update(id, { visible: !!a.menu }).catch(() => {});
}
chrome.tabs.onActivated.addListener(menus);

chrome.webRequest.onHeadersReceived.addListener(d => {
  if (d.tabId < 0) return;
  const h = n => ((d.responseHeaders || []).find(x => x.name.toLowerCase() === n) || {}).value || "";
  const type = h("content-type").toLowerCase();
  const list = /mpegurl/.test(type) || /\.m3u8(\?|$)/.test(d.url);
  const range = h("content-range").split("/")[1];
  const size = Number(range || h("content-length")) || 0;
  const direct = /^(video|audio)\//.test(type) && !/mp2t|iso\.segment/.test(type) && !/\.(ts|m4s)(\?|$)/.test(d.url) && size > 200000;
  if (!list && !direct) return;
  const a = media.get(d.tabId) || [];
  if (!a.some(x => x.url === d.url)) { a.unshift({ url: d.url, type: list ? "stream" : type.split(";")[0], size }); media.set(d.tabId, a.slice(0, 20)); }
}, { urls: ["http://*/*", "https://*/*"], types: ["media", "xmlhttprequest", "other"] }, ["responseHeaders"]);
chrome.tabs.onUpdated.addListener((id, c) => { if (c.status === "loading" && c.url) media.delete(id); });
chrome.tabs.onRemoved.addListener(id => media.delete(id));

chrome.runtime.onMessage.addListener((m, s, done) => {
  (async () => {
    const tab = m.tab || (s.tab && s.tab.id);
    if (m.cmd === "key") { keys = { name: m.name, at: Date.now() }; done(true); }
    else if (m.cmd === "media") done(media.get(tab) || []);
    else if (m.cmd === "ping") done(await ping());
    else if (m.cmd === "send") done(await send(m.url, m.page || (s.tab && s.tab.url), ""));
  })();
  return true;
});
