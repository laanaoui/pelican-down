import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const script = readFileSync(new URL("../../build/PelicanDownSafariProbe/Pelican Down Safari Probe/Pelican Down Safari Probe Extension/Resources/safari-content.js", import.meta.url), "utf8");
const connected = app => ({ ok: true, authorized: true, app: { panels: true, prefetch: false, ...app } });
const settle = async () => { for (let i = 0; i < 10; i++) await Promise.resolve(); };

async function page(t, html = '<video controls src="/movie.mp4"></video>', app = {}) {
  const dom = new JSDOM(html, { url: "https://example.com/watch", runScripts: "outside-only" });
  const w = dom.window;
  const timers = new Map();
  const listeners = new Set();
  const roots = new Map();
  const clicks = new WeakMap();
  const messages = [];
  let nextTimer = 0;
  let response = connected(app);
  let videoResponse = { ok: false, error: "Video helper unavailable" };
  let detectedMedia = [];
  w.setTimeout = (fn, delay) => { timers.set(++nextTimer, { fn, delay }); return nextTimer; };
  w.clearTimeout = id => timers.delete(id);
  w.setInterval = w.setTimeout;
  w.clearInterval = w.clearTimeout;
  w.matchMedia = () => ({ matches: false });
  const attach = w.Element.prototype.attachShadow;
  w.Element.prototype.attachShadow = function (options) {
    const root = attach.call(this, options);
    roots.set(this, root);
    return root;
  };
  const addEvent = w.EventTarget.prototype.addEventListener;
  w.EventTarget.prototype.addEventListener = function (type, listener, options) {
    if (type === "click" && this.localName === "button") clicks.set(this, listener);
    return addEvent.call(this, type, listener, options);
  };
  w.browser = { runtime: {
    getURL: name => `safari-web-extension://test/${name}`,
    onMessage: { addListener: fn => listeners.add(fn), removeListener: fn => listeners.delete(fn) },
    sendMessage: async message => {
      messages.push(message);
      if (message.type === "pelican-down:settings") return response;
      if (message.type === "pelican-down:wake") return connected({});
      if (message.type === "pelican-down:video") return videoResponse;
      if (message.type === "pelican-down:media") return detectedMedia;
      return { ok: true };
    }
  } };
  function media(element, current = element.src) {
    element.getBoundingClientRect = () => ({ top: 100, bottom: 460, left: 20, right: 660, width: 640, height: 360 });
    Object.defineProperty(element, "currentSrc", { configurable: true, value: current });
    Object.defineProperty(element, "videoHeight", { configurable: true, value: 720 });
    return element;
  }
  for (const element of w.document.querySelectorAll("video, audio")) media(element);
  async function run(delay) {
    const pending = [...timers].filter(([, timer]) => timer.delay === delay);
    for (const [id, timer] of pending) {
      timers.delete(id);
      await timer.fn();
    }
    await settle();
  }
  const host = () => w.document.querySelector("pelican-down-media");
  const root = () => roots.get(host());
  const send = message => [...listeners][0](message);
  async function click(button) {
    clicks.get(button)({ isTrusted: true, preventDefault() {}, stopPropagation() {} });
    await settle();
  }
  function inject() { w.eval(script); }
  inject();
  await settle();
  await run(250);
  t.after(() => { w.pelicanDownSafariMedia.stop(); w.close(); });
  return { w, timers, listeners, roots, messages, media, run, host, root, send, click, inject,
    setResponse(value) { response = value; },
    setDetectedMedia(value) { detectedMedia = value; },
    setVideoResponse(value) { videoResponse = value; } };
}

test("popup receives a Promise with direct media and accurate alternate source heights", async t => {
  const p = await page(t, '<video controls><source src="/720.mp4" type="video/mp4"><source src="/360.mp4" type="video/mp4"></video>');
  p.media(p.w.document.querySelector("video"), "https://example.com/720.mp4");
  const reply = p.send({ type: "pelican-down:get-media" });
  assert.equal(typeof reply.then, "function");
  const items = await reply;
  assert.deepEqual(Array.from(items, item => item.h), [720, 0]);
  assert.equal(items[1].url, "https://example.com/360.mp4");
});

test("page and selection links are filtered and deduplicated", async t => {
  const p = await page(t, '<a href="/one">One</a><a href="/one">Duplicate</a><a href="ftp://example.com/two">Two</a><a href="javascript:void(0)">Skip</a>');
  assert.deepEqual(Array.from(await p.send({ type: "pelican-down:get-links" })), ["https://example.com/one", "ftp://example.com/two"]);
  const range = p.w.document.createRange();
  range.selectNodeContents(p.w.document.links[2]);
  p.w.getSelection().addRange(range);
  assert.deepEqual(Array.from(await p.send({ type: "pelican-down:get-links", selection: true })), ["ftp://example.com/two"]);
});

test("extensionless HLS sources go through the helper instead of direct download", async t => {
  const p = await page(t, '<video controls src="/stream"><source src="/stream" type="application/vnd.apple.mpegurl"></video>');
  assert.equal((await p.send({ type: "pelican-down:get-media" })).length, 0);
});

test("unknown media types preserve the server filename", async t => {
  const p = await page(t, '<video controls src="/stream?id=1"></video>');
  await p.click(p.root().querySelector(".go"));
  await p.click(p.root().querySelector(".list button"));
  assert.equal(p.messages.find(message => message.type === "pelican-down:add").filename, "");
});

test("settings refresh updates theme and hides panels without reloading", async t => {
  const p = await page(t);
  assert.ok(p.host());
  p.setResponse(connected({ dark: true }));
  await p.run(15000);
  assert.ok(p.root().querySelector(".ui.dark"));
  p.setResponse(connected({ panels: false }));
  await p.run(15000);
  await p.run(250);
  assert.equal(p.host(), null);
  p.setResponse({ ok: false, running: false });
  await p.run(15000);
  await p.run(250);
  assert.equal(p.host(), null, "keep disabled preference while the app is closed");
});

test("wildcard exclusions include the root domain", async t => {
  const p = await page(t, undefined, { skip: "*.example.com" });
  assert.equal(p.host(), null);
});

test("switching source closes the old menu and keeps the new trigger usable", async t => {
  const p = await page(t);
  await p.click(p.root().querySelector(".go"));
  assert.ok(p.root().querySelector(".menu"));
  const video = p.w.document.querySelector("video");
  video.src = "/new.mp4";
  p.media(video);
  await p.run(1200);
  assert.equal(p.root().querySelector(".menu"), null);
  assert.equal(p.root().querySelector(".go").getAttribute("aria-expanded"), "false");
  await p.click(p.root().querySelector(".go"));
  assert.ok(p.root().querySelector(".menu"));
});

test("helper failures show an error without a permanent spinner", async t => {
  const p = await page(t, '<video controls src="blob:https://example.com/test"></video>');
  await p.click(p.root().querySelector(".go"));
  assert.match(p.root().querySelector(".error").textContent, /Video helper unavailable/);
  assert.equal(p.root().querySelector(".load"), null);
});

test("open shadow-root players are discovered and UI moves inside fullscreen containers", async t => {
  const p = await page(t, '<section id="player"></section>');
  const container = p.w.document.querySelector("section");
  const shadow = container.attachShadow({ mode: "open" });
  shadow.innerHTML = '<video controls src="/shadow.mp4"></video>';
  p.media(shadow.querySelector("video"));
  p.inject();
  await settle();
  await p.run(250);
  assert.equal((await p.send({ type: "pelican-down:get-media" }))[0].url, "https://example.com/shadow.mp4");
  Object.defineProperty(p.w.document, "fullscreenElement", { value: container });
  p.w.document.dispatchEvent(new p.w.Event("fullscreenchange"));
  await p.run(250);
  assert.equal(p.host().parentElement, container);
});

test("reinjection removes old listeners and stop prevents timers from restarting", async t => {
  const p = await page(t);
  p.inject();
  await settle();
  await p.run(250);
  assert.equal(p.listeners.size, 1);
  assert.equal(p.w.document.querySelectorAll("pelican-down-media").length, 1);
  p.w.pelicanDownSafariMedia.stop();
  p.w.dispatchEvent(new p.w.Event("scroll"));
  p.w.document.dispatchEvent(new p.w.Event("play"));
  await settle();
  assert.equal(p.listeners.size, 0);
  assert.equal(p.timers.size, 0);
  assert.equal(p.host(), null);
});

test("context-menu errors are visible even on pages without a media player", async t => {
  const p = await page(t, "<p>No video</p>");
  await p.send({ type: "pelican-down:notice", text: "Token required" });
  const notice = p.w.document.querySelector("pelican-down-notice");
  assert.match(p.roots.get(notice).querySelector('[role="alert"]').textContent, /Token required/);
  p.w.pelicanDownSafariMedia.stop();
  assert.equal(p.w.document.querySelector("pelican-down-notice"), null);
});

test("settings replies arriving after stop do not restart polling", async t => {
  const p = await page(t);
  let resolve;
  p.setResponse(new Promise(done => { resolve = done; }));
  const refreshing = p.run(15000);
  p.w.pelicanDownSafariMedia.stop();
  resolve(connected({}));
  await refreshing;
  assert.equal(p.timers.size, 0);
  assert.equal(p.host(), null);
});

test("blob players offer network-detected quality choices without requiring the helper", async t => {
  const p = await page(t, '<video controls src="blob:https://example.com/test"></video>');
  p.setDetectedMedia([{ url: "https://cdn.example.com/1080.m3u8", kind: "TS", h: 1080 }]);
  await p.click(p.root().querySelector(".go"));
  assert.match(p.root().querySelector(".list").textContent, /1080p/);
  assert.equal(p.messages.some(message => message.type === "pelican-down:video"), false);
});

test("media menu supports arrow keys, Home, End and Escape", async t => {
  const p = await page(t, '<video controls><source src="/one.mp4"><source src="/two.mp4"></video>');
  await p.click(p.root().querySelector(".go"));
  const root = p.root();
  const buttons = [...root.querySelectorAll(".menu button")];
  const key = value => (root.activeElement || root.querySelector(".go")).dispatchEvent(
    new p.w.KeyboardEvent("keydown", { key: value, bubbles: true, cancelable: true }));
  key("ArrowDown");
  assert.equal(root.activeElement, buttons[0]);
  key("End");
  assert.equal(root.activeElement, buttons.at(-1));
  key("Home");
  assert.equal(root.activeElement, buttons[0]);
  key("ArrowUp");
  assert.equal(root.activeElement, buttons.at(-1));
  key("Escape");
  assert.equal(root.querySelector(".menu"), null);
  assert.equal(root.activeElement, root.querySelector(".go"));
});

test("publishes frame media even when the app has disabled the media panel", async t => {
  const p = await page(t, undefined, { panels: false });
  assert.equal(p.host(), null);
  const publication = p.messages.find(message => message.type === "pelican-down:publish-media");
  assert.equal(publication.items[0].url, "https://example.com/movie.mp4");
});
