// Shows a small "Download this video" button over playing videos.
let box;
function hide() { if (box) { box.remove(); box = null; } }
addEventListener("click", e => {
  const name = e.altKey ? "Alt" : e.ctrlKey ? "Ctrl" : e.shiftKey ? "Shift" : "";
  if (name && e.isTrusted) chrome.runtime.sendMessage({ cmd: "key", name });
}, true);
chrome.runtime.onMessage.addListener((m, s, done) => {
  if (m.cmd === "links") done([...new Set([...document.links].map(a => a.href).filter(h => /^(https?|ftp):/.test(h)))].slice(0, 2000));
});
async function show(v) {
  const app = await chrome.runtime.sendMessage({ cmd: "ping" });
  if (!app || !app.panels) return;
  const list = await chrome.runtime.sendMessage({ cmd: "media" });
  const own = v.currentSrc && /^https?:/.test(v.currentSrc) ? [{ url: v.currentSrc, type: "video", size: 0 }] : [];
  const all = own.concat((list || []).filter(x => !own.some(o => o.url === x.url)));
  if (!all.length) return;
  hide();
  const r = v.getBoundingClientRect();
  if (r.width < 160 || r.height < 90) return;
  box = document.createElement("div");
  box.style.cssText = `position:fixed;z-index:2147483647;left:${Math.max(4, r.right - 190)}px;top:${Math.max(4, r.top + 4)}px;font:13px sans-serif`;
  const root = box.attachShadow({ mode: "closed" });
  const add = (text, act) => {
    const b = document.createElement("button");
    b.textContent = text;
    b.style.cssText = "display:block;width:184px;padding:6px;border:1px solid #0b6f86;background:#fff;color:#0b4f60;cursor:pointer;text-align:left";
    b.onclick = e => { if (e.isTrusted) act(); };
    root.append(b);
    return b;
  };
  let open = [];
  add("▼ Download this video", () => {
    if (open.length) { open.forEach(b => b.remove()); open = []; return; }
    if (all.length === 1) { chrome.runtime.sendMessage({ cmd: "send", url: all[0].url }); hide(); return; }
    open = all.slice(0, 8).map((m, i) => add(`${i + 1}. ${m.type}${m.size ? " " + (m.size / 1048576).toFixed(1) + " MB" : ""}`, () => {
      chrome.runtime.sendMessage({ cmd: "send", url: m.url }); hide();
    }));
  });
  add("Close", hide);
  document.documentElement.append(box);
}
document.addEventListener("play", e => { if (e.target instanceof HTMLVideoElement) setTimeout(() => show(e.target), 1500); }, true);
addEventListener("scroll", hide, { passive: true });
