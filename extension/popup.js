(() => {
  "use strict";

  const ext = globalThis.chrome || globalThis.browser;
  const SITE_BASE = "https://gitdebt.com";
  const enabledEl = document.getElementById("gd-enabled");
  const feedbackEl = document.getElementById("gd-feedback");
  const openBtn = document.getElementById("gd-open");
  const openHint = document.getElementById("gd-open-hint");
  const versionEl = document.getElementById("gd-version");
  let currentRepoUrl = null;

  function setFeedback(message) {
    feedbackEl.textContent = message || "";
    feedbackEl.hidden = !message;
  }

  function loadEnabled() {
    try {
      ext.storage.sync.get({ enabled: true }, (items) => {
        if (ext.runtime && ext.runtime.lastError) {
          enabledEl.checked = true;
          setFeedback("Could not load the saved setting.");
          return;
        }
        enabledEl.checked = !items || items.enabled !== false;
      });
    } catch (_) {
      enabledEl.checked = true;
      setFeedback("Could not load the saved setting.");
    }
  }

  function saveEnabled(enabled) {
    return new Promise((resolve) => {
      try {
        ext.storage.sync.set({ enabled }, () => {
          const failed = Boolean(ext.runtime && ext.runtime.lastError);
          resolve(!failed);
        });
      } catch (_) {
        resolve(false);
      }
    });
  }

  async function toggleEnabled() {
    setFeedback("");
    const next = enabledEl.checked;
    if (await saveEnabled(next)) return;
    enabledEl.checked = !next;
    setFeedback("Could not save the setting.");
  }

  /** Asks the GitHub page in the active tab which repository it shows. */
  function detectActiveRepo() {
    try {
      ext.tabs.query({ active: true, currentWindow: true }, (tabs) => {
        const tab = !(ext.runtime && ext.runtime.lastError) && tabs && tabs[0];
        if (!tab || tab.id == null) return;
        ext.tabs.sendMessage(tab.id, { type: "gitdebt:get-repo-context" }, (context) => {
          if (ext.runtime && ext.runtime.lastError) return;
          if (!context || context.isPublic !== true) {
            if (context && context.inRepo) {
              openHint.textContent = "Reports cover public repositories only.";
            }
            return;
          }
          const slug = context.owner + "/" + context.repo;
          currentRepoUrl = SITE_BASE + "/report?repo=" + encodeURIComponent(slug) + "&ref=extension";
          openBtn.disabled = false;
          openBtn.textContent = "Open " + slug;
          openBtn.setAttribute("aria-label", "Open " + slug + " on gitdebt in a new tab");
          openHint.hidden = true;
        });
      });
    } catch (_) { /* no active tab */ }
  }

  function openCurrentRepo() {
    if (!currentRepoUrl) return;
    try {
      ext.tabs.create({ url: currentRepoUrl });
    } catch (_) {
      window.open(currentRepoUrl, "_blank", "noopener");
    }
  }

  enabledEl.addEventListener("change", toggleEnabled);
  openBtn.addEventListener("click", openCurrentRepo);

  try {
    versionEl.textContent = "v" + ext.runtime.getManifest().version;
  } catch (_) {
    versionEl.hidden = true;
  }
  loadEnabled();
  detectActiveRepo();
})();
