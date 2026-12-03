(async () => {
  const $ = i => document.getElementById(i);
  const app = await chrome.runtime.sendMessage({ cmd: "ping" });
  $("s").textContent = app ? "Connected to the program." : "The program isn't running.";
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
      $("s").textContent = ok ? "Sent to the program." : "The program isn't running.";
    };
    $("m").append(b);
  }
})();
