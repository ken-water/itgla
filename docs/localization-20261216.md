# English and German localization

Scope: local implementation and verification of the public website and desktop language selection. No publication, package release, tracking or production changes are included.

The website uses English at the existing URLs and German under `/de/`. A saved explicit choice takes precedence over browser detection. German browser locales select German; other browser locales select English. Query strings and fragments survive navigation. Storage failures must not prevent page use or language switching. Explicit localized URLs remain shareable. Only language preference is stored; no new telemetry is introduced.

The desktop bundles German gettext translations with Slint. The user chooses English or German in Settings; the choice persists in existing app settings without a schema migration. First launch follows the system locale. Internal IDs, protocols, paths, commands and user-entered data retain their original values. Language switching must not submit edits, translate asset contents or overwrite drafts. Dynamic operational messages use a shared presentation translation boundary; technical error details retain their original text when no translation exists.

Source dictionaries live in `locales/`. `scripts/localization.py` generates the bundled catalog. Website localized pages are generated from the English source, preserving public download metadata and functionality. Translated content remains subject to German-speaking technical review; automated checks cannot establish native-language quality.

Verification covers saved-choice precedence, browser detection, reload/navigation, direct localized URLs, unavailable storage, responsive layout, desktop preference persistence and source/data separation. Regression includes website tests, Rust tests, formatting, Clippy and a Windows build. Physical DPI, screen-reader and independent native-language usability sessions are separate acceptance checks.

## User behavior

The public page header includes an accessible English/Deutsch selector. With no saved choice, `de`, `de-DE`, `de-AT`, `de-CH` and other German browser locales select German; other locales select English. An explicit selection is remembered using only `localStorage["itgla.language"]`. Clearing website data resets it. With storage disabled, `?lang=en` preserves English while navigating an otherwise German browser. Explicit `/de/` links always remain valid shareable German destinations. Redirects preserve query strings and fragments. Download artifacts, API paths and authentication endpoints keep their existing URLs.

Thirty static German HTML pages include translated visible content, metadata and reciprocal `hreflang` links. Indexable German documents are included in `sitemap.xml` and `llms.txt`. Error pages remain usable without JavaScript and therefore do not automatically redirect; their German copies are available at explicit `/de/` URLs. Existing screenshots of the published application remain unchanged. Dynamic account rows mark customer names and tags as user content and preserve their exact values.

Desktop Settings has an English/Deutsch selector at the top right. Slint switches bundled labels immediately. The explicit choice is saved in the existing `app_settings.interface_language` entry, without schema changes. Even inside the isolated demo, a language choice belongs to the real application preferences; demo edits still do not modify real asset data. Generated labels and summaries use presentation translation; IDs, enum values, asset names, tags, protocols, addresses, commands and file contents retain their original values. Uncatalogued operating-system, third-party and technical diagnostics preserve the original error details.

## Maintenance and local verification

Run `python scripts/localization.py` after editing English HTML or reviewed dictionaries in `locales/`. It regenerates the German HTML, desktop gettext PO, runtime dictionary and discovery links deterministically. Run `python scripts/test_localization.py` to check UI catalog coverage, page coverage, preserved code/download URLs and generated desktop dictionary parity. Website `npm test` includes this check.

Local checks performed:

- Website: 67 Playwright tests passed, plus language, translation, footer, plans and SEO gates. Coverage includes German browser variants, remembered choices, reload/new tabs, disabled storage, responsive widths and exact customer-data preservation.
- Desktop: 200 Rust tests passed; one existing test is ignored. The headless native translation test switches English/German, preserves unsaved fields and reopens an isolated SQLite database to verify persistence.
- Server: 19 tests passed; four existing integration tests skipped because their external fixtures were unavailable.
- Windows: locked build, formatting and strict Clippy passed. Existing Slint deprecation/unused-component warnings remain.
- UI contracts: 23 contracts, five modal bounds, six contrast pairs and desktop target-size checks passed. `git diff --check` passed.
- Native settings and overview screenshots use an isolated fictional demo and the software renderer. Browser screenshots cover German at 390 and 1440 pixels. No real workspace was used for acceptance captures.
- Regeneration produced no HTML, sitemap or llms differences on a second run. No dependencies, lockfile entries, database migrations, production configuration or production services were changed.

Evidence lives under ignored `output/localization-*` logs and `output/itgla-de-*` screenshots. A local Cargo runner temporarily overrides the user's unavailable registry mirror without changing global Cargo settings; normal project commands remain `cargo test --locked`, `cargo build --locked`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings`.

## Website production release

The user explicitly requested publication. The static website was deployed on 2026-12-18 as `de-20261218-2611df1830`, content SHA-256 `2611df18304b3324c2c747f414d9efd81c3f3f17325b1442bde2698333b5b0e4`, archive SHA-256 `9e965262197a03f2a479ac861e4b65a46610cbe21b21e6d9bf5db7f8bba6193d`. Production `current` now points to `/var/www/itgla-site/releases/de-20261218-2611df1830`. The previous `/var/www/itgla-site/releases/seo-9a05ae7` directory and a verified static backup at `/var/backups/itgla/de-20261218-2611df1830` remain intact. The release manifest remains unchanged at 0.6.6 and all six package URLs, byte counts, and HEAD responses were verified. No Git push or desktop release was performed.

The 67-test website suite passed locally. An isolated candidate nginx passed syntax checks and a Playwright browser smoke at 390, 768, and 1440 pixels. Live HTTPS returned 200 for the health endpoint, English and German pages, localized sign-up, locale assets, sitemap, llms.txt, release manifest, and admin route. Live browser smoke verified German detection, explicit English and German selection, reload/navigation/new-tab persistence, signup localization, no JavaScript errors, and no API mutations. The temporary loopback preview listener was stopped after the release.

The UI release governance check passed for the website release. No backend restart, account mutations, email submissions, feedback submissions, downloads, tracking, DNS, database, TLS, access policy, or Nginx configuration changes occurred. Prior release directory provides atomic rollback. The desktop localization remains local and is not part of this website release.

No native German editorial/legal review, physical screen-reader session, Linux/macOS desktop runtime validation or desktop release was performed.

Rollback consists of reverting this scoped code/catalog/static-page change; it needs no asset-data rollback or schema downgrade. The optional language setting can remain harmlessly unused by older versions.
