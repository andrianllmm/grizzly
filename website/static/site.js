// Page behavior shared by every page: code block actions and comparison tabs.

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

addEventListener("DOMContentLoaded", () => {
  setUpLogo();
  addCodeActions();
  setUpTabs();
});
