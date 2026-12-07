const NATIVE_APP_ID = "com.example.pelicandown.safariprobe";

const statusEl = document.getElementById("status");
const urlInput = document.getElementById("url-input");
const addBtn = document.getElementById("add-btn");
const pingBtn = document.getElementById("ping-btn");
const echoBtn = document.getElementById("echo-btn");
const tokenBox = document.getElementById("token-box");
const tokenInput = document.getElementById("token-input");
const saveTokenBtn = document.getElementById("save-token-btn");
const messageEl = document.getElementById("message");
const resultEl = document.getElementById("result");

let activeTab = null;

function setStatus(text, kind = "") {
  statusEl.textContent = text;
  statusEl.className = kind;
}

function setMessage(text, kind = "") {
  messageEl.textContent = text;
  messageEl.className = kind;
}

function setBusy(busy) {
  addBtn.disabled = busy;
  pingBtn.disabled = busy;
  echoBtn.disabled = busy;
  saveTokenBtn.disabled = busy;
}

function updateTokenVisibility(response) {
  const needsToken = response && (
    response.tokenStatus === "sandbox_denied" ||
    response.tokenStatus === "missing" ||
    response.tokenStatus === "invalid" ||
    response.code === "sandbox_token_denied" ||
    response.code === "token_missing" ||
    response.code === "unauthorized"
  );
  tokenBox.hidden = !needsToken;
}

async function sendNative(payload) {
  return browser.runtime.sendNativeMessage(NATIVE_APP_ID, payload);
}

async function refreshStatus() {
  setStatus("Checking...");
  try {
    const response = await sendNative({ command: "ping" });
    resultEl.textContent = JSON.stringify(response, null, 2);
    updateTokenVisibility(response);

    if (response && response.ok && response.authorized) {
      setStatus("Connected", "ok");
      setMessage("Ready to send downloads to Pelican Down.", "ok");
    } else if (response && response.running && !response.authorized) {
      setStatus("Not authorized", "err");
      setMessage(response.error || "Token authorization failed.", "err");
    } else {
      setStatus("Disconnected", "err");
      setMessage((response && response.error) || "Pelican Down is not running.", "err");
    }
  } catch (error) {
    setStatus("Native error", "err");
    setMessage(String(error), "err");
    resultEl.textContent = String(error);
  }
}

addBtn.addEventListener("click", async () => {
  const url = urlInput.value.trim();
  if (!url) {
    setMessage("Enter a valid http://, https://, or ftp:// URL.", "err");
    return;
  }

  setBusy(true);
  setMessage("Sending to Pelican Down...");

  try {
    const response = await sendNative({
      command: "add",
      url,
      referer: (activeTab && activeTab.url) || "",
      ua: navigator.userAgent || ""
    });

    resultEl.textContent = JSON.stringify(response, null, 2);
    updateTokenVisibility(response);

    if (response && response.ok) {
      setStatus("Connected", "ok");
      setMessage("Download sent to Pelican Down.", "ok");
    } else {
      setMessage((response && response.error) || "Failed to add download.", "err");
    }
  } catch (error) {
    setMessage(String(error), "err");
    resultEl.textContent = String(error);
  } finally {
    setBusy(false);
  }
});

saveTokenBtn.addEventListener("click", async () => {
  const token = tokenInput.value.trim();
  if (!token) {
    setMessage("Paste the token from ~/Library/Application Support/Pelican Down/token.", "err");
    return;
  }

  setBusy(true);
  setMessage("Saving token...");
  try {
    const saved = await sendNative({ command: "setToken", token });
    resultEl.textContent = JSON.stringify(saved, null, 2);
    if (saved && saved.ok) {
      tokenInput.value = "";
      await refreshStatus();
    } else {
      setMessage((saved && saved.error) || "Failed to save token.", "err");
    }
  } catch (error) {
    setMessage(String(error), "err");
    resultEl.textContent = String(error);
  } finally {
    setBusy(false);
  }
});

pingBtn.addEventListener("click", async () => {
  setBusy(true);
  await refreshStatus();
  setBusy(false);
});

echoBtn.addEventListener("click", async () => {
  setBusy(true);
  setMessage("Testing native echo...");
  try {
    const response = await sendNative({
      command: "echo",
      url: urlInput.value.trim() || (activeTab && activeTab.url) || "",
      title: (activeTab && activeTab.title) || ""
    });
    resultEl.textContent = JSON.stringify(response, null, 2);
    if (response && response.echo) {
      setMessage("Native echo successful.", "ok");
    } else {
      setMessage("Unexpected echo response.", "err");
    }
  } catch (error) {
    setMessage(String(error), "err");
    resultEl.textContent = String(error);
  } finally {
    setBusy(false);
  }
});

(async () => {
  try {
    const [tab] = await browser.tabs.query({
      active: true,
      currentWindow: true
    });
    activeTab = tab || null;
    if (activeTab && activeTab.url && /^(https?|ftp):/i.test(activeTab.url)) {
      urlInput.value = activeTab.url;
    }
  } catch (error) {
    console.error("Pelican Down Safari probe:", error);
  }

  await refreshStatus();
})();
