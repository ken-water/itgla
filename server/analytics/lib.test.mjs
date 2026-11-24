import assert from "node:assert/strict";
import test from "node:test";
import {
  adminCredentialRedirect,
  daysFromUrl,
  eventName,
  isMeaningfulVisitor,
  parseLogLine,
  parseRequestLine,
  passwordDigest,
  safeEqual,
  sanitizeReferrer,
} from "./lib.mjs";

test("admin URLs discard credential queries without treating them as authentication", () => {
  for (const path of [
    "/admin?username=example&password=not-a-real-password",
    "/admin/?password=not-a-real-password",
    "/admin/api/login?USERNAME=example",
    "/admin?%70assword=not-a-real-password",
    "/admin?password=",
  ]) assert.equal(adminCredentialRedirect(new URL(path, "https://itgla.com")), true, path);
  for (const path of ["/admin", "/admin/", "/admin/api/overview?days=30", "/administrator?password=example", "/?username=example"]) {
    assert.equal(adminCredentialRedirect(new URL(path, "https://itgla.com")), false, path);
  }
});

test("parses request paths without query strings", () => {
  assert.deepEqual(parseRequestLine("GET /downloads.html?source=nav HTTP/2.0"), {
    method: "GET",
    path: "/downloads.html",
  });
  assert.equal(parseRequestLine("not a request"), null);
});

test("removes query parameters and fragments from referrers", () => {
  assert.equal(
    sanitizeReferrer("https://example.com/download?token=secret&utm_source=test#section"),
    "https://example.com/download",
  );
  assert.equal(sanitizeReferrer("-"), null);
  assert.equal(sanitizeReferrer("not a URL"), null);
});

test("classifies only public page, download, and error events", () => {
  assert.equal(eventName({ path: "/", contentType: "text/html", statusCode: 200 }), "page_view");
  assert.equal(eventName({ path: "/downloads/v0.6.4/itgla-v0.6.4-windows-x86_64.zip", contentType: "application/zip", statusCode: 200 }), "download_success");
  assert.equal(eventName({ path: "/downloads/v0.6.4/itgla-v0.6.4-windows-x86_64.zip", contentType: "application/zip", statusCode: 404 }), "download_failure");
  assert.equal(eventName({ path: "/downloads.html", contentType: "text/html", statusCode: 200 }), "download_page_view");
  assert.equal(eventName({ path: "/wp-login.php", contentType: "text/html", statusCode: 200 }), null);
  assert.equal(eventName({ path: "/missing-probe", contentType: "text/html", statusCode: 404 }), null);
  assert.equal(eventName({ path: "/missing", contentType: "text/html", statusCode: 404 }), null);
  assert.equal(eventName({ path: "/privacy.html", contentType: "text/html", statusCode: 404 }), "page_error");
  assert.equal(eventName({ path: "/admin/", contentType: "text/html", statusCode: 200 }), null);
  assert.equal(eventName({ path: "/styles.css", contentType: "text/css", statusCode: 200 }), null);
});

test("hashes visitor identity while retaining IP only for normal page analytics", () => {
  const event = parseLogLine(JSON.stringify({
    time: "2026-09-23T12:00:00+00:00",
    remote_addr: "203.0.113.10",
    request: "GET / HTTP/2.0",
    status: 200,
    bytes_sent: 100,
    content_type: "text/html; charset=utf-8",
    referer: "-",
    user_agent: "Example Browser",
  }), "test-salt");
  assert.equal(event.eventName, "page_view");
  assert.equal(event.visitorKey.length, 32);
  assert.equal(event.ipAddress, "203.0.113.10");
});

test("clamps reporting windows", () => {
  assert.equal(daysFromUrl(new URL("https://itgla.com/admin/api/overview?days=0")), 1);
  assert.equal(daysFromUrl(new URL("https://itgla.com/admin/api/overview?days=900")), 365);
  assert.equal(daysFromUrl(new URL("https://itgla.com/admin/api/overview?days=invalid")), 30);
});

test("download statistics separate invalid paths, metadata, checksums and package outcomes", () => {
  const path = "/downloads/v0.6.4/itgla-v0.6.4-windows-x86_64-setup.exe";
  const classify = (url, statusCode = 200, method = "GET") => eventName({ path: url, statusCode, method });
  for (const invalid of ["/downloads/.env", "/downloads/phpinfo.php", "/downloads/v0.6.4/", "/downloads/v0.6.4/%D1@G%AE", "/downloads/evil.exe", `${path}.php`]) {
    assert.equal(classify(invalid, 404), "download_probe", invalid);
    assert.equal(classify(invalid), "download_probe", invalid);
  }
  for (const name of ["windows-x86_64-setup.exe", "windows-x86_64.zip", "linux-x86_64.deb", "linux-x86_64.rpm", "linux-x86_64.AppImage", "macos-arm64.dmg", "macos-x86_64.dmg"]) {
    assert.equal(classify(`/downloads/v0.6.4/itgla-v0.6.4-${name}`), "download_success", name);
  }
  // Keep errors on well-formed missing/old packages visible.
  assert.equal(classify("/downloads/v0.3.30/itgla-v0.3.30-linux-x86_64.appimage", 404), "download_failure");
  assert.equal(classify(path, 404), "download_failure");
  assert.equal(classify(path, 502), "download_failure");
  assert.equal(classify(path, 499), "download_cancelled");
  assert.equal(classify(path, 206), "download_partial");
  assert.equal(classify(path, 304), "download_other");
  assert.equal(classify(path, 301), "download_other");
  assert.equal(classify(path, 200, "HEAD"), "download_metadata");
  assert.equal(classify(path, 404, "HEAD"), "download_metadata");
  assert.equal(classify(path, 200, "POST"), "download_probe");
  for (const checksum of ["/downloads/v0.6.4/sha256sums", "/downloads/v0.6.4/SHA256SUMS", `${path}.sha256`]) {
    assert.equal(classify(checksum), "download_checksum_success");
    assert.equal(classify(checksum, 404), "download_checksum_failure");
    assert.equal(classify(checksum, 200, "HEAD"), "download_metadata");
  }
});

test("log ingestion forwards the request method without changing event identity", () => {
  const entry = { time: "2026-11-24T06:00:00Z", remote_addr: "203.0.113.10", request: "HEAD /downloads/v0.6.4/itgla-v0.6.4-linux-x86_64.deb HTTP/2.0", status: 200, bytes_sent: 0, user_agent: "Example Browser" };
  const event = parseLogLine(JSON.stringify(entry), "test-salt");
  assert.equal(event.eventName, "download_metadata");
  assert.equal(event.method, "HEAD");
  assert.equal(event.bytesSent, 0);
  assert.equal(parseLogLine(JSON.stringify(entry), "test-salt").eventKey, event.eventKey);
});

test("filters probe clients and non-public addresses", () => {
  assert.equal(isMeaningfulVisitor({ userAgent: "Mozilla/5.0", remoteAddress: "203.0.113.10" }), true);
  assert.equal(isMeaningfulVisitor({ userAgent: "curl/8.0", remoteAddress: "203.0.113.10" }), false);
  assert.equal(isMeaningfulVisitor({ userAgent: "Mozilla/5.0 (compatible; SemrushBot/7)", remoteAddress: "203.0.113.10" }), false);
  assert.equal(isMeaningfulVisitor({ userAgent: "Mozilla/5.0", remoteAddress: "192.168.1.4" }), false);
  assert.equal(isMeaningfulVisitor({ userAgent: "", remoteAddress: "203.0.113.10" }), false);
});

test("verifies scrypt password digests using constant-time comparison", () => {
  const digest = passwordDigest("correct horse battery staple", "0123456789abcdef");
  assert.equal(safeEqual(digest, passwordDigest("correct horse battery staple", "0123456789abcdef")), true);
  assert.equal(safeEqual(digest, passwordDigest("wrong", "0123456789abcdef")), false);
});
