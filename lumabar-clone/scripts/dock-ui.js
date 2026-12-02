/* lumabar dock overflow UI
 *
 * The dock is intentionally horizontally scrollable when its widgets and
 * apps do not fit (the official build says that off-screen widgets "rest").
 * The stock bundle hides the horizontal scrollbar, so an overfull dock looks
 * clipped with no indication that more exists.
 *
 * This file is loaded as a separate same-origin script (the app CSP allows
 * 'self', not inline scripts). It adds:
 *   - a fade at both edges while the row is scrollable;
 *   - previous/next buttons that scroll by one page;
 *   - a FIT toggle that scales the whole row down until every item is visible.
 *
 * FIT is stored in localStorage, so it survives a dock restart. It is off by
 * default: the normal dock keeps readable icons and scrolls.
 */
(() => {
  "use strict";

  const FIT_KEY = "lumabar-dock-fit-v2";
  const STYLE_ID = "lumabar-dock-overflow-style";
  const LEFT_ID = "lumabar-scroll-left";
  const RIGHT_ID = "lumabar-scroll-right";
  const FIT_ID = "lumabar-dock-fit";
  const UI_ATTR = "data-lumabar-overflow-ui";

  let nav = null;
  let row = null;
  let controls = null;
  let fit = readFit();
  let frame = 0;
  let resizeObserver = null;
  let navObserver = null;

  function readFit() {
    try {
      const stored = localStorage.getItem(FIT_KEY);
      if (stored === null) {
        // v2 starts fitted so an overfull dock is readable on first launch.
        // The old v1 key is intentionally ignored: it was created before FIT
        // became the default and must not keep this build in scrolling mode.
        localStorage.setItem(FIT_KEY, "1");
        return true;
      }
      return stored === "1";
    } catch {
      return true;
    }
  }

  function writeFit(value) {
    try {
      localStorage.setItem(FIT_KEY, value ? "1" : "0");
    } catch {
      /* storage can be unavailable in a private context */
    }
  }

  function installStyle() {
    if (document.getElementById(STYLE_ID)) return;
    const style = document.createElement("style");
    style.id = STYLE_ID;
    style.textContent = `
      nav[data-dock-surface="bar"] { position: relative; }

      [data-bar-row][data-lumabar-scrollable] {
        -webkit-mask-image: linear-gradient(to right, transparent 0, #000 18px, #000 calc(100% - 18px), transparent 100%);
        mask-image: linear-gradient(to right, transparent 0, #000 18px, #000 calc(100% - 18px), transparent 100%);
      }

      .lumabar-scroll-btn {
        position: absolute;
        top: 0;
        bottom: 0;
        width: 22px;
        z-index: 40;
        display: flex;
        align-items: center;
        justify-content: center;
        border: 0;
        padding: 0;
        cursor: pointer;
        color: rgba(255, 255, 255, 0.92);
        font: 20px/1 -apple-system, "Segoe UI", sans-serif;
        opacity: 0;
        pointer-events: none;
        transition: opacity 140ms ease;
        -webkit-user-select: none;
        user-select: none;
        outline: none;
      }

      .lumabar-scroll-btn[data-visible="true"] {
        opacity: 1;
        pointer-events: auto;
      }

      #${LEFT_ID} {
        left: 0;
        background: linear-gradient(to right, rgba(14, 16, 22, 0.96), rgba(14, 16, 22, 0.55) 55%, rgba(14, 16, 22, 0));
      }

      #${RIGHT_ID} {
        right: 30px;
        background: linear-gradient(to left, rgba(14, 16, 22, 0.96), rgba(14, 16, 22, 0.55) 55%, rgba(14, 16, 22, 0));
      }

      #${FIT_ID} {
        position: absolute;
        top: 50%;
        right: 2px;
        z-index: 41;
        transform: translateY(-50%);
        height: 18px;
        min-width: 25px;
        padding: 0 5px;
        border: 1px solid rgba(255, 255, 255, 0.14);
        border-radius: 6px;
        background: rgba(255, 255, 255, 0.10);
        color: rgba(255, 255, 255, 0.80);
        cursor: pointer;
        font: 600 8px/1 -apple-system, "Segoe UI", sans-serif;
        letter-spacing: 0.04em;
        text-transform: uppercase;
        outline: none;
      }

      #${FIT_ID}:hover {
        color: #fff;
        background: rgba(255, 255, 255, 0.18);
      }

      #${FIT_ID}[aria-pressed="true"] {
        border-color: transparent;
        background: #0a84ff;
        color: #fff;
      }

      [data-bar-row][data-lumabar-fit] {
        transform-origin: left center;
      }
    `;
    document.head.appendChild(style);
  }

  function button(id, label, text, className) {
    const element = document.createElement("button");
    element.id = id;
    element.type = "button";
    element.textContent = text;
    element.setAttribute("aria-label", label);
    element.setAttribute("title", label);
    element.setAttribute("data-no-drag", "true");
    element.setAttribute("data-lumabar-ui", "true");
    if (className) element.className = className;
    return element;
  }

  function ensureControls() {
    if (!nav || !document.body.contains(nav)) return null;
    if (controls && controls.nav === nav && controls.left.isConnected && controls.right.isConnected && controls.fit.isConnected) {
      return controls;
    }

    document.getElementById(LEFT_ID)?.remove();
    document.getElementById(RIGHT_ID)?.remove();
    document.getElementById(FIT_ID)?.remove();

    const left = button(LEFT_ID, "Scroll dock left", "‹", "lumabar-scroll-btn");
    const right = button(RIGHT_ID, "Scroll dock right", "›", "lumabar-scroll-btn");
    const fitButton = button(FIT_ID, "Fit all dock items to the bar", "FIT");

    left.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      scrollPage(-1);
    }, false);
    right.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      scrollPage(1);
    }, false);
    fitButton.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      fit = !fit;
      writeFit(fit);
      apply();
    }, false);

    nav.append(left, right, fitButton);
    nav.setAttribute(UI_ATTR, "true");
    controls = { nav, left, right, fit: fitButton };
    return controls;
  }

  function scrollPage(direction) {
    if (!row) return;
    const distance = Math.max(240, Math.round(row.clientWidth * 0.85));
    row.scrollBy({ left: direction * distance, behavior: "smooth" });
  }

  function updateScrollButtons() {
    if (!row || !controls) return;
    if (fit) {
      controls.left.dataset.visible = "false";
      controls.right.dataset.visible = "false";
      return;
    }
    const max = row.scrollWidth - row.clientWidth;
    const scrollable = max > 2;
    controls.left.dataset.visible = String(scrollable && row.scrollLeft > 2);
    controls.right.dataset.visible = String(scrollable && row.scrollLeft < max - 2);
  }

  function apply() {
    installStyle();

    const nextNav = document.querySelector('nav[data-dock-surface="bar"]');
    const nextRow = nextNav?.querySelector("[data-bar-row]") || null;
    if (!nextNav || !nextRow) return;

    if (nextNav !== nav || nextRow !== row) {
      if (row) row.removeEventListener("scroll", onScroll);
      nav = nextNav;
      row = nextRow;
      row.addEventListener("scroll", onScroll, { passive: true });

      if (resizeObserver) resizeObserver.disconnect();
      resizeObserver = new ResizeObserver(schedule);
      resizeObserver.observe(nav);
      resizeObserver.observe(row);

      if (navObserver) navObserver.disconnect();
      navObserver = new MutationObserver(schedule);
      navObserver.observe(nav, { childList: true, subtree: false });

      controls = null;
    }

    const ui = ensureControls();
    if (!ui) return;

    ui.fit.setAttribute("aria-pressed", String(fit));
    ui.fit.title = fit ? "Fit is on: click to return to scrolling" : "Fit all dock items to the bar";

    if (fit) {
      const content = Math.max(row.scrollWidth, row.clientWidth);
      const available = Math.max(1, nav.clientWidth - 4);
      const ratio = Math.min(1, available / content);
      row.scrollLeft = 0;
      row.style.transformOrigin = "left center";
      row.style.transform = `scale(${ratio})`;
      row.setAttribute("data-lumabar-fit", "true");
      row.removeAttribute("data-lumabar-scrollable");
      ui.left.dataset.visible = "false";
      ui.right.dataset.visible = "false";
    } else {
      row.style.transform = "";
      row.style.transformOrigin = "";
      row.removeAttribute("data-lumabar-fit");
      const max = row.scrollWidth - row.clientWidth;
      row.toggleAttribute("data-lumabar-scrollable", max > 2);
      updateScrollButtons();
    }
  }

  function onScroll() {
    if (fit && row) {
      row.scrollLeft = 0;
      return;
    }
    updateScrollButtons();
  }

  function schedule() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      apply();
    });
  }

  function boot() {
    installStyle();
    apply();
    if (document.body) {
      new MutationObserver(schedule).observe(document.body, { childList: true, subtree: true });
    }
    window.addEventListener("resize", schedule);
    // A low-frequency reconciliation catches React replacing the bar without
    // a body mutation we can see reliably.
    setInterval(() => {
      if (!document.querySelector('nav[data-dock-surface="bar"]')) return;
      apply();
    }, 1500);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", boot, { once: true });
  } else {
    boot();
  }
})();
