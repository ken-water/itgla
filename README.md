# ITGLA

ITGLA is a local-first desktop inventory for keeping server details easy to find and copy.

Current version: `0.6.7`

## Run

Requirements: Rust stable and the native libraries required by Slint.

```bash
cargo run
```

The first build downloads and compiles Slint, so it takes longer than subsequent runs.

## Packages

Windows x86_64 EXE/ZIP and Linux x86_64 DEB/RPM/AppImage packages are built locally, verified and uploaded directly to [itgla.com](https://itgla.com/downloads.html). GitHub stores source code; Windows/Linux builds and binary publication do not run there. Use the local proxy `127.0.0.1:5670` when external networking fails. Each artifact has a SHA-256 sidecar and the release includes a combined lowercase `sha256sums` manifest. Version 0.6.7 updates Windows and Linux; macOS ARM64/Intel downloads remain on 0.6.6. Windows and macOS artifacts are currently unsigned.

Linux builds require glibc 2.35 or newer, such as Ubuntu 22.04+. macOS packages require macOS 14 or newer.

Application data remains in the current user's local data directory.

From Linux, install the Rust Windows GNU target and MinGW toolchain, then run:

```bash
rustup target add x86_64-pc-windows-gnu
./scripts/package-windows.sh
```

The script writes the versioned archive and SHA-256 checksum to `dist/`. See [docs/windows-package.md](docs/windows-package.md) for prerequisites and verification details.

## Current capabilities

- Server and service tables with tags, IP addresses, per-service ports, and custom columns
- Copy key fields, whole rows, or whole columns with explicit copy actions
- Tag filters and search across every visible field
- Sortable inventory columns
- Excel, OpenDocument, CSV, and TSV import with per-column mapping
- Transactional imports with bounded files, rows, columns, and values
- Versioned SQLite persistence under the platform user-data directory
- Server creation, editing, reversible hiding, and restoration
- Businesses, domains, services, and a filterable relationship map
- Overview, global search, recorded-date reminders, backup recovery, and metadata handover
- URL-based discovery with progress, cancellation, evidence review, and confirmation before import
- Explicitly scoped TCP/HTTP/HTTPS checks and reviewed read-only Windows/Linux TCP-listener collection
- In-client update download and verification, Windows install/restart, and optional anonymous upgrade reports (off by default)

The current desktop is free and has no asset-count limit. Paid options may be considered in the future; no paid plan is available today.

In the 0.6.7 desktop, server data remains local. Hosted cloud sync, team authentication and billing are not enabled. The optional operations console has a separate authorization and execution scope.

Rust architecture, dependency decisions, verification gates, and rollback behavior are documented in [docs/engineering.md](docs/engineering.md).

The product and revenue path toward the first ten paid users is documented in [docs/roadmap-to-10-paid-users-2027-06.md](docs/roadmap-to-10-paid-users-2027-06.md).

## Operations and localization

Version 0.6.7 adds English/German/French presentation and an optional local operations console with OpenSSH profiles, Docker/Podman access, persistent command workflows, approval, schedules, history and configurable failure webhooks. Console access includes revocable local workspace roles. The companion requires Python 3.10+ and OpenSSH; it runs separately so closing the desktop does not stop its jobs. The operator computer must stay running.

The 0.6.7 installers include these changes. Gumroad license verification is configurable but disabled by default; prices, paid entitlements and subscription reconciliation remain pending. No hosted team service, MSP tenancy, cloud sync or Plesk/cPanel provisioning is claimed. Read the [operations guide](operations/README.md) and [acceptance record](docs/operations-localization-20261230.md) before enabling scheduled operations.
