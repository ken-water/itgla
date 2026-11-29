# Free-first follow-through ? 2026-11-25

User-authorized order: verify existing candidate, simplify navigation, expose bounded authorized checks, add read-only Linux/Windows offline collection, review merge conflicts, validate large maps, business handover and ongoing checks. Add manual update notifications and anonymous upgrade reporting. Implement locally; current request does not ask to publish packages or deploy these new endpoints.

## Contracts and acceptance

1. Preserve existing uncommitted changes and real user databases. Run existing regression/restore tests, compile Windows candidate. Platform, actual DPI, installer lifecycle and five independent participant sessions require their real environments; report unrun gates honestly.
2. Five primary navigation destinations; secondary asset types disclosed within Assets, existing IDs and keyboard routes retained.
3. Explicit target/port scope, bounded DNS/connect timeout and worker count, stop with partial results; no inventory mutations without review.
4. Local read-only collectors without credentials, configurations or command arguments; versioned bounded JSON import, validated preview, explicit confirmation and transactional writes. No remote execution or automatic login.
5. Field-level review of observed versus entered values; no silent overwrite, preserved evidence and repeat import idempotence.
6. Retain graph page/context caps and complete search. Benchmark model work separately from actual drag/render. Do not remove storage safety bounds without measured replacement.
7. Scope handover to a selected business and saved descendants. Notes remain opt-in, credentials and hidden assets excluded. Local change checks compare facts rather than invent health results.
8. Update manifest fetched from fixed HTTPS itgla.com origin in a background worker with size/deadline limits. Downloads start only after the user chooses Download update. The client shows transferred bytes and percentage, supports cancellation, verifies exact package size and SHA-256, then offers Install and restart. Installation re-verifies the file and creates a managed workspace backup before launching the native installer. Windows uses /ITGLAUPDATE for local installation progress and restart; Linux/macOS currently hand off to the system installer and may require confirmation. No download-page redirect is used. Check and anonymous reporting are user-controlled, reporting off until consent. Distinguish check, offer, download started/verified/cancelled/failed, installer started and observed new-version startup. Old pre-feature installations have no baseline and cannot be counted as confirmed upgrades. Anonymous local ID, no asset names, addresses, credentials or hardware fingerprint. Durable idempotent event IDs; manual/offline upgrades can be detected after a stored previous-version baseline. Backend validation, deduplication, retention, aggregate admin view; these are client-reported outcomes, not authenticated proof of installation.

Rollback: preserve candidate database separately; restore matching pre-migration backup and old executable for schema rollback. New update settings live in app_settings; no client schema version change required. Server schema is prepared locally with additive tables. No production changes in this implementation request.

## Evidence

Baseline and stage evidence are retained under output/roadmap-20261125*. Actual passes and remaining gates will be added after commands complete.


## Implemented candidate scope

- Five primary destinations; asset types expand under Assets. Existing page IDs remain stable. Navigation guards cover guide, appearance, search, handover, authorized-check and collection-review overlays.
- Authorized TCP, HTTP HEAD and HTTPS HEAD checks with explicit scope, permission reset, bounded DNS/connect work, progress and Stop. Results do not mutate inventory. HTTP redirects are not followed; TLS validation is mandatory.
- Read-only local Linux/Windows TCP collector and bounded strict offline JSON review. Separate choices for each existing name/version; defaults preserve manual data. Atomic import, idempotent host/listener matching, hidden/ambiguous identity rejection, stale-preview guard and retained collection evidence. No remote credentials or login.
- Business-scoped handover follows saved outgoing relations in O(V+E) traversal. Shared hosts do not pull in unrelated services. Notes remain opt-in; hidden assets and credential fields excluded.
- Existing large-map grouping, search, paging, collapse and focus remain bounded. 3026-asset model regression is included; the 5000-record storage guard remains. Actual Windows pointer-drag frame rate and Linux/macOS rendering are separate unverified gates.
- Update manifest and in-client package download with byte/percentage progress, cancellation, exact size/SHA-256 verification, pre-install revalidation and workspace backup. Windows /ITGLAUPDATE installer handoff waits for clean exit and restarts the installed application. Linux/macOS native installer confirmation remains platform work. Persisted cached offers, independent daily-check/report preferences, offline report queue and client startup baselines. Reporting defaults off. Backend strict validation, event-ID deduplication, hashed local identifier, 180-day retention and admin version-transition/daily tables. All are local changes, not a production deployment.

## Verification limitations and later work

The collector currently inventories TCP listeners, not UDP, containers, package versions, cloud accounts or every asset field. Empty version means unknown. Field review is implemented for observed host/service names and service versions; generic field merging for DNS/TLS/cloud sources is still future work. Recollection supports manual comparison; there is no unattended remote login or closed-app monitoring. Operational batch/storage caps remain safety bounds rather than paid-tier limits.

The 192.168.1.7 SSH availability check timed out. No Linux host was scanned or changed. PostgreSQL integration scripts are prepared but require an isolated test database; they must not be reported as executed until run. Windows isolated NSIS fixture lifecycle: 10 passed, including clean-exit wait and restart, downgrade rejection, rollback/recovery and workspace retention. This is not a real end-user package upgrade. Real installer upgrades, physical high-DPI displays, macOS and five independent novice participant sessions remain unrun. No production deployment or new package release is performed in this request.

Completed independent checks: admin browser 10 passed (includes distinct verified downloads and new-version startup); free-first website browser 5 passed; collector parser 2 passed; backend unit 17 passed, 3 PostgreSQL integrations skipped without test database; English-only UI, 26-page shared footer, plan configuration and release-manifest consistency passed. Rust final candidate checks are recorded after the final commands complete.


## In-client update acceptance (2026-11-25 correction)

The update action opens an application dialog, never a website download page. It shows downloaded and total MiB plus percentage, supports cancellation and keeps the installed program unchanged on transfer/hash/size failures. Install and restart is available only after verification. The installation action re-verifies on a worker, then creates a backup; a failed backup prevents launch. Windows runs the native installer with /ITGLAUPDATE and shows native installation progress. Linux/macOS currently require confirmation in the native installer; automatic package replacement/restart is not claimed for those platforms.

Release preparation reads package bytes and SHA-256 using `--packages-dir`. Publication must pass `python scripts/sync-release-manifest.py --require-packages`; the local 0.6.4 metadata intentionally has no future package offer. HTTPS plus a manifest checksum is integrity validation, not an independent publisher signature.

Anonymous reports default off. With consent, report download_started, download_verified, download_cancelled, download_failed and install_started separately; only a newer client's startup with a saved older baseline reports upgraded. The server migration and endpoints remain local candidates.


### Verification progress and constraints

- NSIS fixtures compiled with the Windows-native compiler. The same source keeps Linux-host compilation path separators. Ten isolated lifecycle assertions pass, including `/ITGLAUPDATE`, old-process exit, restart marker, rollback and workspace preservation. These use a self-terminating stub, not the public installer.
- Backend: 17 passed, 3 PostgreSQL integration cases skipped without an isolated database. Admin Playwright: 10 passed. UI static audit: 23 contracts, 5 modal bounds and 6 contrast pairs passed.
- `cargo deny --offline check advisories` could not run: cargo-deny is not installed. Cargo.toml and Cargo.lock are unchanged. Do not report a vulnerability-audit pass or release readiness.
- An earlier Rust regression run found three failures (permission-change dispatch, collection popup dispatch, repeated SSH proposal identity). The fixes passed the full regression: 194 passed, 0 failed, 1 ignored in output/roadmap-20261125-inapp-final-tests.log. Final UI alignment candidate: locked all-target build passed; exact test executable rerun passed 194 tests, 0 failed, 1 ignored in output/roadmap-20261125-final-tests.log. Light/dark maximum-font native screenshots were inspected at 1250x800 physical pixels (1000x640 logical request, Windows display scaling). The 42% bar fills 351 of 840 pixels from the left. Pixel evidence is in output/inapp-native-20261125/progress-alignment.json. No real network or installer is run by those fictional screenshots.


### Final local verification (2026-11-26)

The locked all-target build and final Clippy (`--all-targets -- -D warnings`) completed successfully. The final native test executable passed 194 tests, with 0 failures and 1 ignored test. Build-script Slint warnings remain in the build log; a successful Clippy exit does not mean those warnings were removed.

Evidence: `output/roadmap-20261125-final-build.log`, `output/roadmap-20261125-final-clippy.log`, `output/roadmap-20261125-final-tests.log`. Candidate executable: `target/debug/itgla.exe`, SHA-256 `c080b1944e221fa3f816ee8b9f75ade240df6fd7963a55f14cec7c488624eb01`.

The recorded UI gate remains blocked by unrun real-package end-to-end upgrades and PostgreSQL integration. The Rust governance check also records missing dependency audit, cross-platform compatibility and physical drag-performance evidence. Its default filesystem policy covers fewer directories than this explicitly authorized cross-stack task, so it additionally flags local UI, packaging, server and website paths; this is a policy scope mismatch, not a filesystem permission denial. No policy was broadened to manufacture a passing result. These local checks do not certify release readiness. No commit, push or production deployment was performed.
