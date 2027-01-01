# Website release

The official website is a dependency-free static site under `website/`. Windows and Linux packages must be built locally, verified, and uploaded directly to the official website. GitHub stores source code; a GitHub Release is not a publication prerequisite. Product claims and download URLs must match the exact verified official-site artifacts. If networking fails, use the local proxy at `127.0.0.1:5670`.

## Production

- URL: `https://itgla.com`
- Host: `186.244.233.223` (shared with VeloWrite; keep separate virtual hosts and roots)
- Document root: `/var/www/itgla-site/current`
- Health check: `https://itgla.com/healthz`
- `www.itgla.com` redirects to the apex; `app.itgla.com` redirects to downloads; `api.itgla.com` returns an explicit JSON 404 because v0.2.0 has no hosted API.
- Dedicated certificate: `/etc/letsencrypt/live/itgla.com/`, covering apex, www, app, and api names.
- Product data services: none for this static/local-first release. Website analytics uses its own least-privilege PostgreSQL role/database; Redis is not required.
- Admin analytics: `https://itgla.com/admin`, backed by `itgla-analytics.service` on loopback only.
- Release owner: `ken-water`

## Desktop update manifest and optional reports

### Website, platform analytics and macOS 0.6.7 — 2027-01-01

The multilingual design/readability improvements and authenticated download platform reports were published to `/var/www/itgla-site/releases/design-platform-20270101`, with backend `/opt/itgla-analytics-releases/platform-20270101`. The final download update is `/var/www/itgla-site/releases/macos-067-20270101`. Rollback roots and backups remain under `/var/backups/itgla/platform-20270101` and `/var/backups/itgla/macos-067-20270101`; the former includes a verified custom-format analytics database backup. Existing VeloWrite service, credentials, Nginx virtual hosts, DNS and TLS were preserved.

macOS ARM64 and Intel 0.6.7 DMGs, each bundling English/German/French, were built by manual GitHub runs `53109120689` and `53109128236` from immutable source commit `26a05b8`. Both passed architecture and `hdiutil` verification. GitHub artifact archive digests, local DMG hashes and server artifact/DMG hashes matched. The official host fetched the authorized artifacts directly after local upload timeouts; credentials were transmitted only through encrypted stdin, never persisted or printed. No GitHub Release was created. Both DMGs remain unsigned and not notarized; native Mac install/use acceptance remains open.

The unified update manifest now contains all six verified installers; the portable Windows ZIP is the seventh download. The official host checked all seven against the combined `sha256sums`, HEAD-checked installer sizes and downloaded both new DMGs through public HTTPS to verify hashes. Both macOS entries now advertise 0.6.7. Historical 0.6.6 files remain available.

The Downloads analytics tab has platform, architecture and format totals plus UTC daily trends, derived from existing retained events/daily facts. Success, failure, partial and cancelled requests remain distinct. Authenticated report checks passed for 7/30/90/365 days; unauthenticated access returns 401. No schema or dependency change was needed. Local verification passed 78 browser regressions, 24 backend tests with all database integrations enabled and the Rust complete-manifest regression. Detailed receipts and logs remain in ignored `output/platform-release-20270101/`.

Only the two DMG jobs ran for this publication. Website CI now requires manual dispatch, preventing push/PR consumption of Actions quota. Windows/Linux remain local builds; only macOS DMGs use GitHub runners.

### Local Windows/Linux 0.6.7 publication — 2026-12-31

Published `v0.6.7-local-20261231-dafc100196` to `https://itgla.com/downloads.html` from locally built and verified Windows EXE/ZIP and Linux DEB/RPM/AppImage packages. No GitHub-built binary was used, and no GitHub Release was published. The mistakenly added Windows/Linux build workflow and unpublished GitHub draft were removed. Networking used the user-selected local proxy `127.0.0.1:5670`.

The candidate archive SHA-256 is `562a51f17f94a778e1752203e82e171f2303d023f222c42666bff42cedd07e12`. All 143 uploaded chunks and the reassembled archive were verified. The production root is `/var/www/itgla-site/releases/v0.6.7-local-20261231-dafc100196`; the previous root `/var/www/itgla-site/releases/de-20261218-2611df1830` and verified static backup `/var/backups/itgla/v0.6.7-local-20261231-dafc100196` remain available for rollback. All historical downloads were retained.

The desktop manifest now advertises only the four 0.6.7 Windows/Linux installer formats. The portable ZIP is also available on the download page. macOS ARM64 and Intel packages explicitly remain at 0.6.6, recorded separately in `website/macos-release.json`. The server verified all five new public downloads by fetching their actual HTTPS bytes and matching SHA-256 against `sha256sums`; all six manifest package HEAD responses and sizes passed, including both existing macOS downloads.

Local website regression: 74 passed. Locale contracts: 6 passed. SEO, footer, plan, language and platform-scoped manifest checks passed. The Rust current-manifest regression passed with the explicit four-format Windows/Linux scope. Candidate and public browser checks confirmed the French download page, German/French manual choice persistence and mobile presentation. The French mobile download page has a one-pixel layout overflow in the synthetic 390-pixel viewport; controls and text remained usable. No physical-device, native editorial or legal-review claim is added.

Nginx syntax, public health, English/German/French pages, download pages, sitemap, llms and admin entry passed. No analytics database, backend process, DNS, TLS configuration or VeloWrite vhost was changed. Detailed local receipts are in ignored `output/official-v0.6.7/` and browser captures in `output/playwright/`. Exact package sizes/hashes remain in `docs/releases/v0.6.7-packages.json`.

### English/German static-site release — 2026-12-18

Published `de-20261218-2611df1830` from the verified working-tree website artifact with content SHA-256 `2611df18304b3324c2c747f414d9efd81c3f3f17325b1442bde2698333b5b0e4` and archive SHA-256 `9e965262197a03f2a479ac861e4b65a46610cbe21b21e6d9bf5db7f8bba6193d`. The production root is `/var/www/itgla-site/releases/de-20261218-2611df1830`; previous root `/var/www/itgla-site/releases/seo-9a05ae7` is retained for rollback. A verified static backup is `/var/backups/itgla/de-20261218-2611df1830`. The separate release marker is `website-release.json`; desktop `release.json` stays byte-identical at 0.6.6. All six immutable packages returned HTTP 200 with their existing sizes. Local regression passed 67 tests; the candidate browser smoke and live HTTPS/browser checks passed in English and German. No backend restart, Nginx configuration, analytics schema, database, DNS, auth session, desktop package or download changed. The detailed receipt and browser evidence are in ignored local artifacts under `output/website-de-release/`.

On 2026-11-29 the missing public `release.json` was restored for the existing
0.6.4 release only. All six installer sizes and SHA-256 values were verified
against the actual production files and `sha256sums` before publication.
The endpoint now returns JSON with HTTP 200; package links and site health
passed post-deployment checks. This repair does not publish the pending desktop
changes or enable anonymous update reporting. The deployment receipt and
rollback location are recorded in `output/fix-20261129/manifest-deployment.json`.

For Windows/Linux-only publication, run `python scripts/sync-release-manifest.py --prepare --packages-dir <local-artifacts> --platforms windows linux --require-packages --summary "Release summary"`. Omit `--platforms` to require all six installer formats. The gate requires the complete artifact set for the explicitly selected platforms; it does not silently skip missing files. Publish `website/release.json` only after every listed package and checksum is verified on the official server. macOS downloads may remain at their previous immutable version in `website/macos-release.json`. A future or partially uploaded release must never be advertised. Keep all historical download directories. Website CI fetches existing binaries from the official website and verifies size/SHA-256; it does not build desktop packages or depend on GitHub Release assets.

Before enabling optional update reports, apply the additive `client_update_events` table/indexes from `server/analytics/schema.sql`, deploy the validated backend/admin assets and validate the exact `/api/client-events` proxy route. Keep deduplication, payload limits and 180-day retention. Rollback may leave the additive table; do not drop event data to roll back code. No deployment is included in the 2026-11-25 local implementation.

## Deploy contract

1. Verify HTML, internal links, downloads, checksums, accessibility basics, and 390x844, 768x1024, and 1440x900 layouts locally.
2. Build a candidate directory containing the website source and immutable release artifacts.
3. Copy the current production directory to a timestamped backup on the same filesystem.
4. Upload the candidate to a new directory, validate it through a temporary local Nginx server, then atomically switch the document-root directory.
5. Run `nginx -t`, HTTPS health, page, asset, download, checksum, and responsive smoke checks.

Rollback is an atomic Nginx config/root switch back to the recorded backup, followed by the same health and download checks. The deployment must not edit the VeloWrite vhost, PostgreSQL cluster, Redis, DNS, or user data.

## Discovery and legacy URL checks

- Keep every public page listed in `sitemap.xml` in `llms.txt`; the latter also links to the sitemap and official repository. Account and error pages remain outside this page inventory.
- `/llm.txt` permanently redirects to `/llms.txt`.
- `/downloads/v0.3.30/SHA256SUMS` permanently redirects to the canonical lowercase `sha256sums` manifest. Use the exact Nginx location rather than case-colliding files, so Windows checkouts preserve compatibility.
- Validate both redirects through candidate Nginx and production HTTPS, following each to a 200 response. Run `sha256sum -c sha256sums` against all six release packages.
- Offer only implemented sign-in providers. The website supports email verification links and configured Google website sign-in. See `docs/google-signin.md` for the provider configuration and acceptance checks.

## v0.4.0 publishing

The desktop source is tagged v0.4.0. Platform binaries are immutable GitHub Release assets, fetched by website CI before link/download checks rather than committed to Git. The website deploy includes all six packages and their lowercase sha256sums manifest in downloads/v0.4.0, preserving historical directories. New Linux builds may set ITGLA_APPIMAGE_RUNTIME_SOURCE to the previous verified AppImage if the upstream runtime download is unavailable; only its launcher runtime prefix is reused, with the application filesystem rebuilt from the current binary.
