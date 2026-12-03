// Animated loading screen
const pageLoader = document.getElementById("pageLoader");
if (pageLoader) {
  const loaderStart = performance.now();
  const hideLoader = () => {
    const elapsed = performance.now() - loaderStart;
    const wait = Math.max(0, 1100 - elapsed);
    setTimeout(() => pageLoader.classList.add("is-hidden"), wait);
  };
  if (document.readyState === "complete") {
    hideLoader();
  } else {
    window.addEventListener("load", hideLoader, { once: true });
    setTimeout(hideLoader, 2400);
  }
}

// Cursor ambient glow
const cursorGlow = document.getElementById("cursorGlow");
window.addEventListener("pointermove", (e) => {
  if (cursorGlow) {
    cursorGlow.style.left = `${e.clientX}px`;
    cursorGlow.style.top = `${e.clientY}px`;
  }
});

// 3D subtle tilt on hero viewer mockup
const viewerMockup = document.getElementById("viewerMockup");
if (viewerMockup) {
  viewerMockup.addEventListener("pointermove", (e) => {
    const rect = viewerMockup.getBoundingClientRect();
    const x = (e.clientX - rect.left) / rect.width - 0.5;
    const y = (e.clientY - rect.top) / rect.height - 0.5;
    viewerMockup.style.transform = `rotateY(${x * 6}deg) rotateX(${-y * 6}deg)`;
  });
  viewerMockup.addEventListener("pointerleave", () => {
    viewerMockup.style.transform = "rotateY(0deg) rotateX(0deg)";
  });
}

// Interactive Picasa-style viewer demo
const mockPhoto = document.getElementById("mockPhoto");
const mockCaption = document.getElementById("mockCaption");
const scenes = Array.from(document.querySelectorAll(".mock-scene"));
const stripThumbs = Array.from(document.querySelectorAll(".strip-thumb"));

let activeIdx = 0;
let zoom = 1.0;
let rot = 0;

function renderMockTransform() {
  if (mockPhoto) {
    mockPhoto.style.transform = `scale(${zoom}) rotate(${rot}deg)`;
  }
  const activeScene = scenes[activeIdx];
  if (activeScene && mockCaption) {
    const title = activeScene.getAttribute("data-title") || "";
    mockCaption.textContent = `${title} • ${Math.round(zoom * 100)}%`;
  }
}

function selectScene(idx) {
  activeIdx = (idx + scenes.length) % scenes.length;
  scenes.forEach((s, i) => s.classList.toggle("active", i === activeIdx));
  stripThumbs.forEach((t, i) => t.classList.toggle("active", i === activeIdx));
  zoom = 1.0;
  rot = 0;
  renderMockTransform();
}

document.getElementById("mockPrev")?.addEventListener("click", () => selectScene(activeIdx - 1));
document.getElementById("mockNext")?.addEventListener("click", () => selectScene(activeIdx + 1));
document.getElementById("mockZoomIn")?.addEventListener("click", () => {
  zoom = Math.min(2.4, +(zoom * 1.2).toFixed(2));
  renderMockTransform();
});
document.getElementById("mockZoomOut")?.addEventListener("click", () => {
  zoom = Math.max(0.6, +(zoom / 1.2).toFixed(2));
  renderMockTransform();
});
document.getElementById("mockRotate")?.addEventListener("click", () => {
  rot += 90;
  renderMockTransform();
});
document.getElementById("mockFit")?.addEventListener("click", () => {
  zoom = 1.0;
  rot = 0;
  renderMockTransform();
});
document.getElementById("mockResetBtn")?.addEventListener("click", () => selectScene(0));
stripThumbs.forEach((btn) => {
  btn.addEventListener("click", () => selectScene(Number(btn.dataset.idx || 0)));
});

// Scroll reveal animations
const observer = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (entry.isIntersecting) {
        entry.target.classList.add("visible");
      }
    }
  },
  { threshold: 0.14 }
);
document.querySelectorAll(".reveal").forEach((el) => observer.observe(el));

// Live GitHub Releases API download links
async function loadLatestRelease() {
  try {
    const res = await fetch("https://api.github.com/repos/jcksprwx/TiyaPhotos/releases/latest", {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!res.ok) return;
    const data = await res.json();
    const tag = data.tag_name || "v0.1.0";

    const badge = document.getElementById("versionBadge");
    if (badge) badge.textContent = `${tag} • 100% Pure Rust • Windows 10 & 11`;

    const sub = document.getElementById("releaseSubtitle");
    if (sub) sub.textContent = `Latest release ${tag} — direct downloads from GitHub Releases.`;

    const assets = Array.isArray(data.assets) ? data.assets : [];
    const findAsset = (name) =>
      assets.find((a) => a.name && a.name.toLowerCase() === name.toLowerCase());

    const setupX64 = findAsset("TiyaPhotos-Setup-x64.exe");
    const setupArm64 = findAsset("TiyaPhotos-Setup-arm64.exe");

    if (setupX64) document.getElementById("dlSetupX64").href = setupX64.browser_download_url;
    if (setupArm64) document.getElementById("dlSetupArm64").href = setupArm64.browser_download_url;
  } catch {
    // Fallback links already point to /releases/latest
  }
}
loadLatestRelease();
