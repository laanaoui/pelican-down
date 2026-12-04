(async () => {
  const $ = i => document.getElementById(i);
  const ask = m => chrome.runtime.sendMessage(m);
  const theme = d => document.documentElement.classList.toggle("dark", d ?? matchMedia("(prefers-color-scheme: dark)").matches);
  const say = (text, cls) => { $("s").textContent = text; $("s").className = cls || ""; };
  theme((await chrome.storage.local.get("app")).app?.dark);
  const [app, other, st, [tab]] = await Promise.all([ask({ cmd: "ping" }), ask({ cmd: "rival" }), chrome.storage.local.get("paused"), chrome.tabs.query({ active: true, currentWindow: true })]);
  if (app) theme(app.dark);
  if (app) say("Connected to the program", "on"); else say("The program isn't running", "off");
  $("w").hidden = !!app;
  $("w").onclick = async () => {
    say("Starting...");
    const j = await ask({ cmd: "wake" });
    if (j) say("Connected to the program", "on"); else say("Couldn't start it. Open the program once yourself, then try again.", "off");
    $("w").hidden = !!j;
  };
  if (other) {
    const box = $("r"), [text, off] = box.children;
    box.hidden = false;
    text.textContent = other.name + " is also on and may take the same downloads.";
    off.onclick = async () => {
      try { await chrome.management.setEnabled(other.id, false); box.hidden = true; }
      catch { text.textContent = "Chrome didn't allow it. Switch " + other.name + " off on the extensions page."; }
    };
  }
  $("p").checked = !!st.paused;
  $("p").onchange = () => chrome.storage.local.set({ paused: $("p").checked });
  const list = tab ? await ask({ cmd: "media", tab: tab.id }) : [];
  if (!list || !list.length) return;
  const icon = document.querySelector("header svg");
  const part = (tag, text, cls = "") => { const e = document.createElement(tag); e.textContent = text; e.className = cls; return e; };
  $("m").replaceChildren(...list.map(x => {
    const b = document.createElement("button");
    b.append(icon.cloneNode(true), part("b", x.h ? x.h + "p" : x.kind + " file"));
    if (x.only) b.append(part("span", "No sound", "tag"));
    if (x.h) b.append(part("i", x.kind));
    if (x.size) b.append(part("i", (x.size / 1048576).toFixed(1) + " MB"));
    b.title = x.url;
    b.onclick = async () => {
      const ok = await ask({ cmd: "send", url: x.url, page: tab.url });
      if (ok) say("Sent to the program", "on"); else say("The program couldn't be started.", "off");
    };
    return b;
  }));
})();