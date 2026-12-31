const { test, expect } = require("@playwright/test");

for (const locale of ["de-DE", "de-AT", "de-CH"]) {
  test(`detects ${locale} and preserves query/hash`, async ({ browser, baseURL }) => {
    const context = await browser.newContext({ locale, baseURL });
    const page = await context.newPage();
    await page.goto("/?campaign=test#features");
    await expect(page).toHaveURL(/\/de\/\?campaign=test#features$/);
    await expect(page.locator("html")).toHaveAttribute("lang", "de");
    await expect(page.locator("h1")).toHaveText("IT auf einen Blick.");
    await expect(page.getByRole("combobox", { name: "Language / Sprache / Langue" })).toHaveValue("de");
    await context.close();
  });
}

test("manual English survives reload, navigation and a new tab", async ({ browser, baseURL }) => {
  const context = await browser.newContext({ locale: "de-DE", baseURL });
  const page = await context.newPage();
  await page.goto("/");
  await page.getByRole("combobox", { name: "Language / Sprache / Langue" }).selectOption("en");
  await expect(page).toHaveURL(baseURL + "/");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  const next = await context.newPage();
  await next.goto("/downloads.html");
  await expect(next).toHaveURL(baseURL + "/downloads.html");
  await expect(next.locator("html")).toHaveAttribute("lang", "en");
  await context.close();
});

test("manual German persists for an English browser", async ({ page, context }) => {
  await page.goto("/");
  await page.getByRole("combobox", { name: "Language / Sprache / Langue" }).selectOption("de");
  await expect(page).toHaveURL(/\/de\/$/);
  await page.goto("/plans.html");
  await expect(page).toHaveURL(/\/de\/plans.html$/);
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  expect(await page.evaluate(() => localStorage.getItem("itgla.language"))).toBe("de");
  const next = await context.newPage();
  await next.goto("/");
  await expect(next).toHaveURL(/\/de\/$/);
});

test("detects French browser preference and remembers a manual French choice", async ({ browser, baseURL }) => {
  const context = await browser.newContext({ locale: "fr-CA", baseURL });
  const page = await context.newPage();
  await page.goto("/?campaign=test#features");
  await expect(page).toHaveURL(/\/fr\/\?campaign=test#features$/);
  await expect(page.locator("html")).toHaveAttribute("lang", "fr");
  await expect(page.locator("h1")).toHaveText("Votre informatique, en un coup d’œil.");
  await expect(page.getByRole("combobox", { name: "Language / Sprache / Langue" })).toHaveValue("fr");
  await page.getByRole("combobox", { name: "Language / Sprache / Langue" }).selectOption("en");
  await expect(page).toHaveURL(/\/\?campaign=test#features$/);
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  const next = await context.newPage();
  await next.goto("/plans.html");
  await expect(next.locator("html")).toHaveAttribute("lang", "en");
  await context.close();
});

test("explicit French shareable URL and manual French override", async ({ browser, baseURL }) => {
  const context = await browser.newContext({ locale: "de-DE", baseURL });
  const page = await context.newPage();
  await page.goto("/fr/security.html");
  await expect(page.locator("html")).toHaveAttribute("lang", "fr");
  await expect(page.locator('link[rel="canonical"]')).toHaveAttribute("href", "https://itgla.com/fr/security.html");
  await page.getByRole("combobox", { name: "Language / Sprache / Langue" }).selectOption("fr");
  await expect(page).toHaveURL(/\/fr\/security.html$/);
  await context.close();
});

test("non-German defaults to English and direct German URLs are shareable", async ({ browser, baseURL }) => {
  const context = await browser.newContext({ locale: "es-ES", baseURL });
  const page = await context.newPage();
  await page.goto("/");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await page.goto("/de/security.html");
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  await expect(page.locator('link[rel="canonical"]')).toHaveAttribute("href", "https://itgla.com/de/security.html");
  await expect(page.locator('link[hreflang="en"]')).toHaveAttribute("href", "https://itgla.com/security.html");
  await context.close();
});

test("storage disabled still permits an English choice and navigation", async ({ browser, baseURL }) => {
  const context = await browser.newContext({ locale: "de-DE", baseURL });
  await context.addInitScript(() => Object.defineProperty(window, "localStorage", { get() { throw new Error("disabled"); } }));
  const page = await context.newPage();
  await page.goto("/");
  await page.getByRole("combobox", { name: "Language / Sprache / Langue" }).selectOption("en");
  await expect(page).toHaveURL(/\?lang=en$/);
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  const download = page.locator('a[href*="downloads.html"]').first();
  await expect(download).toHaveAttribute("href", /lang=en/);
  await download.click();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await context.close();
});

for (const width of [390, 768, 1440]) {
  test(`German homepage at ${width}px preserves downloads and accessibility`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto("/de/");
    await expect(page.getByRole("combobox", { name: "Language / Sprache / Langue" })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBeTruthy();
    expect(await page.locator('a[href*="/downloads/"]').count()).toBeGreaterThan(0);
    expect(await page.locator('a[href^="/de/downloads/"]').count()).toBe(0);
    await expect(page.locator(".nav-login")).toHaveText("Anmelden");
    expect(errors).toEqual([]);
  });
}

test("German account labels never translate saved names or tags", async ({ page }) => {
  await page.route("**/auth/me", route => route.fulfill({ json: { authenticated: true, email: "ops@example.com" } }));
  await page.route("**/api/workspace/servers", route => route.fulfill({ json: [
    { id: 1, name: "Settings", tags: "Production", ip_address: "192.0.2.10", ports: "22" },
  ] }));
  await page.goto("/de/account.html");
  await expect(page.locator(".server-name")).toHaveText("Settings");
  await expect(page.locator('span[data-user-content]').filter({ hasText: /^Production$/ })).toHaveText("Production");
  await expect(page.locator('[data-edit="1"]')).toHaveText("Bearbeiten");
  await page.locator('[data-edit="1"]').click();
  await expect(page.locator('input[name="name"]')).toHaveValue("Settings");
  await expect(page.locator('input[name="tags"]')).toHaveValue("Production");
  await expect(page.locator("#form-title")).toHaveText("Server bearbeiten");
});
