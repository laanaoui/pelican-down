// Points the download buttons at the latest release's files for this computer.
(() => {
  const ua = navigator.userAgent;
  const os = /Mac/.test(ua) ? "mac" : /Win/.test(ua) ? "windows" : /Linux|X11/.test(ua) ? "linux" : "";
  const names = { mac: "macOS", windows: "Windows", linux: "Linux" };
  const pick = {
    setup: n => /setup.*\.exe$/i.test(n),
    msi: n => /\.msi$/i.test(n),
    portable: n => /portable\.zip$/i.test(n),
    dmg: n => /\.dmg$/i.test(n),
    appimage: n => /\.AppImage$/i.test(n),
    deb: n => /\.deb$/i.test(n),
    rpm: n => /\.rpm$/i.test(n),
  };
  const best = { mac: "dmg", windows: "setup", linux: "appimage" };
  const hints = { mac: "Disk image (universal)", windows: "Setup (64-bit)", linux: "AppImage (x86_64)" };

  if (os) {
    document.getElementById("get-label").textContent = "Download for " + names[os];
    document.getElementById("get-meta").textContent = "For " + names[os] + " · " + hints[os];
    document.querySelectorAll(`.row[data-os="${os}"]`).forEach(r => r.classList.add("mine"));
  }

  fetch("https://api.github.com/repos/myominnoo/pelican-down/releases/latest", { headers: { Accept: "application/vnd.github+json" } })
    .then(r => (r.ok ? r.json() : Promise.reject(r.status)))
    .then(rel => {
      const url = kind => (rel.assets || []).find(a => pick[kind](a.name))?.browser_download_url;
      document.getElementById("version").textContent = rel.tag_name;
      document.getElementById("news").textContent = "What's new in " + rel.tag_name;
      document.querySelectorAll("[data-asset]").forEach(a => {
        const u = url(a.dataset.asset);
        if (u) a.href = u;
      });
      const u = os && url(best[os]);
      if (u) document.getElementById("get").href = u;
    })
    .catch(() => {});

  const here = location.href.split("#")[0];
  const text = "Pelican Down: a fast download manager for Windows, macOS and Linux";
  const share = {
    x: `https://twitter.com/intent/tweet?url=${encodeURIComponent(here)}&text=${encodeURIComponent(text)}`,
    reddit: `https://www.reddit.com/submit?url=${encodeURIComponent(here)}&title=${encodeURIComponent(text)}`,
    bluesky: `https://bsky.app/intent/compose?text=${encodeURIComponent(text + " " + here)}`,
    linkedin: `https://www.linkedin.com/sharing/share-offsite/?url=${encodeURIComponent(here)}`,
  };
  document.querySelectorAll("[data-share]").forEach(a => {
    a.href = share[a.dataset.share];
    a.target = "_blank";
    a.rel = "noopener";
  });
  // the moon shows in dark, the sun in light; the choice is remembered
  const root = document.documentElement, toggle = document.getElementById("theme"), tint = document.querySelector('meta[name="theme-color"]');
  const show = t => {
    root.dataset.theme = t;
    const next = t === "dark" ? "light" : "dark";
    toggle.setAttribute("aria-label", `Switch to ${next} theme`);
    toggle.title = `Switch to ${next} theme`;
    tint.content = t === "dark" ? "#111216" : "#f6f5f1";
  };
  show(root.dataset.theme || "dark");
  toggle.addEventListener("click", () => {
    const t = root.dataset.theme === "dark" ? "light" : "dark";
    show(t);
    try { localStorage.setItem("theme", t); } catch (e) {}
  });

  const copy = document.getElementById("copy");
  copy.addEventListener("click", () => {
    navigator.clipboard.writeText(here).then(() => {
      copy.lastElementChild.textContent = "Copied";
      setTimeout(() => (copy.lastElementChild.textContent = "Copy link"), 1600);
    });
  });
})();

// Scroll animation: sections, cards and pictures rise into view one after another. Only when the
// visitor allows motion; otherwise (and without JavaScript) everything is simply there.
(() => {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches || !("IntersectionObserver" in window)) return;
  const groups = [".grid > .card", ".shots > .shot", ".lineup > .app", ".faq > details", ".table > .row", ".parts", ".share-row", ".first"];
  for (const g of groups) document.querySelectorAll(g).forEach((el, n) => {
    el.classList.add("reveal");
    el.style.setProperty("--i", String(n % 6));
  });
  document.documentElement.classList.add("motion");
  const io = new IntersectionObserver(seen => {
    for (const s of seen) if (s.isIntersecting) { s.target.classList.add("seen"); io.unobserve(s.target); }
  }, { rootMargin: "0px 0px -8% 0px", threshold: 0.12 });
  document.querySelectorAll(".reveal").forEach(el => io.observe(el));
})();
