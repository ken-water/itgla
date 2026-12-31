const { test, expect } = require("@playwright/test");
const url = `http://127.0.0.1:${process.env.ITGLA_OPS_FIXTURE_PORT || "4178"}/`;
const token = "#token=browser-fixture-token-only";

for (const [language, heading] of [["en", "Infrastructure operations"], ["de", "Infrastruktur verwalten"], ["fr", "Gérer votre infrastructure"]]) {
  test(`operations ${language}: authenticated console, layout, task review and preserved user content`, async ({ page }) => {
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.setViewportSize({ width: 390, height: 900 });
    await page.goto(url + "?lang=" + language + token);
    await expect(page.locator("h1")).toHaveText(heading);
    await expect(page.locator("#profile-list")).toContainText("Fixture server");
    await expect(page.locator("#profile-list")).toContainText("Settings");
    await expect(page.locator("#task-list")).toContainText("Fixture deploy");
    await page.screenshot({ path: `../output/operations-20261231/operations-${language}-390.png`, animations: "disabled" });
    await expect(page).not.toHaveURL(/token=/);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBeTruthy();
    await page.reload();
    await expect(page.locator("#task-list")).toContainText("Fixture deploy");
    await page.setViewportSize({ width: 1440, height: 900 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBeTruthy();
    await page.screenshot({ path: `../output/operations-20261231/operations-${language}-1440.png`, animations: "disabled" });
    expect(errors).toEqual([]);
  });
}

test("operations denies unauthenticated API and keeps command output as inert text", async ({ page, request }) => {
  expect((await request.get(url + "api/state")).status()).toBe(403);
  await page.goto(url + "?lang=fr" + token);
  await expect(page.locator("#profile-list")).toContainText("Fixture server");
  await page.route("**/api/containers", route => route.fulfill({ json: { containers: [{ ID: "abc123", Names: "<img src=x onerror=alert(1)>", Image: "fixture", Status: "running" }] } }));
  await page.route("**/api/logs", route => route.fulfill({ json: { output: "<script>window.fixtureXSS=true</script>" } }));
  await page.locator("#list-containers").click();
  await expect(page.locator("#container-list")).toContainText("<img src=x onerror=alert(1)>");
  expect(await page.locator("#container-list img").count()).toBe(0);
  await page.locator("#container-list").getByRole("button", { name: "Afficher les journaux" }).click();
  await expect(page.locator("#container-output")).toContainText("<script>");
  expect(await page.evaluate(() => window.fixtureXSS)).toBeUndefined();
});

test("operations language switching preserves command drafts", async ({ page }) => {
  await page.goto(url + "?lang=en" + token);
  await page.locator('textarea[name="command"]').fill("echo 'Settings remain user data'");
  await page.locator("#language").selectOption("fr");
  await expect(page.locator("h1")).toHaveText("Gérer votre infrastructure");
  await expect(page.locator('textarea[name="command"]')).toHaveValue("echo 'Settings remain user data'");
  await page.locator("#language").selectOption("de");
  await expect(page.locator('textarea[name="command"]')).toHaveValue("echo 'Settings remain user data'");
});
