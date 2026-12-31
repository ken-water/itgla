# Operations and three-language delivery

Date: 2026-12-30. Target: local implementation and acceptance. Existing production downloads remain immutable.

## Accepted scope and sequence

The owner requested implementation of the outstanding product capabilities and German/French support, followed by acceptance tests. Preserve the local-first inventory, existing user databases and unrelated working changes.

1. Extend the existing generated localization pipeline to English/German/French, including static pages, dynamic account labels, metadata, browser detection, saved preference and native settings.
2. Add OpenSSH-backed interactive connections and a separately running operations companion. Use the operating system SSH client for password prompts, keys and host identity verification. Never store passwords or disable host-key checks.
3. Provide explicit Docker/Podman inventory, business association, container shells and bounded log retrieval through the selected SSH profile.
4. Persist command jobs, dependencies, UTC schedules, default confirmation policies, cancellation and execution history in a separate operations database. Continue jobs when the desktop closes. Do not replay interrupted jobs automatically or promise exactly-once remote execution.
5. Add failure notifications and configurable retention. Credentials, arbitrary command output and webhook tokens are sensitive; never include them in shared metadata exports.
6. Validate behavior with isolated fixtures, failure injection, real local process lifecycle checks, native localization tests and browser journeys. Record untested real-platform/provider paths explicitly.

## Boundaries

No production deployments, customer communication, real payment, production commands, account purchases or signing identities are implied. Commercial billing requires actual seller credentials and approved offerings. Full multi-user SaaS/MSP isolation and a Plesk/cPanel replacement must not be advertised as delivered by a single-user local operations companion.

## Architecture and rollback

The desktop inventory database remains schema 25. Operations state uses a separate versioned SQLite database and an explicit operator-selected SSH profile. Interactive SSH uses a native terminal and OpenSSH; unattended commands use BatchMode and require a working key/agent. Only reviewed operations execute. The companion binds loopback, authenticates every stateful API request and rejects foreign origins. Shell commands are an intentional privileged feature scoped to the authenticated local operator.

Rollback: stop the companion, preserve its database and logs, and run the previous desktop binary with the unchanged inventory schema. Locales are presentation-only. No existing binary or production installer is overwritten.

## Acceptance record

The owner subsequently selected self-hosting first, Free/Pro/Team and configurable Gumroad licensing, with prices and paid benefits still to be defined. This candidate keeps payments disabled and does not impose an unapproved asset-count paywall or stop running work on license-service failure.

Implemented locally: native OpenSSH actions from confirmed services/selected hosts; an optional independently running operations console; explicit Docker/Podman discovery, shell and bounded logs; container/business labels; durable command workflows, snapshots, dependencies, scheduling, approvals, cancellation, pause, history and failure outbox; revocable workspace roles and local actor audit; configurable Gumroad license verification; and English/German/French website and desktop presentation. Operations state is separate from inventory schema 25. See [the operations guide](../operations/README.md) for contracts, prerequisites and limitations.

### Executed verification

| Check | Result | Evidence |
| --- | --- | --- |
| Rust regression after dependency repairs | 202 passed, 0 failed, 1 existing ignored | `output/operations-20261231/final-candidate/rust-tests.log` |
| Strict Clippy, all targets | passed | `output/operations-20261231/security-fix/clippy.log` |
| Formatting and whitespace | passed | `cargo fmt --all -- --check`, `git diff --check` |
| Operations Python suite | 42 passed | `output/operations-20261231/security-fix/operations.log`; final rerun under `final-candidate/` |
| Browser suite | 74 passed, one worker | `output/operations-20261231/browser-final.log`; final rerun under `final-candidate/` |
| Locale generation contracts | 6 passed; 30 German and 30 French pages; no missing longer source strings | `scripts/test_localization.py`, generated untranslated reports |
| Native UI source contracts | 23 contracts, 5 modal bounds, 6 contrast pairs and target sizes passed | `output/operations-20261231/ui-contracts.log` |
| Real SSH transport | succeeded, exit 0, expected read-only marker | `192.168.1.7`, OpenSSH key/known-host authentication through the new engine |
| Real Docker inventory | succeeded, exit 0, 15 JSON container records | `192.168.1.7`; names/logs not printed, no containers restarted or configuration changed |
| Windows native visual check | German and French settings captured using the software renderer and isolated fictional data | `output/operations-20261231/native/`; French navigation was shortened after spotting clipping |
| Browser visual check | German/French console at 390 and 1440 pixels inspected; no page overflow | `output/operations-20261231/operations-*-*.png` |
| Locked optimized Windows build | passed; final binary requires matching current embedded runtime files | `output/operations-20261231/security-fix/build.log`, `final-candidate/build-results.json` |

The Python suite includes approval defaults, failed dependency blocking, shared-dependency deduplication, queue claims, cancellation/timeout, output bounds, transaction rollback, schedule persistence, excessive dependency depth, worker-loop liveness, singleton process locking, launcher exit/reuse, interrupted-run recovery, terminal ownership/lifecycle, role enforcement, token revocation/cross-workspace rejection, viewer redaction, five-attempt notification retry, and synthetic Gumroad refund/dispute/inactive responses. It executes local child processes but never a mutating production command or real payment.

Initial integration runs found a language-switch navigation race in a browser test, a Windows process-start timeout under concurrent compilation, reserved local test ports, and a retry-counter transaction bug. The retry bug was fixed by explicit SQLite context-manager commit/rollback semantics; the capped retry test then passed. Tests use selectable loopback ports and the final browser run uses one worker. No test assertion was weakened to hide an application failure.

### Security dependency repair

The first cached advisory database was stale. A fresh official RustSec snapshot, commit `3231c6234257742c4c9db43aa07cf9eaad7f9279` dated `2026-12-30T12:50:10Z`, exposed seven vulnerability errors. The affected dependencies were repaired instead of adding ignores:

- calamine `0.38.0` to `0.39.0`, for RUSTSEC-2026-0628;
- serde_json `1.0.151` to `1.0.157`, for RUSTSEC-2026-0649, 0650 and 0659;
- zbus `5.19.0` to `5.19.2`, for RUSTSEC-2026-0724 and 0740;
- zvariant `5.15.0` to `5.15.2`, for RUSTSEC-2026-0741;
- associated zbus_macros and zvariant_utils updates resolved by Cargo.

No new direct Rust library was added. Calamine's patched parser introduces transitive `cfb 0.16.0` (MIT) and `fnv 1.0.7` (Apache-2.0/MIT), replacing the vulnerable parsing path. The libraries remain Rust dependencies without a new external native service. Rejecting all legacy spreadsheet formats or keeping vulnerable parsers were rejected alternatives because they would remove existing import functionality or retain a known defect. Cargo checksums and the locked build retain provenance. Cargo also re-resolved existing Windows/getrandom dependency edges; those changes were kept with the tested lockfile rather than edited by hand.

The updated lockfile SHA-256 is `2c704018b29e5da7841b1be55a5fb723719f8b0aac7d4ea5331f823e7a537d82`. `cargo-deny` advisory checking against that lockfile/metadata and the fresh snapshot returned **0 vulnerability errors**, with 12 warnings and 16 notes. Warnings include existing yanked versions (`async-executor`, `clipboard-win`), unavailable offline registry index entries and obsolete ignore entries; existing maintenance exceptions also need follow-up before a public release. No vulnerability advisory ignore was added. Evidence: `dependency-audit-fresh.log` (initial failure), `dependency-audit-updated.log` (repair verification), and `cargo-metadata-current.json` under `output/operations-20261231/`.

### Explicit remaining boundaries

- This is a local unpublished Windows candidate, not an update to the downloadable 0.6.6 installers or production website. No Git push, production deployment, paid offer activation, real webhook delivery or real checkout occurred.
- Python 3.10+ and OpenSSH are optional operations-runtime prerequisites. The companion is a browser surface launched from the native app, not an embedded cross-platform terminal emulator. Native terminal/password behavior still needs operator acceptance on each supported OS.
- German/French labels and saved choices are implemented and tested. Machine-translated prose and legal pages still require native editorial/legal review. Screen-reader sessions and physical DPI coverage are not established by automated checks.
- Windows builds and local/real Linux SSH/Docker reads were exercised. Complete Linux/macOS desktop builds, actual DMGs, signing/notarization, package upgrades and Podman runtime interoperability are not accepted by these results.
- Local roles are a workspace API foundation; no remotely hosted team web terminal, MSP organization isolation, SSO or immutable financial-compliance audit is claimed.
- Gumroad product mapping and verification are implemented but disabled. Prices, tier benefits/enforcement, seller products, automatic subscription reconciliation, offline license grace and real provider acceptance remain pending the commercial configuration selected by the owner.
- A full Plesk/cPanel replacement, provisioning, cloud synchronization/encrypted cloud backup, continuous business observability and autonomous rollback are not delivered by this slice. The wider strategic roadmap is not complete.

Keep the final candidate manifest and its hash with the acceptance report. Do not overwrite an already published 0.6.6 installer with this source tree.

### Final candidate and review record

The optimized Windows preview is `dist/operations-preview-20261231/ITGLA-preview.exe`, **42,591,232 bytes**, SHA-256 `fc2322fc696c05647f2a7b28396002c11976c03a4e6269b9206d65744d19981a`. `candidate.json` records its unpublished status. Every embedded operations runtime source file was compared against the final executable bytes; the final release/debug builds include the current runtime. Native German/French captures were refreshed after the dependency repairs, including light and dark/largest-font settings. One cosmetic residual remains: the German Guide label wraps in the existing narrow header button at the largest font size; it remains readable/operable. Native editorial and accessibility sessions remain separate checks.

UI machine governance passed with the actual local security, accessibility, responsive, build and test evidence. Rust governance passed using a local project-path adapter under `output/operations-20261231/rust-governance-adapter/`: the generic skill's Rust-only filesystem allowlist was extended to the user-authorized website, locale and companion directories and the preserved baseline changes. The critical control plane, gates, denied secret/production/target paths and external-action authority were unchanged, and the global skill was not modified. This adaptation does not grant production authority. All 186 working-tree paths in that check include pre-existing changes; they are not all newly authored in this task.

Evidence manifests: `docs/operations-localization-20261230-rust-evidence.json`, `docs/operations-localization-20261230-ui-evidence.json`, and `output/operations-20261231/final-candidate/`. Browser evidence consists of screenshots and automated logs; no video was recorded. No independent customer usability session was performed.
