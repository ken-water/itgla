# Windows client functional audit

Date: 2026-11-29, Asia/Shanghai. This records the pre-fix candidate, not release approval. Native interaction found a P1 global-search defect despite passing automated regression. The Chinese working report is retained under output/native-acceptance/windows-functional-audit-20261129-zh.md.

## Candidate and isolation

- Executable: target/debug/itgla.exe, local candidate version 0.6.4. Original SHA-256: c080b1944e221fa3f816ee8b9f75ade240df6fd7963a55f14cec7c488624eb01. This audit used the existing binary and matching test executable; it did not rebuild the program.
- New isolated directory: test-results/acceptance-20261129T034254Z-ab81c413/workspace. All records are fictional, with documentation IP ranges. The user's normal database was not opened or edited.
- Renderer: Slint winit-software. Desktop resolution and window positions changed during concurrent foreground activity, so physical DPI and frame-rate acceptance are not claimed.
- After the user requested background-only testing, no further foreground activation, keyboard, pointer or clipboard checks were performed.

## Recorded automated results

| Check | Result | Evidence |
| --- | --- | --- |
| Matching native Rust test executable | 194 passed, 0 failed, 1 ignored, 130.33 seconds | output/native-acceptance/regression.log |
| Website and admin browser UI | 50 passed | output/native-acceptance/website-ui.json |
| Published download checks | 1 passed; HEAD checks all listed 0.6.4 packages, ZIP, both DMGs and sha256sums | output/native-acceptance/website-release-fixed.json |
| Backend unit tests | 17 passed, 0 failed, 3 PostgreSQL integrations skipped | output/native-acceptance/backend.log |
| Windows installer lifecycle fixtures | 10 passed, using a self-terminating stub | output/native-acceptance/installer-lifecycle.json |
| Package verification contracts | 5 passed | output/native-acceptance/package-contracts.log |
| Collector parser | 2 passed | output/native-acceptance/collector.log |
| UI static contracts | 23 contracts, 5 modal bounds, 6 contrast pairs passed | test-results/plan-20261129T034304Z-db1abc4d/ui-static.log |
| Formatting, language, footer, plan consistency and whitespace | Passed before this report was written | Initial runner and website logs |

The ignored Rust test is live_owned_public_discovery, requiring explicit live internet acceptance. Installer fixtures do not prove a real published-package upgrade. HEAD checks do not establish full downloaded-package checksum verification.

## Actual native interaction

Observed empty workspace and first-use guide, entering/exiting fictional demo, navigation to Services, Domains, Businesses, Bookmarks, Asset map, Reminders and Settings. Exercised server required-field errors and preserved input, saved a server, verified its linked port-22 SSH proposal, opened service details and editor, and confirmed that service.

Persistent isolated records: acceptance-persist-01 at 192.0.2.112 and its SSH service. Read-only SQLite checks found one server and one service in the database, manual backup and recovered copy; integrity_check returned ok for each. The recovered copy launched and its overview showed two assets. Copying and opening a backup is not acceptance of the client's Restore backup confirmation flow.

Map checks: the fictional business connects domains, servers and services. Collapsing the business reduced selectable nodes from 14 to 9; expansion restored 14. Business filtering retained its real host and domain nodes. No native thousand-device drag-frame-rate measurement was made.

Copy checks: clicking Copy column Port produced the Port header and 22. Row copy included the service, host address, port and SSH protocol. A first Python COM clipboard conflict was resolved by reading in a separate STA process; the final values passed. Previous text was restored, then its temporary file removed.

Search checks: a clean start opened global search, an unmatched query returned zero results, IP search returned the matching server, and service filtering returned two PostgreSQL services without Orders API.

Visual evidence: six isolated native software renders cover overview, guide, backup, recovery, assets and map, including large-text dark views. Assets and map captures were reviewed. This is not acceptance of every theme/font/physical-DPI combination.

## P1: invisible editor state prevents global search

Reproduction: open Add asset from Overview, leave the server editor without choosing Close, activate Overview, then select Search all assets. Overview appears but search does not open. Explicitly closing the editor restores search.

Source trace: open-workspace-search in ui/app.slint tests raw server-editor-open, inventory-editor-requested and similar flags. request-tab does not clear those states. Search must use current visible editor state while preserving drafts; silently discarding drafts is not an acceptable fix.

Evidence: output/native-acceptance/native-search-regression.json and search-repro.py, accessible control trees and the source. The 194-test baseline missed this cross-page path. No product implementation was edited in the audit itself. See the subsequent fix record for resolution.

## Published update-metadata gap

At audit time, a read-only GET through proxy 5670 returned 404 for https://itgla.com/release.json. The client displayed a retryable error without crashing or changing asset data. Real upgrade acceptance was therefore incomplete. Evidence: online-release-response.txt and update-check-uia.json under output/native-acceptance. The later metadata repair is a separate operation; this historical observation is retained.

## Environment failures and reruns

1. The general runner waited on an obsolete Cargo tuna index; only that runner's process tree was stopped. Static gates had passed. The matching precompiled test executable supplied the full regression result. Interrupted Cargo and unrun Clippy were not counted as passed.
2. Initial browser launch failed because the matching Playwright browser was absent. Installed its headless shell through the proxy; 50 UI tests then passed.
3. Local static preview contained no installers. The download test initially failed; an isolated config targeted itgla.com via the proxy and passed. No fake local packages were created.
4. UIA SelectionItem/SetValue did not reliably fire dropdown callbacks. Targeted window messages completed selected native steps. This alone does not prove ordinary pointer selection is broken; assistive-technology compatibility still needs dedicated testing.
5. Early screen crops could contain other windows; those images are excluded from visual-pass evidence. Native software snapshots, control assertions and database assertions are recorded separately.

## Outstanding acceptance

- Fix P1 and add cross-page search regression.
- Real previous-version package upgrade: transfer, cancellation, connection loss, checksum rejection, install, restart and rollback.
- Three isolated PostgreSQL integrations. No production upgrade events were written by this audit.
- Full native keyboard/screen-reader checks and actual 125%, 150%, 200% DPI combinations.
- Native large-map drag frame timing, a one-hour stability run and five representative user sessions.
- Complete native file-picker/import mapping, hide/restore, domain/business/reminder CRUD combinations and restore confirmation. Automated domain rules do not replace each native interaction.
- Linux/macOS installation, dependency advisories and coverage acceptance.

The client was opened for the user. The audit did not build installers, commit, push or publish. A completed audit report is not a complete product acceptance pass.
