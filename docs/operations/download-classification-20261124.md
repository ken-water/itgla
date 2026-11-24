# Download analytics correction — 2026-11-24

## Incident and evidence

The 87 download failures added on 2026-11-24 occurred between 05:40:10 and
05:54:29 Asia/Shanghai. PostgreSQL events and Nginx logs agree: one source
address and user agent requested 87 different paths, including `.env`, PHP
probes and malformed filenames. All returned 404. No customer address or
credentials are included in this report.

The previous classifier treated every response under `/downloads/` as a
package success or failure, including checksums, HEAD requests and scans.

## Counting rules

- Package names must follow ITGLA's release/platform/architecture naming
  convention. Missing older packages with valid names still count as failures.
- Package GET 200: successful HTTP response, not proof of a complete transfer
  or installation. Repeated requests remain repeated requests.
- Package GET 206: partial/resume response, reported separately. Do not infer
  completed downloads by adding range requests together.
- Package GET 499: client closed request, reported separately; do not assume
  why the connection closed.
- Other package GET 4xx/5xx: package request failure.
- Package redirects, 304 and other non-200 responses: other package responses.
- Known package/checksum HEAD: metadata check, independent of status.
- Checksum GET: checksum response or checksum failure, separate from packages.
- Unrecognized download paths or unsupported methods: invalid path / scan
  requests. The label does not assert that every such request is malicious.
- Existing user-agent/private-address filtering remains in effect. A plausible
  browser user agent alone does not prove a visitor is human.

Total package requests = GET 200 + GET 206 + GET 499 + other GET failures +
other package responses. Metadata, checksums and invalid paths are excluded.
Country charts, daily charts and visitor counts use the same package outcome
events. The event table retains separate request categories and HTTP statuses.

## Historical correction

The migration uses the same JavaScript classifier as new log ingestion and
updates only `event_name`. It retains event IDs, keys, timestamps, paths,
methods, statuses, bytes and visitor identities. Updates mark affected dates
dirty; existing daily-fact refresh rebuilds only those dates and today, then
publishes all report windows atomically. Repeating the migration changes no
already-correct rows. Pagination uses bigint IDs as strings.

Production preflight predicted 178 historical changes:

| Previous event | New event | Requests |
| --- | --- | ---: |
| Successful response | Checksum response | 56 |
| Failure | Invalid path / scan | 89 |
| Failure | Checksum failure | 22 |
| Successful response | Partial response | 2 |
| Successful response | HEAD metadata | 9 |

At preflight, the rolling 30-day window contained 196 successful responses
and 87 failures under the old rules. The corrected window contained 163
package HTTP 200 responses, 24 checksum responses, 9 HEAD metadata checks
and 87 invalid-path requests, with zero package failures. Rolling-window
totals can change as requests enter or leave the window.

## Validation and release

- Backend: 16 tests passed, including real PostgreSQL integration tests in a
  separate disposable database. Coverage includes retained raw fields,
  idempotence, dirty historical dates, multiple migration batches, bigint IDs,
  raw-versus-rollup parity, and atomic report publication.
- Browser: 9 admin interaction tests passed, including separate diagnostic
  counts, request labels, chart interactions, refresh and pagination retries.
- Before modifying production, back up the service files and database.
- Deploy only the analytics files changed for this fix. Preserve production
  schema differences unrelated to download event constraints. No client build,
  installer upload or macOS workflow is needed.
- Restart analytics, verify the historical correction log and cached report
  counts, check authenticated APIs, static admin assets and service health.
- Rollback: stop analytics, restore the backed-up service files and database
  using the matching backup, then restart. Restoring the full database also
  restores the backup's other application data, so account for any writes
  after the backup before performing that rollback.
