(async () => {
  const $ = i => document.getElementById(i);
  const ask = m => chrome.runtime.sendMessage(m);
  const theme = d => document.documentElement.classList.toggle("dark", d ?? matchMedia("(prefers-color-scheme: dark)").matches);
  const say = (text, cls) => { $("s").textContent = text; $("s").className = cls || ""; };
  theme((await chrome.storage.local.get("app")).app?.dark);
  const [app, other, st, [tab]] = await Promise.all([ask({ cmd: "ping" }), ask({ cmd: "rival" }), chrome.storage.local.get("paused"), chrome.tabs.query({ active: true, currentWindow: true })]);
  if (app) theme(app.dark);
  if (app) say("Connected", "on"); else say("Pelican Down is closed", "off");
  $("w").hidden = !!app;
  $("w").onclick = async () => {
    say("Starting...");
    const j = await ask({ cmd: "wake" });
    if (j) say("Connected", "on"); else say("Pelican Down did not start. Open Pelican Down. Then try again.", "off");
    $("w").hidden = !!j;
  };
  if (other) {
    const box = $("r"), [text, off] = box.children;
    box.hidden = false;
    text.textContent = other.name + " is on. It can take the same downloads.";
    off.onclick = async () => {
      try { await chrome.management.setEnabled(other.id, false); box.hidden = true; }
      catch { text.textContent = "The browser refused. Set " + other.name + " to off on the extensions page."; }
    };
  }
  $("p").checked = !!st.paused;
  $("ph").hidden = !st.paused;
  $("p").onchange = () => {
    $("ph").hidden = !$("p").checked;
    chrome.storage.local.set({ paused: $("p").checked });
  };
  const list = tab ? await ask({ cmd: "media", tab: tab.id }) : [];
  if (!list || !list.length) return;
  const icon = document.getElementById("get");
  const part = (tag, text, cls = "") => { const e = document.createElement(tag); e.textContent = text; e.className = cls; return e; };
  $("m").replaceChildren(...list.map(x => {
    const b = document.createElement("button");
    const g = icon.cloneNode(true);
    g.removeAttribute("id");
    g.hidden = false;
    b.append(g, part("b", x.h ? x.h + "p" : x.kind + " file"));
    if (x.only) b.append(part("span", "No sound", "tag"));
    if (x.h) b.append(part("i", x.kind));
    if (x.size) b.append(part("i", (x.size / 1048576).toFixed(1) + " MB"));
    b.title = x.url;
    b.onclick = async () => {
      const ok = await ask({ cmd: "send", url: x.url, page: tab.url });
      if (ok) say("Added to Pelican Down", "on"); else say("Pelican Down did not start.", "off");
    };
    return b;
  }));
})();