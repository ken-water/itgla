# Asset map: progressive scale and explicit branches

Status: local candidate. No schema, dependency, installer or production changes.

Keep the existing four semantic lanes and relationship directions. At more than 120 resources, initially show counts by asset type. Users can open a category, select a business, find any asset or browse all resources. Overview nodes are summaries, never editable asset records. Pages contain 80 primary resources and up to 80 structural ancestors for context. Show page range and context omissions explicitly; never imply the rendered subset is the complete inventory. Search covers the full loaded workspace, not the current page.

Put collapse/expand controls directly on branches with child counts and accessible names. Preserve shared services when another hosting branch is expanded. Include domain-to-origin paths in structural folding. Collapse/expand/hide affect only the diagram. Restore actions and a return-to-overview control remain visible. Diagram refresh must not be triggered by pointer movement or search typing.

Render hosting left-to-right as "server hosts service" while preserving the saved inverse "service hosted_on server" relation and editable record ID. Other dependency directions remain semantic. Cache graph data by the connection's mutation count, SQLite data version and real/demo workspace state; typing changes search results without rebuilding the canvas. Fold operations keep the viewport where possible.

Replace repeated fixed-point graph scans with an adjacency index and cycle-safe queue traversal. Keep node/edge model sizes bounded during browsing. Group summaries have no invented relationship edges. Keep actual edge direction and labels authoritative. The current repository read limits remain relevant: this iteration validates thousands of assets within those limits, not an unlimited inventory.

Acceptance: small samples keep their full map; large fixtures show accurate category counts; paging reaches every primary asset; search finds an asset beyond the first page; focused service paths retain hosts and domain/business ancestors; shared-host and cyclic graphs terminate; folding does not mutate records. Measure refresh/search/folding with at least 1,000 servers plus domains/services, and capture native summary, focused, collapsed and paged states. Report actual measurements separately from unmeasured drag FPS.

Failure behavior: invalid pages clamp to the last available page; empty groups remain recoverable through overview; repository errors use existing status feedback. Rollback is limited to the graph presentation changes; preserve pre-existing local edits. No stored data migration is needed.

## Local verification record

Final serial regression: 176 passed, zero failed, one ignored. The initial concurrent full-suite run hit a Windows DNS test timeout (WouldBlock); the unchanged DNS test passed in the final serial run. The isolated scale workload contains 1,008 total servers and 3,026 total resources, with 13 server pages. On this Intel Core i7-10750H Windows workstation, the Slint testing backend debug run measured: initial summary 218 ms, all page transitions together 1,252 ms, cached search 8 ms, collapse plus expand 208 ms. These are single-run local measurements, not production p95 or pointer-drag FPS. Search does not rebuild the map. Paging verified complete primary-server coverage; tests cover nested/shared folding, cycles, cache invalidation, dense-edge caps and selected-edge priority.

The renderer is bounded to 160 nodes and 512 links per page. More connected context is explicitly reported rather than silently presented as complete. The current operational inventory still has its existing 5,000-record storage read guard. No dependency or schema changes were made. Native snapshots and the local visual report are retained under `output/playwright/asset-map-scale-20261122/`.


## Follow-up: simpler controls and related-asset alignment

Scope: topology layout and controls, plus separating table sorting from copying. No schema, dependency, publishing or installer changes. Keep current page membership stable while grouping visible assets by business. Align domain/business lanes to visible descendants, reserve unique rows, and keep server/service row reservations. Existing cycle, bounded rendering, shared branch and pagination rules remain authoritative.

Table headings only sort. Column copying lives in a separate toolbar column selector and `Copy column` button; row copying stays in row actions. Apply this consistently to reusable grids and the server/site tables. The selector uses underlying column indices; optional columns can also be copied. Acceptance includes independent sort/copy callbacks and reverse-order DNS links aligning to hosts without overlapping nodes. Graph search results appear only for an entered query; advanced visibility actions appear under More options.

Rollback: reverse only this follow-up's presentation edits while preserving earlier uncommitted work. Verification evidence and any remaining drag-frame limitations are recorded separately from earlier measurements.

Final follow-up verification: 178 passed, zero failed, one ignored. A newly added copy integration test exposed missing panel-to-window copy callbacks in InventoryPanel, TopologyPanel and WorkspacePanel; these were wired and the full suite passed. Windows debug build succeeded after renaming the running old preview executable without stopping its process. Native light/dark table and map snapshots were inspected. The table retains horizontal scrolling when minimum legible column widths exceed the window; pointer-drag FPS remains unmeasured.
