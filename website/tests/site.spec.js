const { expect, test } = require("@playwright/test");

const viewports = [
  { name: "mobile", width: 390, height: 844 },
  { name: "tablet", width: 768, height: 1024 },
  { name: "desktop", width: 1440, height: 900 },
];

for (const viewport of viewports) {
  test(`homepage is usable at ${viewport.name}`, async ({ page }) => {
    const consoleErrors = [];
    page.on("console", (message) => {
      if (message.type() === "error") consoleErrors.push(message.text());
    });

    await page.setViewportSize(viewport);
    await page.goto("/");

    await expect(page.locator("h1")).toHaveText("IT in a glance.");
    await expect(page.locator(".hero-lead")).toHaveText("Find the service. Take the next step.");
    await expect(page.getByRole("link", { name: "Download current release", exact: true }).first()).toBeVisible();
    await expect(page.getByRole("link", { name: /All platforms & checksums/ }).first()).toBeVisible();
    await expect(page.locator(".hero-product img")).toHaveJSProperty("naturalWidth", 1100);
    await expect(page.locator(".hero-product img")).toHaveAttribute("src", "/assets/itgla-overview-preview-20261122.webp");
    await expect(page.locator(".hero-product img")).toHaveAttribute("alt", /ITGLA desktop/);
    await expect(page.locator(".release-line")).toContainText("Free local desktop");
    await expect(page.locator(".hero-note")).toContainText("Python 3.10+ and OpenSSH");
    await expect(page.locator(".ops-preview-note")).toContainText("not a product screenshot");
    await expect(page.locator(".nav-login")).toHaveText("Log in");
    await expect(page.locator(".nav-signup")).toHaveText("Sign up");
    await expect(page.getByRole("heading", { name: "Import your table" })).toBeHidden();
    await page.getByText("Starting from a spreadsheet?", { exact: true }).click();
    await expect(page.getByRole("heading", { name: "Import your table" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Sort and filter" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Copy exactly" })).toBeVisible();
    await expect(page.locator(".manual-boundary")).toContainText("does not scan servers");
    await expect(page.locator(".coverage-list article")).toHaveCount(3);
    await expect(page.locator(".coverage-list")).toBeHidden();
    await page.getByText("Explore services, domains and relationships", { exact: true }).click();
    await expect(page.locator(".coverage-list")).toBeVisible();
    await page.locator(".connection-example img").scrollIntoViewIfNeeded();
    await expect(page.locator(".connection-example img")).toHaveJSProperty("complete", true);
    if (viewport.width <= 560) {
      expect(await page.locator(".connection-example img").evaluate(image => new URL(image.currentSrc).pathname)).toBe("/assets/itgla-connection-chain.svg");
    } else {
      await expect(page.locator(".connection-example img")).toHaveJSProperty("naturalWidth", 1400);
    }
    await expect(page.locator(".connection-example img")).toHaveAttribute("src", "/assets/itgla-connections-preview-20261122.webp");
    await expect(page.locator(".connection-example img")).toHaveAttribute("alt", /color-coded.*relationship types/s);
    await expect(page.locator(".tour-steps")).toContainText("Choose View");

    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow).toBeLessThanOrEqual(0);
    expect(consoleErrors).toEqual([]);
  });
}

test("download page exposes current verified artifacts", async ({ page, request }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/downloads.html");

  await expect(page.getByRole("heading", { name: "Download ITGLA v0.6.7" })).toBeVisible();
  await expect(page.locator('script[type="application/ld+json"]')).toHaveCount(1);
  await expect(page.locator('link[href^="/marketing.css?v="]')).toHaveAttribute(
    "href",
    "/marketing.css?v=20261112-auth-nav-r2",
  );
  await expect(page.locator(".platform-card")).toHaveCount(3);
  await expect(page.locator("#macos")).toContainText("Apple silicon");
  await expect(page.locator("#macos")).toContainText("Intel");
  await expect(page.locator("#windows")).toContainText(/EXE · \d+(?:\.\d+)? MB/);
  await expect(page.locator(".verify-guides details[open]")).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Download EXE" })).toHaveAttribute(
    "href",
    "https://itgla.com/downloads/v0.6.7/itgla-v0.6.7-windows-x86_64-setup.exe",
  );

  for (const name of ["Download ZIP", "Download DEB", "Download RPM", "Download AppImage", "Download Apple silicon DMG", "Download Intel DMG", "Download sha256sums"]) {
    await expect(page.getByRole("link", { name, exact: true })).toBeVisible();
  }
  await expect(page.getByRole("link", { name: /View full release notes/ })).toHaveAttribute(
    "href",
    "/release-notes.html",
  );
  await page.goto("/release-notes.html");
  await expect(page.getByRole("heading", { name: "Release notes" })).toBeVisible();
  await expect(page.getByText("v0.6.6 · November 29, 2026").first()).toBeVisible();
  await expect(page.getByText("v0.3.29 · October 18, 2026")).toBeVisible();
  await expect(page.getByText("v0.3.28 · October 18, 2026")).toBeVisible();
  await expect(page.getByText("v0.0.1 · September 19, 2026")).toBeVisible();

  const artifacts = [
    "itgla-v0.6.7-windows-x86_64-setup.exe",
    "itgla-v0.6.7-windows-x86_64.zip",
    "itgla-v0.6.7-linux-x86_64.deb",
    "itgla-v0.6.7-linux-x86_64.rpm",
    "itgla-v0.6.7-linux-x86_64.AppImage",
    "itgla-v0.6.6-macos-arm64.dmg",
    "itgla-v0.6.6-macos-x86_64.dmg",
    "sha256sums",
  ];
  for (const artifact of artifacts) {
    const response = await request.head(`${process.env.ITGLA_RELEASE_ORIGIN || ""}/downloads/v${artifact.includes("macos") ? "0.6.6" : "0.6.7"}/${artifact}`);
    expect(response.ok(), `${artifact} should be downloadable`).toBeTruthy();
    expect(Number(response.headers()["content-length"] ?? 0), `${artifact} should not be empty`).toBeGreaterThan(0);
  }

  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
});

for (const viewport of [
  { name: "mobile", width: 390, height: 844 },
  { name: "desktop", width: 1440, height: 900 },
]) {
  test(`download page sections and shared footer align at ${viewport.name}`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.goto("/downloads.html");
    const geometry = await page.evaluate(() => {
      const main = document.querySelector(".downloads-main").getBoundingClientRect();
      const notes = document.querySelector(".release-notes").getBoundingClientRect();
      const footer = document.querySelector(".site-footer").getBoundingClientRect();
      return { mainWidth: main.width, notesWidth: notes.width, gap: footer.top - notes.bottom };
    });
    expect(Math.abs(geometry.notesWidth - geometry.mainWidth)).toBeLessThanOrEqual(1);
    expect(geometry.gap).toBeLessThanOrEqual(40);
    await expect(page.locator(".site-footer .footer-slogan")).toHaveText("IT in a glance.");
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  });
}

test("shared footer geometry stays consistent across the site", async ({ page }) => {
  const pages = [
    "/", "/400.html", "/403.html", "/404.html", "/500.html", "/502.html", "/503.html", "/504.html",
    "/account.html", "/cookies.html", "/custom-server-fields.html", "/downloads.html", "/feedback.html",
    "/getting-started.html", "/import-server-inventory.html", "/legal.html", "/local-first-server-inventory.html",
    "/plans.html", "/privacy.html", "/refund.html", "/release-notes.html", "/server-inventory-example.html",
    "/server-inventory.html", "/server-spreadsheet-alternative.html", "/signin.html",
  ];
  await page.setViewportSize({ width: 390, height: 844 });
  let sharedStyle;
  for (const path of pages) {
    await page.goto(path);
    await expect(page.locator(".nav-login")).toHaveText("Log in");
    await expect(page.locator(".nav-signup")).toHaveText("Sign up");
    await expect(page.locator('link[href^="/styles.css?v="]')).toHaveAttribute(
      "href",
      "/styles.css?v=20261112-auth-nav-r2",
    );
    const style = await page.locator(".site-footer").evaluate((footer) => {
      const computed = getComputedStyle(footer);
      return {
        padding: computed.padding,
        marginTop: computed.marginTop,
        backgroundColor: computed.backgroundColor,
        gridTemplateColumns: computed.gridTemplateColumns,
      };
    });
    expect(style.marginTop, `${path} footer top gap`).toBe("0px");
    if (!sharedStyle) sharedStyle = style;
    expect(style, `${path} footer style`).toEqual(sharedStyle);
  }
});

test("free capability table fits both mobile and desktop", async ({ page }) => {
  for (const viewport of [{ width: 390, height: 844 }, { width: 1440, height: 900 }]) {
    await page.setViewportSize(viewport);
    await page.goto("/plans.html");
    const table = page.getByRole("table");
    const bounds = await table.boundingBox();
    expect(bounds.x).toBeGreaterThanOrEqual(0);
    expect(bounds.x + bounds.width).toBeLessThanOrEqual(viewport.width + 1);
    await expect(page.getByRole("columnheader", { name: "Included", exact: true })).toBeVisible();
  }
});

test("footer slogan sits beside the brand and platform icons render cleanly", async ({ page }) => {
  for (const width of [390, 768, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/downloads.html");
    const geometry = await page.locator(".site-footer").evaluate((footer) => {
      const box = (selector) => { const r = footer.querySelector(selector).getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, center: r.top + r.height / 2 }; };
      return { brand: box(".footer-brand"), slogan: box(".footer-slogan"), nav: box("nav") };
    });
    expect(geometry.slogan.left).toBeGreaterThanOrEqual(geometry.brand.right);
    expect(Math.abs(geometry.slogan.center - geometry.brand.center)).toBeLessThanOrEqual(1);
    await expect(page.locator(".site-footer .copyright")).toHaveCount(0);
    if (width > 820) expect(geometry.nav.left).toBeGreaterThanOrEqual(geometry.slogan.right);
    for (const icon of await page.locator(".platform-icon").all()) {
      await expect.poll(() => icon.evaluate((image) => image.naturalWidth)).toBeGreaterThan(0);
      await expect(icon).toHaveAttribute("alt", "");
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  }
});

test("secondary documents render", async ({ page }) => {
  for (const path of [
    "/privacy.html",
    "/legal.html",
    "/refund.html",
    "/cookies.html",
    "/server-inventory.html",
    "/import-server-inventory.html",
    "/custom-server-fields.html",
    "/server-spreadsheet-alternative.html",
    "/local-first-server-inventory.html",
    "/server-inventory-example.html",
    "/plans.html",
    "/getting-started.html",
    "/release-notes.html",
  ]) {
    const response = await page.goto(path);
    expect(response?.ok()).toBeTruthy();
    await expect(page.locator("h1")).toBeVisible();
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow).toBeLessThanOrEqual(0);
  }
});

test("product content exposes structured-data and GEO entry points", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "A direct answer before you download." })).toBeVisible();
  await expect(page.locator('script[type="application/ld+json"]')).toHaveCount(2);
  await page.goto("/import-server-inventory.html");
  await expect(page.getByRole("heading", { name: "Import a server inventory from Excel or CSV" })).toBeVisible();
  await page.goto("/server-inventory-example.html");
  await expect(page.locator("table")).toHaveCount(2);
  await expect(page.locator("table").first()).toBeVisible();
  await page.locator(".policy-table").first().focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => page.locator(".policy-table").first().evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  await page.goto("/");
  await page.locator(".feedback-disclosure summary").click();
  await expect(page.locator("#feedback-form")).toBeVisible();
});

test("homepage feedback supports keyboard disclosure and recovery", async ({ page }) => {
  let attempts = 0;
  await page.route("**/api/feedback", async (route) => {
    attempts += 1;
    await route.fulfill({
      status: attempts === 1 ? 503 : 200,
      contentType: "application/json",
      body: JSON.stringify(attempts === 1 ? { message: "Please try again shortly." } : { ok: true }),
    });
  });
  await page.goto("/");
  const disclosure = page.locator(".feedback-disclosure summary");
  await disclosure.focus();
  await page.keyboard.press("Enter");
  await page.getByLabel("Feedback", { exact: true }).fill("Please add a service screenshot.");
  const submit = page.getByRole("button", { name: "Send feedback" });
  await submit.click();
  await expect(page.locator("#feedback-status")).toHaveText("Please try again shortly.");
  await expect(page.getByLabel("Feedback", { exact: true })).toHaveValue("Please add a service screenshot.");
  await expect(submit).toBeEnabled();
  await submit.click();
  await expect(page.locator("#feedback-status")).toContainText("your feedback was received");
  await expect(page.getByLabel("Feedback", { exact: true })).toHaveValue("");
  expect(attempts).toBe(2);
});

test("login and signup remain optional along the desktop download journey", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("link", { name: "Log in" })).toHaveAttribute("href", "/signin.html");
  await expect(page.getByRole("link", { name: "Sign up" })).toHaveAttribute("href", "/signin.html?mode=signup");
  await page.getByRole("link", { name: /All platforms & checksums/ }).first().click();
  await expect(page.locator(".download-reassurance")).toContainText("No desktop account");
  await page.getByRole("link", { name: "Sign up" }).click();
  await expect(page.locator(".account-boundary")).toContainText("does not sync your desktop inventory");
  await page.getByRole("link", { name: "Download the desktop app" }).click();
  await expect(page.getByRole("heading", { name: "Download ITGLA v0.6.7" })).toBeVisible();
});

test("download platform anchors and verification instructions are usable", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await page.goto("/downloads.html");
  await page.getByRole("link", { name: "macOS", exact: true }).click();
  await expect(page).toHaveURL(/#macos$/);
  await expect(page.locator("#mac-intel")).toContainText("Intel processor");
  await page.locator("#windows .inline-guide").click();
  await expect(page.locator("#verify-windows")).toHaveAttribute("open", "");
  await expect(page.locator("#verify-windows code").first()).toContainText("Get-FileHash");
  await expect(page.locator("#verify-linux pre")).toContainText("--ignore-missing");
  await expect(page.locator("#verify-macos pre")).toContainText("shasum -a 256");
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBe(0);
});

test("compliance disclosures match current behavior", async ({ page }) => {
  await page.goto("/privacy.html");
  await expect(page.getByRole("heading", { name: "Privacy Policy" })).toBeVisible();
  await expect(page.getByText("no account system, cloud sync", { exact: false })).toBeVisible();

  await page.goto("/refund.html");
  await expect(page.getByText("does not accept payments", { exact: false })).toBeVisible();

  await page.goto("/cookies.html");
  await expect(page.getByText("itgla_admin_session", { exact: true })).toBeVisible();
  await expect(page.getByText("do not set analytics, advertising", { exact: false })).toBeVisible();
});

test("email sign-in does not fall through to a 404", async ({ page }) => {
  await page.goto("/signin.html");
  await expect(page.locator("#email-signin-form")).toBeVisible();
  await expect(page.getByRole("link", { name: "Continue with Google" })).toHaveAttribute("href", "/auth/google/start");
  await expect(page.locator("#email-signin-form")).toHaveAttribute("id", "email-signin-form");
  await page.goto("/signin.html?mode=signup");
  await expect(page.getByRole("heading", { name: "Create your ITGLA account" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Continue with email" })).toBeVisible();
});

test("LLM discovery covers every sitemap page", async ({ request }) => {
  const sitemap = await request.get("/sitemap.xml");
  const llms = await request.get("/llms.txt");
  expect(sitemap.ok()).toBeTruthy();
  expect(llms.ok()).toBeTruthy();
  const sitemapPages = [...(await sitemap.text()).matchAll(/<loc>(.*?)<\/loc>/g)].map((match) => match[1]).sort();
  const llmsText = await llms.text();
  const llmsPages = [...new Set([...llmsText.matchAll(/https:\/\/itgla\.com\/[^\s]*/g)].map((match) => match[0]).filter((url) => !url.endsWith("/sitemap.xml") && !url.endsWith("/release.json")))].sort();
  expect(llmsPages).toEqual(sitemapPages);
  expect(llmsText).toContain("https://github.com/ken-water/itgla");
});

for (const viewport of viewports) {
  test(`both Mac architectures are usable at ${viewport.name}`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.goto("/downloads.html");
    for (const [label, arch] of [["Apple silicon", "arm64"], ["Intel", "x86_64"]]) {
      await expect(page.getByRole("heading", { name: `macOS 14+ \u00b7 ${label}`, exact: true })).toBeVisible();
      await expect(page.getByRole("link", { name: `Download ${label} DMG`, exact: true })).toHaveAttribute("href", `https://itgla.com/downloads/v0.6.6/itgla-v0.6.6-macos-${arch}.dmg`);
    }
    const downloads = page.locator(".package-row a");
    await expect(downloads).toHaveCount(7);
    const firstSize = await downloads.first().boundingBox();
    for (const link of await downloads.all()) {
      await expect(link).toHaveClass(/button (button-dark|button-light)/);
      const size = await link.boundingBox();
      expect(size.height).toBeGreaterThanOrEqual(44);
      expect(Math.abs(size.height - firstSize.height)).toBeLessThanOrEqual(1);
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
  });
}
