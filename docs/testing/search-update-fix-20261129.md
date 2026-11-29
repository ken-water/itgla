# Search and update-metadata repair ? 2026-11-29

Scope: fix the P1 found during the Windows native audit; restore the missing stable update manifest. Run validation in background without activating windows, sending input or accessing the clipboard. Preserve unrelated working-tree edits, user databases and unsaved draft fields.

## Client implementation

ui/app.slint now derives whether an editor is visible from its owning active page. Global search remains blocked while editing on that page, but hidden server, bookmark, service/domain and business drafts no longer block search from Overview, Asset map or Settings. Draft values and editor-open flags are retained. Global update, collection, authorized-check, handover, restore, guide, appearance, import, endpoint, host-details and reminder overlays continue to block search.

Regression coverage: five editor-owner page IDs times three navigation destinations; draft text and all retained editor flags checked after each search. Separate modal guard test covers ten boolean overlay states plus reminder review. Existing keyboard search test now explicitly places the server editor on its owning page. Published manifest is parsed by the actual strict Rust release parser in another regression test; no unbuilt newer release is advertised.

Rollback: revert only the visible-editor-open/search guard changes and new tests from this task. No schema or dependency changes. Keep all preexisting uncommitted features. Old native preview processes are left running; the freshly built local executable is not installed or published.

## Stable manifest repair

The current production release resolved to /var/www/itgla-site/releases/v0.6.4-2efaeae. All seven published files passed sha256sum -c; the six installable package sizes/digests were independently re-read before creating release.json. Publication was limited to that JSON file with a recorded rollback receipt and same-directory atomic rename. Package files, website pages, Nginx, analytics services and database were not changed.

The public manifest is 1852 bytes, HTTP 200 application/json, SHA-256 74aaa685607057a5442a21e3aaf999c4898bdd20d033f94868de71c9a4d8b1e8. Six package HEAD checks match the advertised sizes. Health and downloads pages pass; the later observation still matches local bytes. This describes the preexisting published 0.6.4 packages, not today's client changes. Reporting endpoints and migrations remain a separate unshipped feature; optional reporting is not enabled.

Evidence: output/fix-20261129/manifest-deployment.json, public-smoke.json, manifest-followup.json and manifest-check.json. The rollback backup directory is recorded in the deployment receipt. If there was no prior manifest, remove only this exact file after checking its hash; otherwise restore the saved prior bytes atomically.

## Validation in progress

First compilation exposed a private appearance-state setter used by the new test. The test was corrected to exercise the public open/cancel callbacks. Final locked all-target build then completed in 8m44s with existing Slint build-script warnings. PowerShell produced UTF-16 compiler output; the log was normalized to UTF-8 before downstream checks. The final binary is b1873d471b0f4ac8cb0c69c27bf6053eb7b04871abbbdb5d28c79a43d49532a3.

Formatting, UI static contracts, whitespace and complete manifest validation pass. The project language gate includes docs; the earlier Chinese audit was preserved under output and translated to English at its original documentation path. The language gate then passed without changing its policy.

Exact test and Clippy results will be appended when their background processes finish. Do not reuse the original 194-test result as proof of this fix. Real package upgrades, PostgreSQL integrations, physical DPI/reader tests and full cross-platform acceptance remain separate.


## Final regression result

The exact new test executable passed 197 tests, with 0 failures and 1 explicitly ignored live-discovery case. Runtime: 97.80 seconds (102.72 seconds including subprocess overhead). All three added tests appear as passed in output/fix-20261129/tests-final.log, including all 15 cross-page draft-preservation paths and modal guards. This supersedes the original 194-test baseline for the repaired source. Clippy remains pending until its own result is recorded.


Final quality gate: Clippy passed on all Rust targets with dependency linting disabled (`cargo +1.92.0 --offline --locked ... clippy --all-targets --no-deps -- -D warnings`), exit 0. It took 931.52 seconds because Windows dependency metadata rebuilt after concurrent unrelated Cargo work. Slint build-script output still shows the preexisting TagChoice warnings; the CI command allowed them as build-script diagnostics. Exact record: output/fix-20261129/clippy-result.json and clippy-final.log.
