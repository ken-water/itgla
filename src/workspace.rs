//! Read-only projections of live inventory. Secrets never enter workspace models.
use std::{cell::RefCell, collections::HashMap, rc::Rc};

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{
    AppWindow, AssetDetailAction, AssetDetailField, WorkspaceItem,
    asset_context::ContextRecord,
    storage::{Repository, StorageError},
};

fn connection_actions(
    repo: &Repository,
    key: &str,
) -> Result<Vec<AssetDetailAction>, StorageError> {
    if let Some(id) = key
        .strip_prefix("server:")
        .and_then(|id| id.parse::<i64>().ok())
    {
        let Some(server) = repo
            .display_server_records(false)?
            .into_iter()
            .find(|server| server.id == id)
        else {
            return Ok(Vec::new());
        };
        let mut actions = Vec::new();
        for entry in repo.inventory_entries()?.into_iter().filter(|entry| {
            entry.kind == 0
                && !entry.hidden
                && !entry.details.pending_confirmation
                && entry.details.protocol.eq_ignore_ascii_case("SSH")
                && entry.hosts.contains(&id)
        }) {
            let mut details = entry.details.clone();
            details.address = server.ip_address.clone();
            if let Ok((_, target)) = crate::operational::connection_target(&details) {
                actions.push(AssetDetailAction {
                    label: format!(
                        "{} ({})",
                        crate::localization::text("Open SSH terminal"),
                        details.ports
                    )
                    .into(),
                    value: target.into(),
                    browser: false,
                });
            }
        }
        return Ok(actions);
    }
    let Some(id) = key
        .strip_prefix("service:")
        .and_then(|id| id.parse::<i64>().ok())
    else {
        return Ok(Vec::new());
    };
    let Some(entry) = repo
        .inventory_entries()?
        .into_iter()
        .find(|entry| entry.id == id && !entry.hidden)
    else {
        return Ok(Vec::new());
    };
    if entry.details.pending_confirmation {
        return Ok(Vec::new());
    }
    let hosts = if entry.details.address.trim().is_empty() {
        repo.display_server_records(false)?
            .into_iter()
            .filter(|host| entry.hosts.contains(&host.id))
            .map(|host| (host.name, host.ip_address))
            .collect::<Vec<_>>()
    } else {
        vec![("Recorded address".into(), entry.details.address.clone())]
    };
    let multiple = hosts.len() > 1;
    let mut actions = Vec::new();
    for (name, address) in hosts {
        let mut details = entry.details.clone();
        details.address = address;
        // Reuse the same validation as the service page; never interpolate shell commands.
        let Ok((browser, value)) = crate::operational::connection_target(&details) else {
            continue;
        };
        let label = if browser {
            "Open in browser"
        } else if details.protocol.eq_ignore_ascii_case("SSH") {
            "Open SSH terminal"
        } else {
            "Copy connection address"
        };
        let label = crate::localization::text(label);
        actions.push(AssetDetailAction {
            label: if multiple {
                format!("{label} - {name}")
            } else {
                label
            }
            .into(),
            value: value.into(),
            browser,
        });
    }
    Ok(actions)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InventoryResourceRef {
    pub kind: String,
    pub id: i64,
}

#[derive(Clone, Debug)]
pub struct AssetSummary {
    pub resource: InventoryResourceRef,
    pub name: String,
    pub address: String,
    pub purpose: String,
    pub tags: String,
    pub owner: String,
    pub environment: String,
    pub checked: String,
    pub expires: String,
}

impl AssetSummary {
    pub fn key(&self) -> String {
        format!("{}:{}", self.resource.kind, self.resource.id)
    }
    fn searchable(&self) -> String {
        format!(
            "{} {} {} {} {} {} {}",
            self.name,
            self.address,
            self.purpose,
            self.tags,
            self.owner,
            self.environment,
            self.resource.kind
        )
        .to_lowercase()
    }
}

fn context<'a>(
    all: &'a crate::asset_context::ContextIndex,
    kind: &str,
    id: i64,
) -> Option<&'a ContextRecord> {
    all.get(&(kind.into(), id))
}

pub fn assets(repo: &Repository) -> Result<Vec<AssetSummary>, StorageError> {
    let contexts = repo.asset_contexts()?;
    let servers = repo.display_server_records(false)?;
    let entries = repo.inventory_entries()?;
    let server_names = servers
        .iter()
        .map(|s| (s.id, s.name.as_str()))
        .collect::<HashMap<_, _>>();
    let mut out = Vec::new();
    for s in &servers {
        let c = context(&contexts, "server", s.id);
        out.push(AssetSummary {
            resource: InventoryResourceRef {
                kind: "server".into(),
                id: s.id,
            },
            name: s.name.clone(),
            address: s.ip_address.clone(),
            purpose: s.purpose.clone(),
            tags: s.tags.join(", "),
            owner: c.map(|c| c.data.owner.clone()).unwrap_or_default(),
            environment: c
                .filter(|c| !c.data.environment.is_empty())
                .map(|c| c.data.environment.clone())
                .unwrap_or_else(|| s.environment.clone()),
            checked: c.and_then(|c| c.verified_at.clone()).unwrap_or_default(),
            expires: String::new(),
        });
    }
    for e in entries.iter().filter(|e| !e.hidden) {
        let kind = if e.kind == 0 { "service" } else { "domain" };
        let c = context(&contexts, kind, e.id);
        let host_names = e
            .hosts
            .iter()
            .filter_map(|id| server_names.get(id).copied())
            .collect::<Vec<_>>()
            .join(", ");
        let address = if e.kind == 0 {
            format!(
                "{} {}{}",
                e.details.protocol,
                e.details.ports,
                if host_names.is_empty() {
                    String::new()
                } else {
                    format!(" · {host_names}")
                }
            )
        } else {
            e.details.name.clone()
        };
        out.push(AssetSummary {
            resource: InventoryResourceRef {
                kind: kind.into(),
                id: e.id,
            },
            name: if e.kind == 0 {
                crate::operational::display_service_name(e, &servers)
            } else {
                e.details.name.clone()
            },
            address,
            purpose: e.details.notes.clone(),
            tags: e.details.tags.clone(),
            owner: c.map(|c| c.data.owner.clone()).unwrap_or_default(),
            environment: c.map(|c| c.data.environment.clone()).unwrap_or_default(),
            checked: c.and_then(|c| c.verified_at.clone()).unwrap_or_default(),
            expires: e.details.expires.clone(),
        });
    }
    for b in repo.businesses()? {
        let c = context(&contexts, "business", b.id);
        out.push(AssetSummary {
            resource: InventoryResourceRef {
                kind: "business".into(),
                id: b.id,
            },
            name: b.name,
            address: String::new(),
            purpose: b.notes,
            tags: b.tags,
            owner: c.map(|c| c.data.owner.clone()).unwrap_or_default(),
            environment: c.map(|c| c.data.environment.clone()).unwrap_or_default(),
            checked: c.and_then(|c| c.verified_at.clone()).unwrap_or_default(),
            expires: String::new(),
        });
    }
    Ok(out)
}

pub fn search<'a>(all: &'a [AssetSummary], query: &str, kind: &str) -> Vec<&'a AssetSummary> {
    let q = query.trim().to_lowercase();
    let mut result = all
        .iter()
        .filter(|a| (kind.is_empty() || a.resource.kind == kind) && a.searchable().contains(&q))
        .collect::<Vec<_>>();
    result.sort_by_cached_key(|a| {
        let n = a.name.to_lowercase();
        (
            if n == q {
                0
            } else if n.starts_with(&q) {
                1
            } else {
                2
            },
            n,
            a.resource.kind.clone(),
            a.resource.id,
        )
    });
    result
}

fn item(a: &AssetSummary) -> WorkspaceItem {
    WorkspaceItem {
        key: a.key().into(),
        title: a.name.clone().into(),
        subtitle: format!(
            "{} · {}",
            a.resource.kind,
            if a.address.is_empty() {
                &a.purpose
            } else {
                &a.address
            }
        )
        .into(),
    }
}

pub fn refresh(w: &AppWindow, repo: &Repository) -> Result<(), StorageError> {
    let all = assets(repo)?;
    refresh_projection(w, repo, &all)
}

pub(crate) fn handover_readiness(
    repo: &Repository,
    all: &[AssetSummary],
) -> Result<(usize, Vec<WorkspaceItem>), StorageError> {
    let contexts = repo.asset_contexts()?;
    let entries = repo
        .inventory_entries()?
        .into_iter()
        .map(|entry| (entry.id, entry))
        .collect::<HashMap<_, _>>();
    let mut incomplete = Vec::new();

    for asset in all {
        let context = contexts
            .get(&(asset.resource.kind.clone(), asset.resource.id))
            .cloned()
            .unwrap_or_default();
        let mut reasons = Vec::new();
        if context.data.owner.trim().is_empty() {
            reasons.push(crate::localization::text("Add a responsible contact"));
        }
        if asset.purpose.trim().is_empty() && context.data.documentation.trim().is_empty() {
            reasons.push(crate::localization::text("Add purpose or a runbook link"));
        }
        if asset.checked.trim().is_empty() || context.review_due {
            reasons.push(crate::localization::text("Check recorded details"));
        }
        if asset.resource.kind == "service"
            && entries
                .get(&asset.resource.id)
                .is_some_and(|entry| entry.details.pending_confirmation)
        {
            reasons.push(crate::localization::text("Confirm the proposed service"));
        }
        if !reasons.is_empty() {
            incomplete.push(WorkspaceItem {
                key: asset.key().into(),
                title: asset.name.clone().into(),
                subtitle: reasons.join(" | ").into(),
            });
        }
    }

    let count = incomplete.len();
    Ok((count, incomplete))
}

fn refresh_projection(
    w: &AppWindow,
    repo: &Repository,
    all: &[AssetSummary],
) -> Result<(), StorageError> {
    crate::refresh_discovery(w, repo)?;
    let types = ["", "server", "service", "domain", "business"];
    w.set_workspace_has_assets(!all.is_empty());
    let kind = types.get(w.get_workspace_type() as usize).unwrap_or(&"");
    let mut found = search(all, w.get_workspace_query().as_str(), kind);
    let (handover_gap_count, handover_gaps) = handover_readiness(repo, all)?;
    if w.get_workspace_handover_only() {
        let keys = handover_gaps
            .iter()
            .map(|row| row.key.as_str())
            .collect::<std::collections::HashSet<_>>();
        found.retain(|asset| keys.contains(asset.key().as_str()));
    }
    let mode = w.get_workspace_sort();
    if mode >= 0 {
        let value = |a: &AssetSummary| {
            match mode / 2 {
                0 => &a.name,
                1 => &a.address,
                2 => &a.resource.kind,
                3 => &a.purpose,
                4 => &a.environment,
                5 => &a.owner,
                _ => &a.checked,
            }
            .to_lowercase()
        };
        found.sort_by_cached_key(|a| (value(a), a.key()));
        if mode % 2 == 1 {
            found.reverse();
        }
    }
    w.set_workspace_businesses(ModelRc::new(VecModel::from(
        all.iter()
            .filter(|a| a.resource.kind == "business")
            .take(5)
            .map(item)
            .collect::<Vec<_>>(),
    )));
    let mut recent = all
        .iter()
        .filter(|a| !a.checked.is_empty())
        .collect::<Vec<_>>();
    recent.sort_by(|a, b| {
        b.checked
            .cmp(&a.checked)
            .then_with(|| a.key().cmp(&b.key()))
    });
    w.set_workspace_recent(ModelRc::new(VecModel::from(
        recent
            .into_iter()
            .take(5)
            .map(|a| WorkspaceItem {
                subtitle: format!("Checked {} UTC", a.checked).into(),
                ..item(a)
            })
            .collect::<Vec<_>>(),
    )));
    w.set_workspace_handover_gap_count(handover_gap_count as i32);
    w.set_workspace_handover_gaps(ModelRc::new(VecModel::from(
        handover_gaps.into_iter().take(5).collect::<Vec<_>>(),
    )));
    let rows = found
        .iter()
        .take(1000)
        .enumerate()
        .map(|(i, a)| {
            crate::tables::row(
                i as i32,
                vec![
                    a.name.clone(),
                    a.address.clone(),
                    a.resource.kind.clone(),
                    a.purpose.clone(),
                    a.environment.clone(),
                    a.owner.clone(),
                    if a.checked.is_empty() {
                        "Not checked".into()
                    } else {
                        a.checked.chars().take(10).collect()
                    },
                ],
            )
        })
        .collect::<Vec<_>>();
    w.set_workspace_rows(ModelRc::new(VecModel::from(rows)));
    w.set_workspace_keys(ModelRc::new(VecModel::from(
        found
            .iter()
            .take(1000)
            .map(|a| slint::SharedString::from(a.key()))
            .collect::<Vec<_>>(),
    )));
    let technical = all.iter().filter(|a| a.resource.kind != "business").count();
    let businesses = all.iter().filter(|a| a.resource.kind == "business").count();
    let managed = technical + businesses;
    w.set_workspace_count(
        crate::localization::format(
            "{} assets | {} technical | {} business groups",
            &[
                managed.to_string(),
                technical.to_string(),
                businesses.to_string(),
            ],
        )
        .into(),
    );
    w.set_workspace_result_status(
        crate::localization::format(
            "{} matching assets{}",
            &[
                found.len().to_string(),
                if found.len() > 1000 {
                    crate::localization::text(" · showing first 1000; refine your search")
                } else {
                    String::new()
                },
            ],
        )
        .into(),
    );
    let global = search(all, w.get_workspace_search_query().as_str(), "");
    w.set_workspace_search_results(ModelRc::new(VecModel::from(
        global.iter().take(50).map(|a| item(a)).collect::<Vec<_>>(),
    )));
    w.set_workspace_search_status(
        crate::localization::format(
            "{} results{}",
            &[
                global.len().to_string(),
                if global.len() > 50 {
                    crate::localization::text(" · showing first 50; refine your search")
                } else {
                    String::new()
                },
            ],
        )
        .into(),
    );
    crate::reminders::refresh(w, repo, all)?;
    Ok(())
}

pub fn details(w: &AppWindow, repo: &Repository, key: &str) -> Result<(), StorageError> {
    let all = assets(repo)?;
    let a = all.iter().find(|a| a.key() == key).ok_or_else(|| {
        StorageError::InvalidImport(
            "This asset is hidden or no longer available. Refresh the workspace.".into(),
        )
    })?;
    let c = repo.asset_context(&a.resource.kind, a.resource.id)?;
    let (_, gaps) = handover_readiness(repo, &all)?;
    let mut fields = vec![
        AssetDetailField {
            label: crate::localization::text("Address / host").into(),
            value: recorded(&a.address).into(),
            copyable: a.resource.kind == "server" && !a.address.is_empty(),
        },
        AssetDetailField {
            label: crate::localization::text("Technical contact").into(),
            value: recorded(&a.owner).into(),
            copyable: false,
        },
        AssetDetailField {
            label: crate::localization::text("Environment").into(),
            value: recorded(&a.environment).into(),
            copyable: false,
        },
    ];
    let actions = connection_actions(repo, key)?;
    if let Some(entry) = repo.inventory_entries()?.into_iter().find(|entry| {
        entry.id == a.resource.id
            && !entry.hidden
            && matches!(
                (a.resource.kind.as_str(), entry.kind),
                ("service", 0) | ("domain", 1)
            )
    }) {
        if entry.kind == 0 {
            fields.insert(
                1,
                AssetDetailField {
                    label: crate::localization::text("Port").into(),
                    value: recorded(&entry.details.ports).into(),
                    copyable: !entry.details.ports.is_empty(),
                },
            );
            fields.insert(
                2,
                AssetDetailField {
                    label: crate::localization::text("Version").into(),
                    value: recorded(&entry.details.version).into(),
                    copyable: false,
                },
            );
            for host in repo
                .display_server_records(false)?
                .iter()
                .filter(|host| entry.hosts.contains(&host.id))
            {
                fields.push(AssetDetailField {
                    label: format!("Host IP - {}", host.name).into(),
                    value: host.ip_address.clone().into(),
                    copyable: true,
                });
            }
            if entry.details.pending_confirmation {
                fields.push(AssetDetailField {
                    label: crate::localization::text("Service confirmation").into(),
                    value: "Review this proposed service in Edit record before connecting.".into(),
                    copyable: false,
                });
            } else if actions.is_empty() {
                fields.push(AssetDetailField {
                    label: crate::localization::text("Connection").into(),
                    value:
                        "Add a valid access host and one service port to enable connection actions."
                            .into(),
                    copyable: false,
                });
            }
        } else {
            fields.push(AssetDetailField {
                label: crate::localization::text("Domain").into(),
                value: a.name.clone().into(),
                copyable: true,
            });
            fields.push(AssetDetailField {
                label: crate::localization::text("Expiry").into(),
                value: recorded(&entry.details.expires).into(),
                copyable: false,
            });
            if !entry.details.cdn.is_empty() {
                fields.push(AssetDetailField {
                    label: crate::localization::text("CDN / proxy").into(),
                    value: entry.details.cdn.into(),
                    copyable: false,
                });
            }
        }
    }
    if !c.data.backup_contact.is_empty() {
        fields.push(AssetDetailField {
            label: crate::localization::text("Backup contact").into(),
            value: c.data.backup_contact.clone().into(),
            copyable: false,
        });
    }
    fields.push(AssetDetailField {
        label: crate::localization::text("Verification").into(),
        value: c.verification().into(),
        copyable: false,
    });
    if let Some(gap) = gaps.iter().find(|gap| gap.key == key) {
        fields.push(AssetDetailField {
            label: crate::localization::text("Handover follow-up").into(),
            value: gap.subtitle.clone(),
            copyable: false,
        });
    }
    w.set_workspace_detail_fields(ModelRc::new(VecModel::from(fields)));
    w.set_workspace_detail_actions(ModelRc::new(VecModel::from(actions)));
    w.set_workspace_detail_title(a.name.clone().into());
    w.set_workspace_detail_kind(a.resource.kind.clone().into());
    w.set_workspace_detail_notes(a.purpose.clone().into());
    w.set_workspace_detail_documentation(if c.data.documentation_state == 3 {
        c.data.documentation.clone().into()
    } else {
        "".into()
    });
    let mut text = format!(
        "{}\n{}\n\nAddress / service: {}\nPurpose: {}\nEnvironment: {}\nContact: {}\nLast checked: {}\nSource: {}",
        a.name,
        a.resource.kind,
        recorded(&a.address),
        recorded(&a.purpose),
        recorded(&a.environment),
        recorded(&a.owner),
        recorded(&a.checked),
        recorded(&c.data.source)
    );
    if !a.expires.is_empty() {
        text.push_str(&format!("\nExpiry date: {}", a.expires));
    }
    if (a.resource.kind == "service" || a.resource.kind == "domain")
        && let Some(entry) = repo
            .inventory_entries()?
            .into_iter()
            .find(|e| e.id == a.resource.id)
    {
        let d = entry.details;
        if a.resource.kind == "service" {
            text.push_str(&format!(
                "\nVersion: {}\nConnection: {}\nStatus: {}",
                recorded(&d.version),
                recorded(&d.address),
                if d.pending_confirmation {
                    "Pending confirmation"
                } else {
                    "Recorded; not live monitored"
                }
            ));
        } else {
            text.push_str(&format!(
                "\nParent domain: {}\nRegistrar: {}\nRegistration date: {}\nCDN: {}",
                recorded(&d.parent),
                recorded(&d.registrar),
                recorded(&d.registered),
                recorded(&d.cdn)
            ));
        }
    }
    text.push_str(&format!(
        "\n\nBackup contact: {}\nDocumentation: {}\nVerification: {}\n\nHandover follow-up: {}\n\nInformation is manually recorded, not a live health check.",
        recorded(&c.data.backup_contact),
        match c.data.documentation_state {
            1 => "Unknown",
            2 => "Not applicable",
            3 => &c.data.documentation,
            _ => "Not recorded",
        },
        c.verification(),
        gaps.iter().find(|gap| gap.key == key).map(|gap| gap.subtitle.as_str()).unwrap_or("No missing handover basics")
    ));
    let index = all.iter().map(|a| (a.key(), a)).collect::<HashMap<_, _>>();
    let mut related = Vec::new();
    for link in repo.resource_links()? {
        let source = format!("{}:{}", link.source_type, link.source_id);
        let target = format!("{}:{}", link.target_type, link.target_id);
        let other = if source == key {
            Some((target, link.relation_type.replace('_', " ")))
        } else if target == key {
            Some((
                source,
                format!("{} this asset", link.relation_type.replace('_', " ")),
            ))
        } else {
            None
        };
        if let Some((other, label)) = other
            && let Some(b) = index.get(&other)
        {
            related.push(WorkspaceItem {
                key: other.into(),
                title: b.name.clone().into(),
                subtitle: format!("{} · {}", label, b.resource.kind).into(),
            });
        }
    }
    related.sort_by(|a, b| a.title.cmp(&b.title));
    related.dedup_by(|a, b| a.key == b.key);
    let mut activity = String::new();
    let history = repo.resource_history(&a.resource.kind, a.resource.id)?;
    activity.push_str("Recent activity (up to 100 entries)\n");
    if history.is_empty() {
        activity.push_str("No recorded activity. Earlier history may not be available.");
    }
    for h in history {
        activity.push_str(&format!(
            "\n{} UTC · {} · {}",
            h.occurred_at, h.action, h.summary
        ));
    }
    if a.resource.kind == "domain" {
        activity.push_str("\n\nManual expiry review history (up to 100 entries)");
        let mut stmt = repo.connection.prepare("SELECT occurred_at,action,source_date,actor FROM reminder_activity WHERE resource_id=?1 ORDER BY id DESC LIMIT 100")?;
        let events = stmt.query_map([a.resource.id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for event in events {
            let (time, action, date, actor) = event?;
            activity.push_str(&format!(
                "\n{time} UTC | {actor}: {action} recorded expiry {date}"
            ));
        }
    }
    w.set_workspace_detail_history(activity.into());
    w.set_workspace_detail_text(text.into());
    w.set_workspace_detail_key(key.into());
    w.set_workspace_related(ModelRc::new(VecModel::from(related)));
    w.set_workspace_detail_open(true);
    Ok(())
}

/// Stable native page IDs; unknown legacy/invalid settings fall back to Overview.
pub fn startup_page(repo: &Repository) -> i32 {
    repo.connection
        .query_row(
            "SELECT value FROM app_settings WHERE key='workspace_page'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .filter(|v| valid_page(*v))
        .unwrap_or(8)
}
fn valid_page(page: i32) -> bool {
    matches!(page, 0 | 1 | 2 | 4..=13)
}
pub fn remember_page(repo: &Repository, page: i32) -> Result<(), StorageError> {
    if valid_page(page) {
        repo.connection.execute("INSERT INTO app_settings(key,value) VALUES('workspace_page',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at=CURRENT_TIMESTAMP WHERE value<>excluded.value",[page.to_string()])?;
    }
    Ok(())
}

fn recorded(s: &str) -> &str {
    if s.is_empty() { "Not recorded" } else { s }
}
fn report(w: &AppWindow, result: Result<(), StorageError>) {
    if let Err(e) = result {
        w.set_workspace_error(e.to_string().into());
    } else {
        w.set_workspace_error("".into());
    }
}

/// Poll only SQLite revision counters; rebuild visible projections after a write.
/// This also catches existing editors/importers without duplicating their transactions.
pub fn setup(window: &AppWindow, repo: Rc<RefCell<Repository>>) {
    let weak = window.as_weak();
    let action_repo = repo.clone();
    window.on_workspace_connect(move |index| {
        let Some(w) = weak.upgrade() else { return };
        let result = (|| {
            if index < 0 {
                return Ok(());
            }
            let actions =
                connection_actions(&action_repo.borrow(), w.get_workspace_detail_key().as_str())?;
            let action = actions.get(index as usize).ok_or_else(|| {
                StorageError::InvalidImport(
                    "This connection changed. Reopen the asset details.".into(),
                )
            })?;
            if action.browser {
                webbrowser::open(action.value.as_str()).map_err(|error| {
                    StorageError::InvalidImport(format!("Could not open browser: {error}"))
                })?;
                crate::show_status(
                    &w,
                    "Opened recorded service address; availability is not monitored.",
                );
            } else if action.value.starts_with("ssh -p ") {
                if !w.get_demo_mode() {
                    crate::operations::open_ssh(action.value.as_str()).map_err(|error| {
                        StorageError::InvalidImport(format!("Could not open SSH terminal: {error}"))
                    })?;
                }
            } else {
                w.invoke_copy_value(action.value.clone(), "Connection".into());
            }
            Ok(())
        })();
        report(&w, result);
    });
    let weak = window.as_weak();
    let document_repo = repo.clone();
    window.on_workspace_open_documentation(move || {
        let Some(w) = weak.upgrade() else { return };
        let key = w.get_workspace_detail_key();
        let result = (|| {
            let Some((kind, id)) = key.split_once(':') else {
                return Ok(());
            };
            let Ok(id) = id.parse::<i64>() else {
                return Ok(());
            };
            let context = document_repo.borrow().asset_context(kind, id)?;
            if context.data.documentation_state == 3 {
                w.invoke_open_documentation(context.data.documentation.into());
            }
            Ok(())
        })();
        report(&w, result);
    });
    if let Ok(saved) = repo.borrow().connection.query_row(
        "SELECT value FROM app_settings WHERE key='workspace_directory_layout'",
        [],
        |r| r.get::<_, String>(0),
    ) && let Ok((widths, fitted)) = serde_json::from_str::<(Vec<f32>, bool)>(&saved)
        && widths.len() == 9
        && widths
            .iter()
            .all(|v| v.is_finite() && *v >= 72.0 && *v <= 3000.0)
    {
        window.set_workspace_column_widths(ModelRc::new(VecModel::from(widths)));
        window.set_workspace_fitted(fitted);
    }
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_workspace_save_layout(move || {
        let Some(w)=weak.upgrade() else { return };
        let widths=w.get_workspace_column_widths().iter().collect::<Vec<_>>();
        let result=(|| {
            let value=serde_json::to_string(&(widths,w.get_workspace_fitted()))?;
            r.borrow().connection.execute("INSERT INTO app_settings(key,value) VALUES('workspace_directory_layout',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE value<>excluded.value",[value])?;
            Ok(())
        })();
        report(&w,result);
    });
    let weak = window.as_weak();
    let r = repo.clone();
    let previous = std::cell::Cell::new(None);
    window.on_workspace_sync(move || {
        let Some(w) = weak.upgrade() else { return };
        let r = r.borrow();
        let revision = r.connection.query_row(
            "SELECT total_changes(), (SELECT data_version FROM pragma_data_version)",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        );
        let Ok(revision) = revision else { return };
        if previous.get() == Some(revision) {
            return;
        }
        previous.set(Some(revision));
        if w.get_workspace_search_open()
            || w.get_workspace_detail_open()
            || matches!(w.get_active_tab(), 8 | 9 | 13)
        {
            report(&w, refresh(&w, &r));
            if w.get_workspace_detail_open() {
                let result = details(&w, &r, w.get_workspace_detail_key().as_str());
                if result.is_err() {
                    w.set_workspace_detail_open(false);
                }
                report(&w, result);
            }
        }
    });
    let weak = window.as_weak();
    let r = repo.clone();
    let cache = RefCell::new(None::<((i64, i64, bool), Vec<AssetSummary>)>);
    window.on_workspace_refresh(move || {
        if let Some(w) = weak.upgrade() {
            let r = r.borrow();
            let result = (|| {
                let revision = r.connection.query_row(
                    "SELECT total_changes(), (SELECT data_version FROM pragma_data_version)",
                    [],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
                )?;
                let revision = (revision.0, revision.1, w.get_demo_mode());
                let mut cache = cache.borrow_mut();
                if cache
                    .as_ref()
                    .is_none_or(|(version, _)| *version != revision)
                {
                    *cache = Some((revision, assets(&r)?));
                }
                if let Some((_, all)) = cache.as_ref() {
                    refresh_projection(&w, &r, all)?;
                }
                Ok(())
            })();
            report(&w, result);
        }
    });
    let history = Rc::new(RefCell::new(Vec::<String>::new()));
    let weak = window.as_weak();
    let r = repo.clone();
    let h = history.clone();
    window.on_workspace_open(move |key| {
        if let Some(w) = weak.upgrade() {
            if w.get_workspace_detail_open() {
                let previous = w.get_workspace_detail_key().to_string();
                if previous != key.as_str() {
                    h.borrow_mut().push(previous);
                }
            } else {
                h.borrow_mut().clear();
            }
            report(&w, details(&w, &r.borrow(), key.as_str()));
            w.set_workspace_can_back(!h.borrow().is_empty());
        }
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_workspace_back(move || {
        if let Some(w) = weak.upgrade() {
            if let Some(key) = history.borrow_mut().pop() {
                report(&w, details(&w, &r.borrow(), &key));
            }
            w.set_workspace_can_back(!history.borrow().is_empty());
        }
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_workspace_reminder_action(move |key, action| {
        if let Some(w) = weak.upgrade() {
            let changed = { crate::reminders::act(&mut r.borrow_mut(), key.as_str(), action) };
            let result = changed.and_then(|()| refresh(&w, &r.borrow()));
            report(&w, result);
        }
    });
    let weak = window.as_weak();
    window.on_workspace_map(move |key| {
        if let Some(w) = weak.upgrade() {
            w.set_workspace_detail_open(false);
            w.invoke_tab_selected(7);
            w.invoke_topology_view_action(6, key);
        }
    });
    let weak = window.as_weak();
    window.on_workspace_edit(move |key| {
        if let Some(w) = weak.upgrade() {
            let Some((kind, id)) = key.split_once(':') else {
                return;
            };
            let Ok(id) = id.parse::<i32>() else { return };
            w.set_workspace_detail_open(false);
            w.invoke_topology_open(kind.into(), id);
        }
    });
    let weak = window.as_weak();
    window.on_workspace_review(move |key| {
        if let Some(w) = weak.upgrade() {
            if let Some(id) = key
                .strip_prefix("work:")
                .and_then(|s| s.parse::<i32>().ok())
            {
                w.invoke_tab_selected(12);
                w.invoke_work_selected(id);
            } else if key.starts_with("domain:") {
                let parts = key.split(':').collect::<Vec<_>>();
                if parts.len() == 3 {
                    w.invoke_workspace_open(format!("domain:{}", parts[1]).into());
                    w.set_workspace_reminder_key(key);
                }
            }
        }
    });
    let weak = window.as_weak();
    let r = repo;
    window.on_workspace_new(move |kind| {
        if let Some(w) = weak.upgrade() {
            match kind {
                0 => {
                    crate::clear_editor(&w);
                    w.invoke_tab_selected(0);
                    w.set_server_editor_open(true);
                }
                1 | 2 => {
                    w.invoke_tab_selected(if kind == 1 { 4 } else { 5 });
                    w.invoke_inventory_new(if kind == 1 { 0 } else { 1 });
                    w.set_inventory_editor_requested(true);
                }
                3 => {
                    w.invoke_tab_selected(6);
                    w.invoke_business_select(0);
                    w.set_business_editor_open(true);
                }
                4 => {
                    w.invoke_tab_selected(1);
                }
                5 => {
                    w.invoke_tab_selected(12);
                    let _ = crate::set_work_rows(&w, &r.borrow(), &crate::WorkListState::default());
                }
                6 => w.invoke_tab_selected(10),
                7 => w.invoke_tab_selected(11),
                8 => {
                    w.invoke_tab_selected(0);
                    w.invoke_open_server_import();
                }
                _ => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn details_copy_connection_without_entering_editor() -> Result<(), StorageError> {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let mut repository = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repository)?;
        let id = repository
            .inventory_entries()?
            .into_iter()
            .find(|entry| entry.details.name == "PostgreSQL primary")
            .expect("database")
            .id;
        let repo = Rc::new(RefCell::new(repository));
        let w = AppWindow::new().expect("window");
        setup(&w, repo.clone());
        w.set_onboarding_open(false);
        w.set_active_tab(4);
        let copied = Rc::new(RefCell::new(String::new()));
        let capture = copied.clone();
        w.on_copy_value(move |value, _| *capture.borrow_mut() = value.to_string());
        w.invoke_workspace_open(format!("service:{id}").into());
        w.show().expect("show");
        slint::platform::update_timers_and_animations();
        ElementHandle::find_by_accessible_label(&w, "Copy Port")
            .next()
            .expect("copy port")
            .invoke_accessible_default_action();
        assert_eq!(copied.borrow().as_str(), "5432");
        w.invoke_workspace_connect(0);
        assert!(copied.borrow().ends_with(":5432"));
        assert!(!w.get_inventory_editor_requested());
        Ok(())
    }
    #[test]
    fn connection_actions_use_visible_hosts_and_respect_pending_confirmation()
    -> Result<(), StorageError> {
        let mut repo = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repo)?;
        let mut entry = repo
            .inventory_entries()?
            .into_iter()
            .find(|entry| {
                entry.kind == 0 && entry.details.protocol.eq_ignore_ascii_case("postgresql")
            })
            .expect("database");
        let key = format!("service:{}", entry.id);
        let initial = connection_actions(&repo, &key)?;
        assert_eq!(initial.len(), 1);
        assert!(initial[0].value.ends_with(":5432"));
        assert!(!initial[0].browser);
        let hosts = repo.display_server_records(false)?;
        entry.hosts = hosts.iter().take(2).map(|host| host.id).collect();
        repo.save_inventory(
            entry.id,
            entry.kind,
            entry.details.clone(),
            &entry.hosts,
            None,
        )?;
        let actions = connection_actions(&repo, &key)?;
        assert_eq!(actions.len(), 2);
        assert!(actions.iter().all(|action| action.label.contains(" - ")));
        assert_ne!(actions[0].value, actions[1].value);
        entry.details.pending_confirmation = true;
        // Proposed records are persisted by migration/discovery, not the manual Save command.
        repo.connection.execute("UPDATE operational_inventory SET data=json_set(data,'$.pending_confirmation',json('true')) WHERE id=?1",[entry.id])?;
        assert!(connection_actions(&repo, &key)?.is_empty());
        Ok(())
    }
    #[test]
    fn server_connection_uses_only_selected_host() -> Result<(), StorageError> {
        let mut repo = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repo)?;
        let hosts = repo.display_server_records(false)?;
        assert!(hosts.len() >= 2);
        let mut entry = repo
            .inventory_entries()?
            .into_iter()
            .find(|entry| entry.kind == 0)
            .expect("fixture service");
        entry.details.protocol = "SSH".into();
        entry.details.ports = "2222".into();
        entry.details.pending_confirmation = false;
        entry.details.address.clear();
        repo.save_inventory(
            entry.id,
            entry.kind,
            entry.details,
            &[hosts[0].id, hosts[1].id],
            None,
        )?;
        for host in hosts.iter().take(2) {
            let actions = connection_actions(&repo, &format!("server:{}", host.id))?;
            let expected = format!("ssh -p 2222 {}", host.ip_address);
            assert!(actions.iter().any(|action| action.value == expected));
            assert!(
                actions
                    .iter()
                    .all(|action| action.value.ends_with(host.ip_address.as_str()))
            );
        }
        Ok(())
    }
    #[test]
    fn search_is_literal_and_resource_ids_are_typed() {
        let a = AssetSummary {
            resource: InventoryResourceRef {
                kind: "server".into(),
                id: 1,
            },
            name: "100%_db'".into(),
            address: "2001:db8::1".into(),
            purpose: "Production".into(),
            tags: "db".into(),
            owner: "Alex".into(),
            environment: "Production".into(),
            checked: String::new(),
            expires: String::new(),
        };
        let mut b = a.clone();
        b.resource.kind = "service".into();
        b.name = "PostgreSQL".into();
        let all = vec![a, b];
        assert_ne!(all[0].key(), all[1].key());
        assert_eq!(search(&all, "%_", "").len(), 1);
        assert_eq!(search(&all, "Alex", "").len(), 2);
        assert_eq!(search(&all, "2001:db8", "service").len(), 1);
        assert!(search(&all, "secret-sentinel", "").is_empty());
    }

    #[test]
    fn handover_readiness_names_specific_follow_up_actions() -> Result<(), StorageError> {
        let mut repo = Repository::in_memory()?;
        repo.save_server(
            None,
            &crate::domain::ServerDraft {
                name: "Primary".into(),
                ip_address: "203.0.113.10".into(),
                ports: "22".into(),
                tags: vec!["test".into()],
                purpose: "Customer API".into(),
                environment: "Production".into(),
                status: "Active".into(),
            },
        )?;
        let all = assets(&repo)?;
        let (count, rows) = handover_readiness(&repo, &all)?;
        assert_eq!(count, 2, "server and proposed SSH service need review");
        let service = rows
            .iter()
            .find(|row| row.title.contains("SSH"))
            .expect("proposed SSH service");
        assert!(service.subtitle.contains("Confirm the proposed service"));
        assert!(service.subtitle.contains("Add a responsible contact"));
        Ok(())
    }

    #[test]
    fn handover_filter_keeps_all_gaps_and_updates_after_edit() -> Result<(), StorageError> {
        i_slint_backend_testing::init_no_event_loop();
        let mut repo = Repository::in_memory()?;
        for n in 0..7 {
            repo.save_business(0, &format!("Business {n}"), "test", "Runbook")?;
        }
        let w = AppWindow::new().expect("window");
        w.set_workspace_handover_only(true);
        refresh(&w, &repo)?;
        assert_eq!(w.get_workspace_handover_gap_count(), 7);
        assert_eq!(w.get_workspace_handover_gaps().row_count(), 5);
        assert_eq!(w.get_workspace_rows().row_count(), 7);
        let id = repo.businesses()?[0].id;
        repo.save_business_with_context(
            id,
            "Reviewed business",
            "test",
            "Runbook",
            Some(&crate::AssetContextForm {
                owner: "Operations".into(),
                checked_now: true,
                ..Default::default()
            }),
        )?;
        refresh(&w, &repo)?;
        assert_eq!(w.get_workspace_rows().row_count(), 6);
        w.set_workspace_query("Business 6".into());
        refresh(&w, &repo)?;
        assert_eq!(w.get_workspace_rows().row_count(), 1);
        Ok(())
    }
    #[test]
    fn projection_uses_live_inventory_and_excludes_custom_secret_values() -> Result<(), StorageError>
    {
        let mut r = Repository::in_memory()?;
        r.save_server(
            None,
            &crate::domain::ServerDraft {
                name: "Primary".into(),
                ip_address: "203.0.113.10".into(),
                ports: "22".into(),
                tags: vec!["test".into()],
                purpose: "Customer API".into(),
                environment: "Production".into(),
                status: "Active".into(),
            },
        )?;
        let column = r.save_server_column(None, "Private note", "text", "")?;
        let server = r.server_records()?[0].id;
        r.connection.execute("INSERT INTO server_custom_values(server_id,column_id,value) VALUES(?1,?2,'secret-sentinel-unique')",rusqlite::params![server,column])?;
        let all = assets(&r)?;
        assert!(search(&all, "secret-sentinel-unique", "").is_empty());
        assert!(all.iter().any(|a| a.name == "Primary"));
        assert!(all.iter().any(|a| a.resource.kind == "service"));
        assert_eq!(search(&all, "203.0.113.10", "server").len(), 1);
        Ok(())
    }
    #[test]
    fn details_traversal_is_read_only_and_live_edits_refresh() -> Result<(), StorageError> {
        use slint::Model;
        i_slint_backend_testing::init_no_event_loop();
        let mut repository = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repository)?;
        let repo = Rc::new(RefCell::new(repository));
        let w = AppWindow::new().expect("test window");
        crate::topology::setup(&w, repo.clone());
        crate::operational::setup(&w, repo.clone());
        setup(&w, repo.clone());
        w.set_onboarding_open(false);
        w.invoke_workspace_refresh();
        let service = assets(&repo.borrow())?
            .into_iter()
            .find(|a| a.name == "PostgreSQL primary")
            .expect("demo service");
        let before: i64 =
            repo.borrow()
                .connection
                .query_row("SELECT total_changes()", [], |r| r.get(0))?;
        w.invoke_workspace_open(service.key().into());
        assert!(w.get_workspace_detail_text().contains("5432"));
        assert!(w.get_workspace_detail_text().contains("Alex"));
        let host = w
            .get_workspace_related()
            .iter()
            .find(|i| i.key.starts_with("server:"))
            .expect("hosting server");
        w.invoke_workspace_open(host.key.clone());
        assert!(w.get_workspace_can_back());
        w.invoke_workspace_back();
        assert_eq!(w.get_workspace_detail_key(), service.key());
        let after: i64 = repo
            .borrow()
            .connection
            .query_row("SELECT total_changes()", [], |r| r.get(0))?;
        assert_eq!(before, after, "viewing must never write");
        w.invoke_workspace_sync();
        repo.borrow_mut()
            .set_inventory_hidden(service.resource.id, true)?;
        w.invoke_workspace_sync();
        assert!(!w.get_workspace_detail_open());
        assert!(w.get_workspace_error().contains("no longer available"));
        assert!(
            !w.get_workspace_keys()
                .iter()
                .any(|key| key == service.key())
        );
        w.invoke_workspace_new(3);
        assert!(w.get_business_editor_open());
        Ok(())
    }

    #[test]
    fn search_large_inventory_measurement() {
        let all = (0..10_000)
            .map(|id| AssetSummary {
                resource: InventoryResourceRef {
                    kind: "server".into(),
                    id,
                },
                name: format!("Server-{id:05}"),
                address: format!("10.0.{}.{}", id / 256, id % 256),
                purpose: "API production".into(),
                tags: "customer".into(),
                owner: "Alex".into(),
                environment: "Production".into(),
                checked: String::new(),
                expires: String::new(),
            })
            .collect::<Vec<_>>();
        let mut durations = Vec::new();
        for _ in 0..20 {
            let start = std::time::Instant::now();
            assert_eq!(search(&all, "Alex", "").len(), 10_000);
            durations.push(start.elapsed());
        }
        durations.sort();
        eprintln!(
            "10,000 public summaries, debug search p95: {:?}; excludes SQLite/model/render and debounce",
            durations[18]
        );
    }
    #[test]
    fn page_preference_keeps_stable_ids_and_rejects_unknown_values() -> Result<(), StorageError> {
        let r = Repository::in_memory()?;
        assert_eq!(startup_page(&r), 8);
        remember_page(&r, 1)?;
        assert_eq!(startup_page(&r), 1);
        remember_page(&r, 99)?;
        assert_eq!(startup_page(&r), 1);
        r.connection.execute(
            "UPDATE app_settings SET value='3' WHERE key='workspace_page'",
            [],
        )?;
        assert_eq!(startup_page(&r), 8);
        Ok(())
    }

    #[test]
    fn search_modal_keyboard_selection_and_editor_guard() -> Result<(), StorageError> {
        use slint::{Model, platform::Key, platform::WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let mut repository = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repository)?;
        let repo = Rc::new(RefCell::new(repository));
        let w = AppWindow::new().expect("window");
        setup(&w, repo);
        w.set_onboarding_open(false);
        w.show().expect("show window");
        w.invoke_open_workspace_search();
        assert!(w.get_workspace_search_open());
        assert!(w.get_workspace_search_results().row_count() > 1);
        let key = w.get_workspace_search_results().row_data(1).unwrap().key;
        for key in [Key::DownArrow, Key::Return] {
            w.window()
                .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
            w.window()
                .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        }
        assert!(!w.get_workspace_search_open());
        assert_eq!(w.get_workspace_detail_key(), key);
        w.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        w.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::Escape.into(),
        });
        assert!(!w.get_workspace_detail_open());
        w.set_active_tab(0);
        w.set_server_editor_open(true);
        w.invoke_open_workspace_search();
        assert!(!w.get_workspace_search_open());
        w.set_server_editor_open(false);
        w.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        w.window()
            .dispatch_event(WindowEvent::KeyPressed { text: "k".into() });
        w.window()
            .dispatch_event(WindowEvent::KeyReleased { text: "k".into() });
        w.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
        assert!(w.get_workspace_search_open());
        Ok(())
    }

    #[test]
    fn search_after_navigation_preserves_hidden_editor_drafts() -> Result<(), StorageError> {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        setup(&w, Rc::new(RefCell::new(Repository::in_memory()?)));
        w.set_onboarding_open(false);
        w.set_asset_shortcuts_open(true);
        w.set_server_editor_open(true);
        w.set_site_editor_open(true);
        w.set_inventory_editor_requested(true);
        w.set_business_editor_open(true);
        w.set_editing_name("Unsaved server".into());
        w.set_editing_site_name("Unsaved bookmark".into());
        w.set_business_name("Unsaved business".into());
        let weak = w.as_weak();
        w.on_tab_selected(move |tab| weak.upgrade().expect("window").set_active_tab(tab));
        w.show().expect("show");
        for owner_tab in [0, 1, 4, 5, 6] {
            w.set_active_tab(owner_tab);
            w.invoke_open_workspace_search();
            assert!(
                !w.get_workspace_search_open(),
                "visible editor: {owner_tab}"
            );
            for destination in ["Overview", "Asset map", "Settings"] {
                ElementHandle::find_by_accessible_label(&w, destination)
                    .next()
                    .expect("navigation")
                    .invoke_accessible_default_action();
                slint::platform::update_timers_and_animations();
                assert_ne!(w.get_active_tab(), owner_tab);
                w.invoke_open_workspace_search();
                assert!(
                    w.get_workspace_search_open(),
                    "{owner_tab} to {destination}"
                );
                w.set_workspace_search_open(false);
                assert_eq!(w.get_editing_name(), "Unsaved server");
                assert_eq!(w.get_editing_site_name(), "Unsaved bookmark");
                assert_eq!(w.get_business_name(), "Unsaved business");
                assert!(w.get_server_editor_open());
                assert!(w.get_site_editor_open());
                assert!(w.get_inventory_editor_requested());
                assert!(w.get_business_editor_open());
                w.set_active_tab(owner_tab);
            }
        }
        Ok(())
    }

    #[test]
    fn search_never_opens_behind_modal_overlays() {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("window");
        w.set_onboarding_open(false);
        w.set_active_tab(8);
        w.show().expect("show");
        let overlays: [fn(&AppWindow, bool); 10] = [
            AppWindow::set_update_dialog_open,
            AppWindow::set_collector_open,
            AppWindow::set_active_checks_open,
            AppWindow::set_handover_preview_open,
            AppWindow::set_restore_confirm_open,
            AppWindow::set_onboarding_open,
            |window, open| {
                if open {
                    window.invoke_open_appearance();
                } else {
                    window.invoke_cancel_appearance();
                }
            },
            AppWindow::set_import_dialog_open,
            AppWindow::set_endpoints_open,
            AppWindow::set_host_details_open,
        ];
        for overlay in overlays {
            overlay(&w, true);
            w.invoke_open_workspace_search();
            assert!(!w.get_workspace_search_open());
            overlay(&w, false);
        }
        w.set_workspace_reminder_key("server:1".into());
        w.invoke_open_workspace_search();
        assert!(!w.get_workspace_search_open());
        w.set_workspace_reminder_key("".into());
        w.invoke_open_workspace_search();
        assert!(w.get_workspace_search_open());
    }
    #[test]
    fn directory_layout_and_workspace_actions_survive_navigation() -> Result<(), StorageError> {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let mut repository = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repository)?;
        let repo = Rc::new(RefCell::new(repository));
        let w = AppWindow::new().expect("window");
        setup(&w, repo.clone());
        w.set_workspace_column_widths(ModelRc::new(VecModel::from(vec![200.0; 9])));
        w.set_workspace_fitted(false);
        w.invoke_workspace_save_layout();
        let next = AppWindow::new().expect("second window");
        setup(&next, repo.clone());
        assert!(!next.get_workspace_fitted());
        assert_eq!(next.get_workspace_column_widths().row_data(0), Some(200.0));
        let weak = w.as_weak();
        w.on_tab_selected(move |tab| weak.upgrade().unwrap().set_active_tab(tab));
        w.set_onboarding_open(false);
        w.show().expect("show window");
        for (width, height) in [(1100, 720), (1440, 900)] {
            w.window().set_size(slint::PhysicalSize::new(width, height));
            for font in 1..=3 {
                w.set_font_size_step(font);
                for page in [8, 9, 13] {
                    w.set_active_tab(page);
                    w.invoke_workspace_refresh();
                    slint::platform::update_timers_and_animations();
                    let label = if page == 13 {
                        "Work inbox"
                    } else {
                        "Add asset"
                    };
                    let action = ElementHandle::find_by_accessible_label(&w, label)
                        .next()
                        .expect("primary action");
                    let origin = action.absolute_position();
                    assert!(origin.x >= 0.0 && origin.y >= 0.0);
                    assert!(
                        origin.x + action.size().width <= width as f32 + 1.0,
                        "{label} outside viewport"
                    );
                    assert!(origin.y + action.size().height <= height as f32 + 1.0);
                }
            }
        }
        let reminder_key = w
            .get_workspace_reminders()
            .row_data(0)
            .expect("demo reminder")
            .key;
        crate::reminders::act(&mut repo.borrow_mut(), reminder_key.as_str(), 0)?;
        w.set_workspace_reminder_filter(1);
        w.invoke_workspace_refresh();
        assert!(
            w.get_workspace_reminders()
                .iter()
                .any(|item| item.key == reminder_key)
        );
        w.set_active_tab(8);
        w.invoke_workspace_refresh();
        assert!(
            w.get_workspace_reminders()
                .iter()
                .all(|item| item.key != reminder_key)
        );
        assert_eq!(
            w.get_workspace_reminder_filter(),
            1,
            "overview must not reset the reminder archive filter"
        );
        w.set_active_tab(13);
        w.invoke_workspace_refresh();
        w.set_asset_shortcuts_open(true);
        w.set_workspace_search_open(true);
        ElementHandle::find_by_accessible_label(&w, "Bookmarks")
            .next()
            .unwrap()
            .invoke_accessible_default_action();
        assert_eq!(
            w.get_active_tab(),
            13,
            "modal must block background navigation"
        );
        w.set_workspace_search_open(false);
        w.invoke_workspace_new(8);
        assert!(w.get_import_dialog_open());
        assert!(!w.get_importing_sites());
        assert_eq!(w.get_active_tab(), 0);
        Ok(())
    }
}
