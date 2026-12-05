(function () {
  "use strict";

  const root = document.querySelector("[data-showcase]");
  if (!root) return;

  const tabs = [...root.querySelectorAll("[data-tab]")];
  const strips = [...root.querySelectorAll("[data-strip]")];
  const img = root.querySelector("[data-stage-img]");
  const caption = root.querySelector("[data-stage-caption]");
  const toggleBtn = root.querySelector("[data-stage-toggle]");
  const toggleLabel = root.querySelector("[data-stage-toggle-label]");
  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)");

  let currentItem = null;
  let paused = reduce.matches;
  let visible = false;

  function applyMedia() {
    if (!currentItem || !img) return;
    const anim = currentItem.dataset.anim;
    const still = currentItem.dataset.still;
    const hasAnim = Boolean(anim);

    if (hasAnim) {
      img.src = paused || !visible ? still : anim;
      toggleBtn.hidden = false;
      toggleBtn.setAttribute("aria-pressed", String(paused));
      toggleLabel.textContent = paused ? "Play" : "Pause";
    } else {
      img.src = still;
      toggleBtn.hidden = true;
    }
    img.alt = currentItem.dataset.alt || "";
    if (caption) caption.textContent = currentItem.dataset.caption || "";
  }

  function selectItem(item) {
    const strip = item.closest("[data-strip]");
    if (strip) {
      for (const btn of strip.querySelectorAll("[data-item]")) {
        btn.setAttribute("aria-pressed", String(btn === item));
      }
    }
    currentItem = item;
    applyMedia();
  }

  function selectTab(tabName) {
    for (const tab of tabs) {
      const active = tab.dataset.tab === tabName;
      tab.setAttribute("aria-selected", String(active));
      tab.tabIndex = active ? 0 : -1;
    }
    for (const strip of strips) {
      const active = strip.dataset.strip === tabName;
      strip.hidden = !active;
      if (active) {
        const picked =
          strip.querySelector('[data-item][aria-pressed="true"]') ||
          strip.querySelector("[data-item]");
        if (picked) selectItem(picked);
      }
    }
  }

  for (const tab of tabs) {
    tab.addEventListener("click", () => selectTab(tab.dataset.tab));
    tab.addEventListener("keydown", (e) => {
      const idx = tabs.indexOf(tab);
      let next = -1;
      if (e.key === "ArrowRight") next = (idx + 1) % tabs.length;
      else if (e.key === "ArrowLeft") next = (idx - 1 + tabs.length) % tabs.length;
      else if (e.key === "Home") next = 0;
      else if (e.key === "End") next = tabs.length - 1;
      if (next >= 0) {
        e.preventDefault();
        tabs[next].focus();
        selectTab(tabs[next].dataset.tab);
      }
    });
  }

  for (const item of root.querySelectorAll("[data-item]")) {
    item.addEventListener("click", () => selectItem(item));
  }

  if (toggleBtn) {
    toggleBtn.addEventListener("click", () => {
      paused = !paused;
      applyMedia();
    });
  }

  if (img && "IntersectionObserver" in window) {
    new IntersectionObserver((entries) => {
      const now = entries[entries.length - 1].isIntersecting;
      if (now === visible) return;
      visible = now;
      applyMedia();
    }, { threshold: 0.25 }).observe(img);
  } else {
    visible = true;
  }

  selectTab(tabs[0]?.dataset.tab || "mods");
})();
