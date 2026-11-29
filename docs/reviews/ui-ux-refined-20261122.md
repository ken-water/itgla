# Post-improvement UI and UX review, 2026-11-22

Scope: local desktop candidate based on cbd015c and local website preview. The published website and downloadable 0.6.4 installers have not been changed by this work.

## Method and scores

Use the same six equally weighted dimensions as the initial review. Each dimension is scored out of ten; the total is the rounded mean multiplied by ten. Scores are expert heuristic judgments, not measured satisfaction, SUS, accessibility certification or market validation.

| Website dimension | Before | After |
| --- | ---: | ---: |
| Brand and visual consistency | 8 | 8 |
| Value communication | 6 | 8 |
| Navigation and hierarchy | 7 | 8 |
| Download journey | 7 | 7 |
| Mobile reading and interaction | 7 | 8 |
| Trust and product consistency | 7 | 7 |
| Total / 100 | 70 | 77 |

| Desktop dimension | Before | After |
| --- | ---: | ---: |
| Appearance, text sizes and themes | 7 | 8 |
| Navigation and conceptual load | 5 | 6 |
| Frequent lookup and actions | 6 | 8 |
| Onboarding and data entry | 6 | 7 |
| Maintenance and handover | 5 | 7 |
| Readability and window adaptation | 7 | 8 |
| Total / 100 | 60 | 73 |

## What changed

- Structured shared asset details provide direct field copying and protocol-aware connection actions. A service may derive connection targets from its visible hosting servers; pending services do not receive connection actions. SSH actions copy commands, HTTP(S) actions open the browser, and other protocols copy addresses.
- Service and domain View actions use the shared details surface. Notes retain paragraphs and activity history is collapsed initially. Search results are left aligned and compact.
- Table widths reserve room for core headers and use remaining space proportionally. Row actions are compact. When minimum column widths exceed the viewport, horizontal scrolling preserves readable columns and synchronized headers.
- Date reminders precede the collapsed handover readiness summary. Sample data includes reviewed records and specific outstanding issues rather than presenting every record as unverified.
- Server imports accept IP-only mappings and optional tags. Missing legacy port data generates a pending SSH service using port 22; this is an assumption for review, not a discovered open port.
- Handover export opens a readable preview before saving. Free-text notes and documentation links are excluded by default; notes require opt-in. Dedicated credentials, custom columns and hidden records remain excluded. Metadata can still be sensitive. Saving writes the previewed snapshot without overwriting an existing file.
- The asset-map heading and locator label are clearer. This is a targeted clarity improvement, not a graph-engine rewrite.
- Website screenshots come from the native local candidate and are explicitly marked as unreleased previews. Mobile visitors see a complete four-node illustration, with the full desktop image available separately.
- The plans page describes capabilities available free today. Future paid options receive a short statement without presenting unavailable tiers as current products. Existing header and footer styling is preserved.

## Evidence and validation

- Rust suite: 172 passed, zero failed, one ignored. Final debug build succeeded. The suite includes IP-only imports, multiple hosting targets, pending services, preview defaults and native accessible copy actions.
- Website browser suite: 28 passed. English UI, shared-footer consistency across 26 pages, plan configuration, formatting and diff-whitespace checks passed.
- Isolated native screenshots cover overview, services, domains, map, details, search, import, guide, settings, handover preview and large-text dark-mode states. Requested small sizes are constrained by the application and local DPI; actual image dimensions are authoritative.
- Evidence and the Chinese visual report are in `output/playwright/ui-refined-20261122/`. Initial evidence remains separate in `output/playwright/ui-review-20261122/`.

## Remaining priorities

The product has a clearer lookup-to-action path, but the number of asset concepts remains high. Business-scoped handover export, real discovery-review task timing, accessibility verification and large-graph interaction benchmarks still need dedicated work. Existing data-entry and ongoing maintenance costs remain relevant to adoption.

Run moderated tasks with 5–8 target users: find a database and copy its connection information; identify the domain's origin server; import an IP-only spreadsheet; locate an imminent renewal; preview and share a handover summary. Record completion, errors, help requests and time, then compare against their existing spreadsheet or documentation workflow. These are proposed tests, not results. Product usefulness is plausible for independent operators and small-team handovers; retention and willingness to pay remain unproven.
