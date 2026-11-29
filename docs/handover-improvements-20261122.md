# Local handover improvements

Status: development candidate, not part of the published 0.6.4 packages.

Overview prioritizes date reminders. Handover hygiene is a secondary summary; users can reveal up to five examples or open all gaps in the Assets table. Keyword and type filters still apply. The checks cover missing responsible contacts, missing purpose/runbook, verification older than 90 days or absent, and proposed services awaiting confirmation. They do not certify operational readiness or validate the accuracy of entered contacts.

Export handover opens a preview from Overview or Settings. The reviewed Markdown snapshot includes a UTC generation time, counts, visible assets, contacts, versions, hosting/origin servers, domain dates, saved relationships, five recent history events per asset, and all missing handover basics. Purpose/notes, document references, sources and relationship notes are excluded by default; users can opt in and inspect them. Dedicated credential fields, custom columns, and hidden assets remain excluded. Notes and metadata can contain secrets entered manually; review the document before sharing. Existing files cannot be overwritten. Export is workspace-wide; business-scoped export remains a follow-up.

Existing notes and documentation links remain the lightweight runbook mechanism; no additional required fields or schema migration are introduced. Multiline notes retain their line structure in exports and Markdown syntax in user content is escaped. Global asset details and the Services/Domains View actions share the same read-only surface, with direct IP/port copy, validated per-host connection actions, an explicit runbook link, optional history and a separate Edit record action. Services with several hosts show distinct actions; proposed services cannot connect until confirmed. HTTP(S) opens a browser, SSH copies a command, and other protocols copy a connection address without executing commands.

Server tags and imported ports are optional. The nonempty legacy server port column uses 22 when absent to preserve existing schema constraints. Actual access points are managed as Services; automatic SSH remains a pending proposal, not an observed open port. Existing port imports remain supported. The table preserves readable core headers with minimum widths; it scrolls rather than silently compressing all data below those widths.

Formal acceptance, team permissions, temporary access and cloud sharing remain future stages. Existing releases and historical test evidence describe their original behavior.

Validation uses isolated repositories and the Slint testing backend, including more than five gaps, resolution after editing, combined search/filter behavior, credential exclusion, hidden asset exclusion and Markdown escaping. Real-user handover timing and manual visual acceptance remain unmeasured.
