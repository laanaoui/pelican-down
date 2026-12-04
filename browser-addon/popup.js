(async () => {
  const $ = i => document.getElementById(i);
  const app = await chrome.runtime.sendMessage({ cmd: "ping" });
  $("s").textContent = app ? "Connected to the program." : "The program isn't running.";
  if (!app) {
    $("w").hidden = false;
    $("w").onclick = async () => {
      $("s").textContent = "Starting...";
      const j = await chrome.runtime.sendMessage({ cmd: "wake" });
      $("s").textContent = j ? "Connected to the program." : "Couldn't start it. Open the program once yourself, then try again.";
      $("w").hidden = !!j;
    };
  }
  const other = await chrome.runtime.sendMessage({ cmd: "rival" });
  if (other) {
    $("r").hidden = false;
    $("r").firstChild.textContent = other.name + " is also on and may take the same downloads.";
    $("r").lastChild.onclick = async () => {
      try { await chrome.management.setEnabled(other.id, false); $("r").hidden = true; }
      catch { $("r").firstChild.textContent = "Chrome didn't allow it. Switch " + other.name + " off on the extensions page."; }
    };
  }
  const st = await chrome.storage.local.get("paused");
  $("p").checked = !!st.paused;
  $("p").onchange = () => chrome.storage.local.set({ paused: $("p").checked });
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const list = tab ? await chrome.runtime.sendMessage({ cmd: "media", tab: tab.id }) : [];
  if (!list.length) $("m").textContent = "None found yet.";
  for (const x of list) {
    const b = document.createElement("button");
    b.textContent = x.kind + " file" + (x.h ? ", " + x.h + "p" : "") + (x.size ? ", " + (x.size / 1048576).toFixed(1) + " MB" : "") + (x.only ? " (no sound)" : "");
    b.title = x.url;
    b.onclick = async () => {
      const ok = await chrome.runtime.sendMessage({ cmd: "send", url: x.url, page: tab.url });
      $("s").textContent = ok ? "Sent to the program." : "The program couldn't be started.";
    };
    $("m").append(b);
  }
})();
