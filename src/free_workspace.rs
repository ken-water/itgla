//! Free local ownership workflows. No network calls, billing or telemetry.
use std::{cell::RefCell, collections::HashMap, rc::Rc};

use slint::ComponentHandle;

use crate::{
    AppWindow,
    storage::{Repository, StorageError},
};

fn markdown_value(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if c.is_control() {
            out.push(' ');
        } else if matches!(
            c,
            '\\' | '`' | '*' | '_' | '{' | '}' | '[' | ']' | '<' | '>' | '#' | '!' | '|'
        ) {
            out.push('\\');
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out
}

/// Export a reviewable handover document. Never export decrypted credentials.
#[cfg(test)]
pub fn handover_summary(repo: &Repository) -> Result<String, StorageError> {
    handover_document(repo, true)
}

#[cfg(test)]
pub fn handover_document(repo: &Repository, include_notes: bool) -> Result<String, StorageError> {
    handover_scoped(repo, include_notes, None)
}

pub fn handover_scoped(
    repo: &Repository,
    include_notes: bool,
    business: Option<i64>,
) -> Result<String, StorageError> {
    let mut all = crate::workspace::assets(repo)?;
    if let Some(id) = business {
        if !all
            .iter()
            .any(|a| a.resource.kind == "business" && a.resource.id == id)
        {
            return Err(StorageError::InvalidImport(
                "Selected business is hidden or missing".into(),
            ));
        }
        let links = repo.resource_links()?;
        let visible = all
            .iter()
            .map(|a| a.key())
            .collect::<std::collections::HashSet<_>>();
        let mut selected = std::collections::HashSet::from([format!("business:{id}")]);
        let mut queue = std::collections::VecDeque::from([format!("business:{id}")]);
        let mut outgoing: HashMap<String, Vec<String>> = HashMap::new();
        for link in &links {
            if link.target_type != "business" {
                outgoing
                    .entry(format!("{}:{}", link.source_type, link.source_id))
                    .or_default()
                    .push(format!("{}:{}", link.target_type, link.target_id));
            }
        }
        while let Some(key) = queue.pop_front() {
            for next in outgoing.get(&key).into_iter().flatten() {
                if visible.contains(next) && selected.insert(next.clone()) {
                    queue.push_back(next.clone());
                }
            }
        }
        all.retain(|a| selected.contains(&a.key()));
    }
    let names = all.iter().map(|a| (a.key(), a)).collect::<HashMap<_, _>>();
    let contexts = repo.asset_contexts()?;
    let entries = repo
        .inventory_entries()?
        .into_iter()
        .map(|e| (e.id, e))
        .collect::<HashMap<_, _>>();
    let servers = repo.display_server_records(false)?;
    let server_names = servers
        .iter()
        .map(|server| (server.id, server.name.as_str()))
        .collect::<HashMap<_, _>>();
    let generated: String = repo
        .connection
        .query_row("SELECT datetime('now')", [], |row| row.get(0))?;
    let visible_links = repo
        .resource_links()?
        .into_iter()
        .filter(|link| {
            names.contains_key(&format!("{}:{}", link.source_type, link.source_id))
                && names.contains_key(&format!("{}:{}", link.target_type, link.target_id))
        })
        .count();
    let mut out = format!(
        "# ITGLA handover\n\nGenerated (UTC): {generated}\n\nThis file contains manually recorded metadata. It is not a live health check or a full backup. Review names, addresses, contacts, notes and document links before sharing. Saved usernames and passwords are never included. Hidden records are excluded.\n\n## Asset register\n"
    );
    out.push_str(if include_notes {
        "Free-form notes and document links: included.\n"
    } else {
        "Free-form notes, document links and information sources: omitted.\n"
    });
    let line = markdown_value;
    out.push_str(&format!(
        "Scope: {} visible assets, {visible_links} recorded relationships.\n",
        all.len()
    ));
    for a in &all {
        let context = contexts.get(&(a.resource.kind.clone(), a.resource.id));
        out.push_str(&format!(
            "\n### {} ({})\n\n- Address / host: {}\n- Purpose / notes: {}\n- Environment: {}\n- Technical contact: {}\n- Backup contact: {}\n- Tags: {}\n- Last checked: {}{}\n",
            line(&a.name),
            a.resource.kind,
            line(&a.address),
            if include_notes { a.purpose.lines().map(line).collect::<Vec<_>>().join("\n  ") } else { "Omitted from this export".into() },
            line(&a.environment),
            line(&a.owner),
            line(context.map(|c| c.data.backup_contact.as_str()).unwrap_or("")),
            line(&a.tags),
            line(&a.checked),
            context
                .filter(|c| !c.verified_by.is_empty())
                .map(|c| format!(" by {}", line(&c.verified_by)))
                .unwrap_or_default()
        ));
        if let Some(context) = context.filter(|_| include_notes) {
            let documentation_state = match context.data.documentation_state {
                1 => "Unknown",
                2 => "Not applicable",
                3 => "Link available",
                _ => "Not recorded",
            };
            out.push_str(&format!(
                "- Documentation: {}{}\n- Information source: {}\n",
                documentation_state,
                if context.data.documentation.is_empty() {
                    String::new()
                } else {
                    format!(" - {}", line(&context.data.documentation))
                },
                line(&context.data.source)
            ));
        }
        if a.resource.kind == "server"
            && let Some(server) = servers.iter().find(|server| server.id == a.resource.id)
        {
            out.push_str(&format!(
                "- Status: {}\n- Server purpose: {}\n",
                line(&server.status),
                if include_notes {
                    line(&server.purpose)
                } else {
                    "Omitted from this export".into()
                }
            ));
        }
        if let Some(e) = entries.get(&a.resource.id).filter(|e| {
            (e.kind == 0 && a.resource.kind == "service")
                || (e.kind == 1 && a.resource.kind == "domain")
        }) {
            if e.kind == 0 {
                out.push_str(&format!(
                    "- Protocol / transport: {} / {}\n- Ports: {}\n- Version: {}\n- Hosting servers: {}\n- Confirmation: {}\n",
                    line(&e.details.protocol),
                    line(&e.details.transport),
                    line(&e.details.ports),
                    line(&e.details.version),
                    line(
                        &e.hosts
                            .iter()
                            .filter_map(|id| server_names.get(id).copied())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    if e.details.pending_confirmation {
                        "Pending"
                    } else {
                        "Confirmed"
                    }
                ));
            } else {
                out.push_str(&format!(
                    "- Parent domain: {}\n- Registered: {}\n- Expires: {}\n- Registrar: {}\n- CDN / proxy: {}\n- Origin servers: {}\n",
                    line(&e.details.parent),
                    line(&e.details.registered),
                    line(&e.details.expires),
                    line(&e.details.registrar),
                    line(&e.details.cdn),
                    line(
                        &e.hosts
                            .iter()
                            .filter_map(|id| server_names.get(id).copied())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                ));
            }
        }
        let history = repo.resource_history(&a.resource.kind, a.resource.id)?;
        if !history.is_empty() {
            out.push_str("\nRecent changes:\n");
            for event in history.iter().take(5) {
                out.push_str(&format!(
                    "- {}: {} ({})\n",
                    line(&event.occurred_at),
                    line(&event.summary),
                    line(&event.action)
                ));
            }
        }
    }
    out.push_str("\n## Relationships\n");
    for l in repo.resource_links()? {
        let source = format!("{}:{}", l.source_type, l.source_id);
        let target = format!("{}:{}", l.target_type, l.target_id);
        if let (Some(s), Some(t)) = (names.get(&source), names.get(&target)) {
            out.push_str(&format!(
                "- {} ({}) -- {} -- {} ({}){}\n",
                line(&s.name),
                l.source_type,
                l.relation_type.replace('_', " "),
                line(&t.name),
                l.target_type,
                if !include_notes || l.notes.is_empty() {
                    String::new()
                } else {
                    format!(" - {}", line(&l.notes))
                }
            ));
        }
    }
    out.push_str(
        "\n## Before sharing\n\n- Confirm names, addresses, contacts, notes and links are appropriate for the recipient.\n- Check pending service confirmations and review dates.\n- This document does not contain saved usernames or passwords. Keep those in an approved password manager.\n",
    );
    let (_, gaps) = crate::workspace::handover_readiness(repo, &all)?;
    out.push_str("\n## Handover follow-up\n\n");
    if gaps.is_empty() {
        out.push_str("No missing handover basics in visible assets.\n");
    }
    for gap in gaps {
        out.push_str(&format!(
            "- {}: {}\n",
            line(&gap.title),
            line(&gap.subtitle)
        ));
    }
    Ok(out)
}

pub fn setup(window: &AppWindow, repo: Rc<RefCell<Repository>>) {
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_save_full_backup(move || {
        let Some(w) = weak.upgrade() else { return };
        if w.get_demo_mode() { return; }
        if let Some(path) = rfd::FileDialog::new().set_title("Save full database backup (contains sensitive data)").add_filter("SQLite backup", &["db"]).set_file_name("itgla-full-backup.db").save_file() {
            match r.borrow().create_backup(&path) {
                Ok(()) => crate::show_status(&w, &format!("Full backup saved: {}. Store it securely; it is not an encrypted container.", path.display())),
                Err(e) => crate::show_error(&w, &e),
            }
        }
    });
    let weak = window.as_weak();
    window.on_choose_restore(move || {
        let Some(w) = weak.upgrade() else { return };
        if w.get_demo_mode() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Choose full database backup")
            .add_filter("SQLite backup", &["db"])
            .pick_file()
        {
            w.set_restore_source(path.to_string_lossy().as_ref().into());
            w.set_restore_confirm_open(true);
        }
    });
    let weak = window.as_weak();
    let r = repo.clone();
    window.on_confirm_restore(move || {
        let Some(w) = weak.upgrade() else { return };
        if w.get_demo_mode() || !w.get_restore_confirm_open() || w.get_restore_source().is_empty() {
            return;
        }
        let source = std::path::PathBuf::from(w.get_restore_source().as_str());
        match r.borrow_mut().restore_backup(&source) {
            Ok(()) => {
                // Closing prevents stale editors/models from writing into the restored workspace.
                if let Err(e) = slint::quit_event_loop() {
                    crate::show_error(&w, &e);
                }
            }
            Err(e) => {
                w.set_restore_confirm_open(false);
                w.set_restore_source("".into());
                crate::show_error(&w, &e);
            }
        }
    });
    let weak = window.as_weak();
    let repo_for_export = repo.clone();
    window.on_export_handover(move || {
        let Some(w) = weak.upgrade() else { return };
        w.set_handover_include_notes(false);
        let businesses = repo_for_export.borrow().businesses().unwrap_or_default();
        w.set_handover_business_keys(slint::ModelRc::new(slint::VecModel::from(
            std::iter::once("".into())
                .chain(businesses.iter().map(|b| b.id.to_string().into()))
                .collect::<Vec<slint::SharedString>>(),
        )));
        w.set_handover_business_labels(slint::ModelRc::new(slint::VecModel::from(
            std::iter::once("All visible assets".into())
                .chain(businesses.iter().map(|b| b.name.clone().into()))
                .collect::<Vec<slint::SharedString>>(),
        )));
        w.set_handover_business_index(0);
        w.invoke_refresh_handover_preview();
        w.set_handover_preview_open(true);
    });
    let weak = window.as_weak();
    window.on_refresh_handover_preview(move || {
        let Some(w) = weak.upgrade() else { return };
        use slint::Model;
        let business = w
            .get_handover_business_keys()
            .row_data(w.get_handover_business_index().max(0) as usize)
            .and_then(|s| s.parse::<i64>().ok());
        match handover_scoped(&repo.borrow(), w.get_handover_include_notes(), business) {
            Ok(text) => w.set_handover_preview_text(text.into()),
            Err(e) => {
                w.set_handover_preview_text("".into());
                crate::show_error(&w, &e);
            }
        }
    });
    let weak = window.as_weak();
    window.on_save_handover(move || {
        let Some(w) = weak.upgrade() else { return };
        if !w.get_handover_preview_open() || w.get_handover_preview_text().is_empty() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Save reviewed handover document")
            .add_filter("Markdown", &["md"])
            .set_file_name("itgla-handover.md")
            .save_file()
        {
            use std::io::Write;
            // Save exactly the snapshot reviewed in the preview. Never overwrite an existing file.
            let result = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut file| file.write_all(w.get_handover_preview_text().as_bytes()));
            match result {
                Ok(()) => {
                    w.set_handover_preview_open(false);
                    crate::show_status(
                        &w,
                        "Reviewed handover document saved. Store and share it with care.",
                    );
                }
                Err(e) => crate::show_error(&w, &format!("Choose a new filename: {e}")),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn business_handover_does_not_expand_into_unrelated_tenants_on_shared_hosts()
    -> Result<(), StorageError> {
        let mut repo = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repo)?;
        let business: i64 = repo.connection.query_row(
            "SELECT id FROM businesses WHERE archived_at IS NULL ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )?;
        let host: i64 = repo.connection.query_row(
            "SELECT id FROM server_records WHERE archived_at IS NULL ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )?;
        repo.save_inventory(
            0,
            0,
            crate::operational::Details {
                name: "unrelated-tenant-sentinel".into(),
                ports: "60000".into(),
                ..Default::default()
            },
            &[host],
            None,
        )?;
        let scoped = handover_scoped(&repo, false, Some(business))?;
        assert!(!scoped.contains("unrelated-tenant-sentinel"));
        assert!(handover_scoped(&repo, false, None)?.contains("unrelated-tenant-sentinel"));
        repo.connection.execute(
            "UPDATE businesses SET archived_at=CURRENT_TIMESTAMP WHERE id=?1",
            [business],
        )?;
        assert!(handover_scoped(&repo, false, Some(business)).is_err());
        Ok(())
    }

    #[test]
    fn markdown_keeps_user_text_literal() {
        assert_eq!(
            markdown_value("<script>[run](javascript:test)\n# title"),
            "\\<script\\>\\[run\\](javascript:test) \\# title"
        );
    }

    #[test]
    fn preview_excludes_optional_notes_and_cancel_preserves_records() -> Result<(), StorageError> {
        use slint::Model;
        i_slint_backend_testing::init_no_event_loop();
        let mut repository = Repository::in_memory()?;
        crate::topology::reset_demo(&mut repository)?;
        repository
            .connection
            .execute("UPDATE businesses SET notes='optional-note-sentinel'", [])?;
        let repo = Rc::new(RefCell::new(repository));
        let w = AppWindow::new().expect("window");
        setup(&w, repo.clone());
        let count = crate::workspace::assets(&repo.borrow())?.len();
        w.invoke_export_handover();
        assert!(w.get_handover_preview_open());
        assert!(!w.get_handover_include_notes());
        assert!(
            !w.get_handover_preview_text()
                .contains("optional-note-sentinel")
        );
        w.set_handover_include_notes(true);
        w.invoke_refresh_handover_preview();
        assert!(
            w.get_handover_preview_text()
                .contains("optional-note-sentinel")
        );
        w.set_handover_preview_open(false);
        w.invoke_save_handover();
        assert_eq!(crate::workspace::assets(&repo.borrow())?.len(), count);
        assert_eq!(w.get_workspace_related().row_count(), 0);
        Ok(())
    }

    #[test]
    fn guide_import_resets_stale_mapping_and_restore_cancel_does_not_write()
    -> Result<(), StorageError> {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let repo = Rc::new(RefCell::new(Repository::in_memory()?));
        let w = AppWindow::new().expect("test window");
        crate::workspace::setup(&w, repo.clone());
        setup(&w, repo.clone());
        w.set_import_ready(true);
        w.set_importing_sites(true);
        w.set_import_error("stale error".into());
        w.invoke_workspace_new(8);
        assert!(w.get_import_dialog_open());
        assert!(!w.get_import_ready());
        assert!(!w.get_importing_sites());
        assert!(w.get_import_error().is_empty());
        w.set_import_dialog_open(false);
        w.set_onboarding_open(false);
        w.set_active_tab(8);
        w.window().set_size(slint::PhysicalSize::new(1100, 720));
        w.show().expect("show window");
        let weak = w.as_weak();
        w.on_tab_selected(move |tab| weak.upgrade().expect("window").set_active_tab(tab));
        let before: i64 =
            repo.borrow()
                .connection
                .query_row("SELECT total_changes()", [], |r| r.get(0))?;
        w.set_restore_source("not-an-existing-backup.db".into());
        w.set_restore_confirm_open(true);
        let settings = ElementHandle::find_by_accessible_label(&w, "Settings")
            .next()
            .expect("settings");
        settings.invoke_accessible_default_action();
        assert_eq!(w.get_active_tab(), 8, "restore owns the input surface");
        w.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                text: slint::platform::Key::Escape.into(),
            });
        assert!(!w.get_restore_confirm_open());
        assert!(w.get_restore_source().is_empty());
        w.invoke_confirm_restore();
        let after: i64 = repo
            .borrow()
            .connection
            .query_row("SELECT total_changes()", [], |r| r.get(0))?;
        assert_eq!(before, after, "cancelling cannot mutate the database");
        Ok(())
    }

    #[test]
    fn handover_includes_context_and_relationships_but_omits_secrets_and_hidden_records()
    -> Result<(), StorageError> {
        let mut r = Repository::in_memory()?;
        crate::topology::reset_demo(&mut r)?;
        r.connection.execute("UPDATE operational_inventory SET data=json_set(data,'$.notes','private-note-sentinel')", [])?;
        r.connection.execute(
            "UPDATE businesses SET notes='private-business-sentinel'",
            [],
        )?;
        r.connection.execute(
            "UPDATE asset_context SET data=json_set(data,'$.owner','Primary contact','$.backup_contact','Backup contact','$.documentation','https://docs.example.test/runbook','$.documentation_state',3,'$.source','Support ticket 42') WHERE resource_type='service'",
            [],
        )?;
        r.connection.execute(
            "UPDATE resource_links SET notes='Restart standby after failover' WHERE relation_type='replicates_to'",
            [],
        )?;
        #[cfg(windows)]
        {
            let e = r
                .inventory_entries()?
                .into_iter()
                .find(|e| e.kind == 0)
                .expect("demo service");
            let protected = crate::secrets::protect(
                br#"["private-user-sentinel","private-password-sentinel"]"#,
            )
            .map_err(|e| StorageError::InvalidImport(e.into()))?;
            r.save_inventory(e.id, e.kind, e.details, &e.hosts, Some(Some(protected)))?;
        }
        let text = handover_summary(&r)?;
        assert!(text.contains("PostgreSQL primary"));
        assert!(text.contains("5432"));
        assert!(text.contains("## Relationships"));
        assert!(text.contains("private-note-sentinel"));
        assert!(text.contains("private-business-sentinel"));
        assert!(text.contains("https://docs.example.test/runbook"));
        assert!(text.contains("Primary contact"));
        assert!(text.contains("Restart standby after failover"));
        assert!(text.contains("Recent changes:"));
        assert!(!text.contains("private-user-sentinel"));
        assert!(!text.contains("private-password-sentinel"));
        let entry = r
            .inventory_entries()?
            .into_iter()
            .find(|e| e.details.name == "PostgreSQL primary")
            .expect("demo service");
        r.set_inventory_hidden(entry.id, true)?;
        assert!(!handover_summary(&r)?.contains("PostgreSQL primary"));
        Ok(())
    }
}
