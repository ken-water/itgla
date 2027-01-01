import fs from "node:fs/promises";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { adminCredentialRedirect } from "../../server/analytics/lib.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../server/analytics/web");
const sessionCookie = "itgla_admin_session=test-session";
const fixtures = {
  "/admin/api/download-platforms": {
    summary: [
      {platform:"Windows",architecture:"x86_64",format:"exe",downloads:12,failures:1,partials:2,cancelled:0},
      {platform:"macOS",architecture:"ARM64",format:"dmg",downloads:4,failures:0,partials:0,cancelled:1},
      {platform:"Linux",architecture:"x86_64",format:"deb",downloads:6,failures:0,partials:0,cancelled:0},
    ],
    daily: [{day:new Date().toISOString().slice(0,10),platform:"Windows",architecture:"x86_64",format:"exe",downloads:12,failures:1,partials:2,cancelled:0}],
  },
  "/admin/api/client-updates": {days:30,summary:[],versions:[],daily:[]},
  "/admin/api/overview": { days: 30, page_views: 1284, unique_visitors: 462, downloads: 87, download_page_views: 381, download_failures: 3, errors: 3, latest_event_at: "2026-09-23T14:25:00Z" },
  "/admin/api/daily": [
    { day: "2026-09-20", page_views: 318, unique_visitors: 126, downloads: 18, download_page_views: 40, download_page_visitors: 25, successful_visitors: 10, download_failures: 2, errors: 1 },
    { day: "2026-09-21", page_views: 402, unique_visitors: 143, downloads: 24, download_page_views: 45, download_page_visitors: 30, successful_visitors: 12, download_failures: 1, errors: 0 },
    { day: "2026-09-22", page_views: 564, unique_visitors: 193, downloads: 45, download_page_views: 50, download_page_visitors: 35, successful_visitors: 20, download_failures: 0, errors: 2 },
  ],
  "/admin/api/countries": {
    summary: [
      { country: "United States", page_views: 620, unique_visitors: 212 },
      { country: "Germany", page_views: 180, unique_visitors: 72 },
    ],
    daily: [
      { day: "2026-09-20", country: "United States", page_views: 120, unique_visitors: 44 },
      { day: "2026-09-20", country: "Germany", page_views: 32, unique_visitors: 12 },
      { day: "2026-09-21", country: "United States", page_views: 180, unique_visitors: 62 },
      { day: "2026-09-21", country: "Germany", page_views: 51, unique_visitors: 20 },
    ],
  },
  "/admin/api/pages": [
    { path: "/", page_views: 711, unique_visitors: 322 },
    { path: "/downloads.html", page_views: 381, unique_visitors: 211 },
  ],
  "/admin/api/events": [
    { occurred_at: "2026-09-25T14:25:00Z", event_name: "download", path: "/downloads/v0.2.2/itgla.zip", status_code: 200, referrer: "https://itgla.com/downloads.html" },
    { occurred_at: "2026-09-23T14:23:00Z", event_name: "page_view", path: "/", status_code: 200, referrer: "-" },
  ],
  "/admin/api/downloads": {
    summary: { page_visitors: 211, successful_visitors: 87, no_download_visitors: 124, failures: 3, failed_visitors: 2 },
    events: [
      { occurred_at: "2026-09-25T14:25:00Z", event_name: "download_success", path: "/downloads/v0.2.2/itgla.zip", status_code: 200, bytes_sent: 1200, referrer: "https://itgla.com/downloads.html", user_agent: "Example Browser" },
    ],
  },
  "/admin/api/download-countries": {
    summary: [
      { country: "United States", downloads: 42, failures: 1 },
      { country: "Germany", downloads: 18, failures: 0 },
    ],
    daily: [
      { day: "2026-09-20", country: "United States", downloads: 8, failures: 0 },
      { day: "2026-09-20", country: "Germany", downloads: 3, failures: 0 },
      { day: "2026-09-21", country: "United States", downloads: 12, failures: 1 },
      { day: "2026-09-21", country: "Germany", downloads: 6, failures: 0 },
    ],
  },
  "/admin/api/errors": [
    { occurred_at: "2026-09-24T14:23:00Z", event_name: "page_error", path: "/missing.html", method: "GET", status_code: 404, bytes_sent: 162, referrer: "-", user_agent: "Mozilla/5.0" },
  ],
  "/admin/api/feedback": [
    { id: 1, message: "Please add a keyboard shortcut.", reply_email: "user@example.com", email_status: "sent", created_at: "2026-09-25T14:25:00Z", read_at: null },
  ],
};

function json(response, status, body, headers = {}) {
  response.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store", ...headers });
  response.end(JSON.stringify(body));
}

const server = http.createServer(async (request, response) => {
  const url = new URL(request.url, "http://127.0.0.1:4174");
  if (adminCredentialRedirect(url)) {
    response.writeHead(303, { Location: "/admin", "Cache-Control": "no-store" });
    return response.end();
  }
  if (request.method === "POST" && url.pathname === "/admin/api/login") {
    let body = "";
    for await (const chunk of request) body += chunk;
    let credentials;
    try { credentials = JSON.parse(body || "{}"); }
    catch { return json(response, 401, { message: "Incorrect username or password." }); }
    if (credentials.username !== "admin" || credentials.password !== "test-password") return json(response, 401, { message: "Incorrect username or password." });
    return json(response, 200, { status: "ok" }, { "Set-Cookie": `${sessionCookie}; Path=/admin; HttpOnly; SameSite=Strict` });
  }
  if (request.method === "POST" && url.pathname === "/admin/api/refresh") {
    const authenticated = String(request.headers.cookie || "").includes(sessionCookie);
    return json(response, authenticated ? 200 : 401, authenticated ? { status: "ok", computed_at: new Date().toISOString() } : { message: "Administrator sign-in required." });
  }
  if (request.method === "POST" && url.pathname === "/admin/api/logout") return json(response, 200, { status: "ok" }, { "Set-Cookie": "itgla_admin_session=; Path=/admin; Max-Age=0; HttpOnly; SameSite=Strict" });
  const authenticated = String(request.headers.cookie || "").includes(sessionCookie);
  if (url.pathname === "/admin/api/me") return json(response, 200, { authenticated, username: authenticated ? "admin" : null });
  if (url.pathname === "/admin/api/download-events-page") {
    const events = fixtures["/admin/api/downloads"].events.map((row, index) => ({ ...row, id: String(index + 1) }));
    return authenticated ? json(response, 200, { events, next_cursor: null }) : json(response, 401, { message: "Administrator sign-in required." });
  }
  if (url.pathname === "/admin/api/download-summary" || url.pathname === "/admin/api/download-events") {
    const data = fixtures["/admin/api/downloads"];
    return authenticated ? json(response, 200, url.pathname.endsWith("summary") ? data.summary : data.events) : json(response, 401, { message: "Administrator sign-in required." });
  }
  const fixtureKey = Object.keys(fixtures).find((key) => url.pathname === key);
  if (fixtureKey) {
    const headers = ["overview", "daily", "countries", "download-countries", "pages", "events", "download-summary", "errors"].includes(url.pathname.split("/").at(-1))
      ? { "X-Analytics-Computed-At": new Date().toISOString() } : {};
    return authenticated ? json(response, 200, fixtures[fixtureKey], headers) : json(response, 401, { message: "Administrator sign-in required." });
  }

  const assets = {
    "/admin": ["admin.html", "text/html; charset=utf-8"],
    "/admin/": ["admin.html", "text/html; charset=utf-8"],
    "/admin/admin.css": ["admin.css", "text/css; charset=utf-8"],
    "/admin/admin.js": ["admin.js", "text/javascript; charset=utf-8"],
    "/admin/chart.umd.min.js": ["chart.umd.min.js", "text/javascript; charset=utf-8"],
    "/admin/feedback.js": ["feedback-admin.js", "text/javascript; charset=utf-8"],
  };
  const asset = assets[url.pathname];
  if (!asset) return json(response, 404, { message: "Not found." });
  response.writeHead(200, { "Content-Type": asset[1], "Cache-Control": "no-store", "Content-Security-Policy": "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'" });
  response.end(await fs.readFile(path.join(root, asset[0])));
});

const fixturePort = Number.parseInt(process.env.ITGLA_ADMIN_FIXTURE_PORT || "4174", 10);
server.listen(fixturePort, "127.0.0.1");
