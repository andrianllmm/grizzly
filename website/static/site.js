// Page behavior shared by every page: code block actions and tabs.

// Code travels to the playground in the URL hash, as URL-safe base64 of its UTF-8.
function encodeCode(text) {
  const bytes = new TextEncoder().encode(text);
  return btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function decodeCode(encoded) {
  const base64 = encoded.replace(/-/g, "+").replace(/_/g, "/");
  return new TextDecoder().decode(Uint8Array.from(atob(base64), (c) => c.charCodeAt(0)));
}

function playgroundLink(text) {
  return `${document.body.dataset.playground}#code=${encodeCode(text)}`;
}

function addCodeActions() {
  for (const pre of document.querySelectorAll("pre:not(.bare) > code")) {
    const block = pre.parentElement;
    const text = pre.textContent;
    const actions = document.createElement("div");
    actions.className = "code-actions";

    if (block.hasAttribute("data-run")) {
      const open = document.createElement("a");
      open.href = playgroundLink(text);
      open.textContent = "Run";
      open.title = "Open in playground";
      actions.append(open);
    }

    const copy = document.createElement("button");
    copy.type = "button";
    copy.textContent = "Copy";
    copy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(text);
        copy.textContent = "Copied";
      } catch {
        copy.textContent = "Failed";
      }
      setTimeout(() => (copy.textContent = "Copy"), 1500);
    });
    actions.append(copy);

    block.classList.add("has-actions");
    block.append(actions);
  }
}

// Without JS every comparison shows; with it, tabs show one at a time.
// Expects the tab list to be followed by the panels' container.
function setUpTabs() {
  for (const list of document.querySelectorAll(".tabs")) {
    const tabs = [...list.querySelectorAll("[role=tab]")];
    const select = (chosen) => {
      for (const tab of tabs) {
        const on = tab === chosen;
        tab.setAttribute("aria-selected", on);
        tab.tabIndex = on ? 0 : -1;
        const panel = document.getElementById(tab.getAttribute("aria-controls"));
        panel.classList.toggle("inactive", !on);
        panel.inert = !on;
      }
    };
    tabs.forEach((tab, i) => {
      tab.addEventListener("click", () => select(tab));
      tab.addEventListener("keydown", (e) => {
        const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
        if (!step) return;
        const next = tabs[(i + step + tabs.length) % tabs.length];
        select(next);
        next.focus();
      });
    });
    list.hidden = false;
    list.nextElementSibling.classList.add("tabbed");
    select(tabs[0]);
  }
}

// Windows visitors see the PowerShell install command first.
function pickInstallTab() {
  if (/Windows/.test(navigator.userAgent)) document.querySelector('[aria-controls="install-windows"]')?.click();
}

// Shows the latest release next to the install command, so it always matches what installs.
function showVersion() {
  const link = document.getElementById("version");
  if (!link) return;
  fetch("https://api.github.com/repos/andrianllmm/grizzly/releases/latest")
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then(({ tag_name, html_url }) => Object.assign(link, { textContent: tag_name, href: html_url, hidden: false }))
    .catch(() => {});
}

// Wide tables scroll inside their own box instead of widening the page.
function wrapTables() {
  for (const table of document.querySelectorAll(".prose table")) {
    const wrap = document.createElement("div");
    wrap.className = "table-wrap";
    table.replaceWith(wrap);
    wrap.append(table);
  }
}

// Marks the docs sidebar link for the section being read.
function setUpToc() {
  const toc = document.querySelector(".toc");
  if (!toc) return;
  if (matchMedia("(max-width: 960px)").matches) toc.querySelector("details").open = false;

  const links = new Map([...toc.querySelectorAll("a")].map((a) => [decodeURIComponent(a.hash.slice(1)), a]));
  const headings = [...links.keys()].map((id) => document.getElementById(id)).filter(Boolean);
  const mark = () => {
    // The last heading scrolled past the top of the viewport is the current section.
    const line = parseInt(getComputedStyle(document.documentElement).scrollPaddingTop) || 0;
    let current = headings[0];
    for (const h of headings) if (h.getBoundingClientRect().top <= line + 1) current = h;
    for (const [id, a] of links) a.classList.toggle("active", id === current?.id);
  };
  addEventListener("scroll", mark, { passive: true });
  mark();
}

// Clicking the hero logo replays its pop-out animation.
function setUpLogo() {
  const logo = document.querySelector(".bear-logo");
  logo?.addEventListener("click", () => {
    logo.classList.remove("play");
    void logo.getBoundingClientRect(); // Restarts the animation.
    logo.classList.add("play");
  });
}

addEventListener("DOMContentLoaded", () => {
  setUpLogo();
  addCodeActions();
  setUpTabs();
  pickInstallTab();
  showVersion();
  wrapTables();
  setUpToc();
});
