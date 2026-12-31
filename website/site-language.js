/* Language preference is local to this browser. No requests or analytics are added. */
(() => {
  "use strict";
  const key = "itgla.language";
  const url = new URL(location.href);
  const explicitLocale = url.pathname.match(/^\/(de|fr)\//)?.[1];
  const localized = Boolean(explicitLocale);
  const requested = url.searchParams.get("lang");
  const valid = value => ["en", "de", "fr"].includes(value);
  let saved;
  try { saved = localStorage.getItem(key); } catch { /* Private/storage-disabled mode. */ }
  const browserLanguage = (navigator.languages || [navigator.language]).map(value => String(value).split(/[-_]/)[0].toLowerCase()).find(valid) || "en";
  const preferred = valid(requested) ? requested : valid(saved) ? saved : browserLanguage;
  // Localized URLs are explicit, shareable destinations. Detection happens on English URLs.
  const language = localized ? explicitLocale : preferred;
  window.itglaLanguage = language;
  window.itglaPage = path => {
    const target = new URL(path, location.origin);
    if (target.origin === location.origin && language !== "en" && !/^\/(de|fr)\//.test(target.pathname)) target.pathname = "/" + language + target.pathname;
    if (requested === "en") target.searchParams.set("lang", "en");
    return target.pathname + target.search + target.hash;
  };
  if (!localized && language !== "en" && (/\.html$/.test(url.pathname) || url.pathname === "/")) {
    url.pathname = "/" + language + url.pathname;
    location.replace(url.href);
    return;
  }
  document.documentElement.lang = language;
  const normalize = value => value.replace(/\s+/g, " ").trim();
  window.itglaText = text => language !== "en" ? window["ITGLA_" + language.toUpperCase()]?.[normalize(text)] || text : text;
  if (language !== "en") document.write('<script src="/locale-' + language + '.js"><\/script>');

  document.addEventListener("DOMContentLoaded", () => {
    const header = document.querySelector(".site-header") || document.querySelector("header");
    const selector = document.createElement("label");
    selector.className = "language-picker";
    const label = document.createElement("span");
    label.textContent = ({ de: "Sprache", fr: "Langue" })[language] || "Language";
    const select = document.createElement("select");
    select.setAttribute("aria-label", "Language / Sprache / Langue");
    for (const [value, name] of [["en", "English"], ["de", "Deutsch"], ["fr", "Français"]]) {
      const option = document.createElement("option");
      option.value = value; option.textContent = name; select.append(option);
    }
    select.value = language;
    select.addEventListener("change", () => {
      let stored = false;
      try { localStorage.setItem(key, select.value); stored = localStorage.getItem(key) === select.value; } catch { /* URL fallback below. */ }
      const target = new URL(location.href);
      const path = target.pathname.replace(/^\/(de|fr)(?=\/)/, "");
      target.pathname = select.value === "en" ? path : "/" + select.value + path;
      target.searchParams.delete("lang");
      if (!stored) target.searchParams.set("lang", select.value);
      location.assign(target.href);
    });
    selector.append(label, select);
    if (header) header.append(selector);
    else document.body.prepend(selector);

    // Translate asynchronously inserted UI labels, but never inputs, code or user content.
    const translate = node => {
      if (node.nodeType === Node.TEXT_NODE) {
        if (node.parentElement?.closest("script,style,code,pre,textarea,[data-user-content],.account-email,.server-name")) return;
        const source = node.nodeValue;
        const translated = window.itglaText(source);
        if (translated !== source && normalize(source) !== translated) {
          node.nodeValue = source.replace(/\S[\s\S]*\S|\S/, translated);
        }
      } else if (node.nodeType === Node.ELEMENT_NODE) {
        if (node.matches("[data-user-content]")) return;
        for (const attribute of ["aria-label", "title", "placeholder"]) {
          if (node.hasAttribute(attribute)) {
            const value = node.getAttribute(attribute);
            const translated = window.itglaText(value);
            if (translated !== value) node.setAttribute(attribute, translated);
          }
        }
        for (const child of node.childNodes) translate(child);
      }
    };
    if (language !== "en") {
      translate(document.body);
      new MutationObserver(records => {
        for (const record of records) {
          if (record.type === "characterData") translate(record.target);
          else for (const node of record.addedNodes) translate(node);
        }
      }).observe(document.body, { childList: true, subtree: true, characterData: true });
    }
    // Preserve explicit English in storage-disabled browsers on subsequent navigation.
    if (requested === "en") {
      for (const link of document.querySelectorAll('a[href]')) {
        const destination = new URL(link.href, location.href);
        if (destination.origin === location.origin && (destination.pathname === "/" || /\.html$/.test(destination.pathname))) {
          destination.searchParams.set("lang", "en"); link.href = destination.href;
        }
      }
    }
  });
})();
