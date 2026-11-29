# Novice usability review and corrections ? 2026-11-22

This is an expert walkthrough of the local candidate, not a novice participant study. Existing value remains finding a service, understanding its hosting context and preparing an accurate handover. No claims of validated satisfaction or retention.

## Corrections

- Rename Sites navigation to Bookmarks and its page to Web bookmarks. Existing records, import formats and internal IDs stay unchanged. Explain that bookmarks save links and do not assert hosting relationships.
- Explain servers, services, domains and business groups in the asset directory and website getting-started guide.
- Default asset directory to Name, Address / host, Type and Contact. More columns exposes Purpose, Environment and Last checked while retaining original sort/copy indices.
- Keep table sort headings separate from the column-copy selector and button. Explicit Copy row labels identify the row operation.
- De-emphasize Exit sample and provide a sample task: search PostgreSQL, inspect host and port, copy the needed value, then View on map.
- Display the first actual search match in the map result selector rather than a blank field. No matches has an explicit label.
- Clarify homepage copy: URL discovery suggests public information for review; it does not imply automatic login or complete infrastructure discovery. Preserve release-versus-preview labels.

## Verification

Native full suite before final button-width correction: 179 passed, 0 failed, 1 ignored. Includes three-font-size 1200px viewport checks that Open and Copy row actions remain visible. Final button-width correction is reverified in output/novice-final-tests.log. Native snapshots: output/playwright/asset-map-scale-20261122/novice-assets.png, novice-overview.png and focused.png.

Website interface checks using installed Chrome: 24 passed. The download artifact check initially failed against the local static server, which has no installers; rerun with ITGLA_RELEASE_ORIGIN=https://itgla.com passed. Language, plan configuration and 26-page footer checks passed. These checks do not establish authentication, installer lifecycle or the entire admin backend regression.

## Remaining work

The sidebar still exposes ten destinations; a future navigation redesign should group them while preserving expert shortcuts. Large relationship diagrams still require business filtering or focusing. Drag FPS, first-value time and independent novice success rates are not measured. Full backup handling, credential portability and metadata export boundaries remain as documented. No changes to those contracts are included. No commit, push, installer packaging or production deployment in this iteration.
