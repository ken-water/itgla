# SEO/GEO improvements — 2026-11-29

Scope: website content, discovery paths, entity metadata and one responsive screenshot. The public desktop remains 0.6.6. No server configuration, release manifest, pricing, analytics or product behavior changed. The owner authorized commit, push and website publication on 2026-11-29; production receipts are recorded separately after deployment.

## Delivered in audit priority order

1. Replaced conflicting llms.txt lists with current product facts, available features, limits, planned formal workflows and official sources. Metadata handover export is explicitly available; recipient acceptance, legal transfer and automatic account transfer remain unavailable. The homepage uses the same distinction.
2. Corrected import guidance against `validate_server_mappings` and the IP-only import regression in `src/storage.rs`: IP-only import is supported, legacy Ports is optional, and default SSH needs confirmation. Updated the fictional CSV to three hosts without mixed service ports; the example page now separates host and service tables. Updated server, fields and spreadsheet-alternative guides to match the service-level model.
3. Added `/about.html` with the verified public repository account, feedback/issues routes, support expectations and a source/documentation-review scope. Added `/security.html` explaining local storage, DPAPI boundaries, collector authorization, backup sensitivity, metadata sharing and optional reporting. Replaced the obsolete 0.2.0/schema-5 terms example with the 0.6.6/schema-25 compatibility and same-schema restore boundary. No customer testimony, certifications, maintainer legal identity or response SLA was invented.
4. Added `/guides.html`, `/discover-assets.html` and `/handover-guide.html`. Guides include concrete controls, human review, public/internal limits and fictional worked examples. Added homepage and contextual guide links, sitemap and llms entries. Kept the existing approved shared footer byte-for-byte.
5. Clarified the homepage category while preserving the visible "IT in a glance." slogan. Linked SoftwareApplication and Organization identities across homepage/download markup, added a verified official-repository sameAs, visible documentation review dates, meaningful page types and breadcrumbs matching visible navigation. Retained FAQ/HowTo only where the content supports them; no ranking or rich-result guarantee is made.
6. Added a 700px derivative for the mobile service-details screenshot: 79,290 to 26,096 bytes for that resource, approximately 67% smaller. Kept the full-size screenshot and its link. No blanket compression/protocol change was made: the audit's independent requests showed gzip already enabled. Broad CSS pruning was deferred because a single homepage unused-CSS estimate does not identify rules safely removable from the other pages.

## Validation

- `node scripts/check-seo-content.mjs`: current release facts, sitemap-indexable metadata, schema parsing, guide/trust discovery links, review context, optional ports and separate host/service examples.
- `npm test -- --workers=2` in `website`, with `ITGLA_TEST_PORT=4298`: 56 passed. Coverage includes 390/768/1440px new-guide layouts, meaningful local destinations, no page overflow, semantic markup, separate tables and current boundaries, plus existing homepage/download/admin/feedback/keyboard tests.
- English-only UI, free-first plan consistency and footer checks passed. All 31 checked pages share one footer.
- First regression run exposed two obsolete assertions: a one-table inventory example and llms containing only sitemap URLs. Updated them to verify the two-table model and allow the authoritative non-page release.json resource while still requiring every sitemap page.
- Headless browser visual check saved to `output/playwright/seo-guides-mobile.png`. New guide content follows existing typography and layout. No foreground window, system input or user clipboard was used.
- Local homepage Lighthouse: mobile performance 99, desktop 100; accessibility, best practices and SEO 100 on both. These are local lab results on `http://127.0.0.1:4208/`, not a controlled before/after comparison with production, real-user Core Web Vitals or evidence of search ranking/AI citation gains.

## Preview and handoff

Local preview: `http://127.0.0.1:4208/guides.html`. Candidate server is a hidden, isolated Python static server; its process receipt is in `output/seo-geo-20261129/preview-server.json`. Automated test evidence and the original public audit remain in `output/seo-geo-20261129/`.

Public SEO/GEO score remains the previous observed 80/100 until a deployed candidate is crawled and reviewed. These changes are not evidence of new rankings, backlinks, Search Console coverage or AI citations. Validate those through actual search/AI retrieval evidence when available.

## Website publication contract

Publish only the static website from the committed source. Retain the 0.6.6 release.json and all historical download packages. Stage a new website directory, back up the previous static files, verify its hashes and links, and atomically switch the current symlink. No database migration, backend deployment, client rebuild or new DMG workflow is needed.

Rollback owner: ken-water. Roll back to the recorded prior website root if any new page is missing, the update manifest changes unexpectedly, a download fails or authentication/health regresses. Rollback changes only the website pointer; retain the failed candidate for inspection. Verify homepage, all sitemap URLs, version manifest, download lengths, a real 404 and unauthenticated admin rejection. Keep a deployment receipt with source commit, archive digest, previous/current roots, snapshot path and verification results.
