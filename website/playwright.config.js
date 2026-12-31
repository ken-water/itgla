const { defineConfig } = require("@playwright/test");

const port = Number.parseInt(process.env.ITGLA_TEST_PORT || "4183", 10);
const adminPort = Number.parseInt(process.env.ITGLA_ADMIN_FIXTURE_PORT || "4174", 10);
const opsPort = Number.parseInt(process.env.ITGLA_OPS_FIXTURE_PORT || "4178", 10);

module.exports = defineConfig({
  workers: Number.parseInt(process.env.PLAYWRIGHT_WORKERS || "2", 10),
  testDir: "./tests",
  outputDir: "./test-results",
  reporter: "line",
  use: {
    baseURL: process.env.ITGLA_TEST_BASE_URL || `http://127.0.0.1:${port}`,
    browserName: "chromium",
  },
  webServer: [
    {
      command: `python3 -m http.server ${port} --bind 127.0.0.1`,
      url: `http://127.0.0.1:${port}/`,
      timeout: 120000,
      reuseExistingServer: true,
    },
    {
      command: "node tests/admin-fixture.mjs",
      url: `http://127.0.0.1:${adminPort}/admin`,
      timeout: 120000,
      reuseExistingServer: true,
    },
    {
      command: "python ../operations/browser_fixture.py",
      url: `http://127.0.0.1:${opsPort}/`,
      timeout: 120000,
      reuseExistingServer: false,
    },
  ],
});
