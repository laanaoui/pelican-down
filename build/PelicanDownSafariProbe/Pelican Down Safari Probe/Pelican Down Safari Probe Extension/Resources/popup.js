const NATIVE_APP_ID = "com.example.pelicandown.safariprobe";

const statusEl = document.getElementById("s");
const startButton = document.getElementById("w");
const noticeBox = document.getElementById("r");
const mediaBox = document.getElementById("m");
const tokenBox = document.getElementById("token-box");
const tokenInput = document.getElementById("token-input");
const saveTokenButton = document.getElementById("save-token-btn");
const downloadIcon = document.getElementById("get");

let activeTab = null;

function theme(dark) {
  const useDark = typeof dark === "boolean"
    ? dark
    : matchMedia("(prefers-color-scheme: dark)").matches;
  document.documentElement.classList.toggle("dark", useDark);
}

function setStatus(text, kind = "") {
  statusEl.textContent = text;
  statusEl.className = kind;
}

function setNotice(text, kind = "") {
  noticeBox.replaceChildren();
  if (!text) {
    noticeBox.hidden = true;
    return;
  }
  const paragraph = document.createElement("p");
  paragraph.textContent = text;
  if (kind) paragraph.className = kind;
  noticeBox.append(paragraph);
  noticeBox.hidden = false;
}

function tokenRequired(response) {
  return response && (
    ["sandbox_denied", "missing", "invalid"].includes(response.tokenStatus) ||
    ["sandbox_token_denied", "token_missing", "token_invalid", "unauthorized"].includes(response.code)
  );
}

async function sendNative(payload) {
  return browser.runtime.sendNativeMessage(NATIVE_APP_ID, payload);
}

function updateConnection(response) {
  const connected = !!(response && response.ok && response.authorized);
  const running = !!(response && response.running);
  startButton.hidden = connected || running;
  tokenBox.hidden = !tokenRequired(response);

  if (response && response.app && typeof response.app.dark === "boolean") {
    theme(response.app.dark);
  }

  if (connected) {
    setStatus("Connected", "on");
    setNotice("");
  } else if (running) {
    setStatus("Not authorized", "off");
    setNotice(response.error || "Pelican Down could not authorize this Safari extension.");
  } else {
    setStatus("Pelican Down is closed", "off");
    const showError = response && response.error && response.code !== "app_closed";
    setNotice(showError ? response.error : "");
  }
}

async function refreshConnection() {
  setStatus("Checking...");
  try {
    const response = await sendNative({ command: "ping" });
    updateConnection(response);
    return response;
  } catch (error) {
    startButton.hidden = false;
    setStatus("Native connection error", "off");
    setNotice(String(error));
    console.error("Pelican Down Safari popup: connection check failed.", error);
    return null;
  }
}

function formatSize(bytes) {
  if (!bytes) return "";
  return bytes >= 10 * 1048576
    ? `${Math.round(bytes / 1048576)} MB`
    : `${(bytes / 1048576).toFixed(1)} MB`;
}

function mediaButton(item) {
  const button = document.createElement("button");
  const icon = downloadIcon.cloneNode(true);
  icon.removeAttribute("id");
  icon.hidden = false;
  const label = document.createElement("b");
  label.textContent = item.h ? `${item.h}p` : `${item.kind || "Media"} file`;
  button.append(icon, label);

  if (item.only) {
    const tag = document.createElement("span");
    tag.className = "tag";
    tag.textContent = "No sound";
    button.append(tag);
  }
  if (item.h) {
    const type = document.createElement("i");
    type.textContent = item.kind || "";
    button.append(type);
  }
  const sizeText = formatSize(item.size);
  if (sizeText) {
    const size = document.createElement("i");
    size.textContent = sizeText;
    button.append(size);
  }
  button.title = item.url;
  button.addEventListener("click", () => submitMedia(item, button));
  return button;
}

async function loadMedia() {
  try {
    const [tab] = await browser.tabs.query({ active: true, currentWindow: true });
    activeTab = tab || null;
    if (!activeTab || !/^(https?|ftp):/i.test(activeTab.url || "")) {
      return;
    }

    const items = await browser.tabs.sendMessage(activeTab.id, {
      type: "pelican-down:get-media"
    });
    if (Array.isArray(items) && items.length) {
      mediaBox.replaceChildren(...items.slice(0, 20).map(mediaButton));
    }
  } catch (error) {
    console.error("Pelican Down Safari popup: could not read media from this page.", error);
  }
}

async function submitMedia(item, button) {
  button.disabled = true;
  try {
    const response = await browser.runtime.sendMessage({
      type: "pelican-down:add",
      url: item.url,
      referer: (activeTab && activeTab.url) || "",
      filename: "",
      ua: navigator.userAgent || ""
    });
    if (!response || !response.ok) {
      throw new Error((response && response.error) || "Pelican Down did not accept this media.");
    }
    setStatus("Added to Pelican Down", "on");
    setNotice("");
  } catch (error) {
    button.disabled = false;
    setStatus("Could not add media", "off");
    setNotice(String(error));
  }
}

startButton.addEventListener("click", async () => {
  startButton.disabled = true;
  setStatus("Starting...");
  setNotice("");
  try {
    const response = await sendNative({ command: "wake" });
    updateConnection(response);
    if (!response || !response.ok || !response.authorized) {
      setNotice((response && response.error) || "Pelican Down did not start.");
    }
  } catch (error) {
    setStatus("Could not start Pelican Down", "off");
    setNotice(String(error));
  } finally {
    startButton.disabled = false;
  }
});

saveTokenButton.addEventListener("click", async () => {
  const token = tokenInput.value.trim();
  if (!token) {
    setNotice("Paste the token from ~/Library/Application Support/Pelican Down/token.", "error");
    return;
  }
  saveTokenButton.disabled = true;
  try {
    const response = await sendNative({ command: "setToken", token });
    if (!response || !response.ok) {
      throw new Error((response && response.error) || "Could not save the token.");
    }
    tokenInput.value = "";
    tokenBox.hidden = true;
    await refreshConnection();
  } catch (error) {
    setNotice(String(error), "error");
  } finally {
    saveTokenButton.disabled = false;
  }
});

(async () => {
  theme();
  await Promise.all([refreshConnection(), loadMedia()]);
})();
