//! Versioned offline collection with review, explicit field choices and atomic application.
use crate::{
    AppWindow,
    operational::Details,
    storage::{Repository, StorageError},
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{cell::RefCell, collections::HashSet, net::IpAddr, rc::Rc};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Collection {
    schema: u8,
    hostname: String,
    os: String,
    address: String,
    collected_at: String,
    services: Vec<Listener>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Listener {
    name: String,
    port: u16,
    protocol: String,
    version: String,
    bind: String,
}

fn invalid(message: &str) -> StorageError {
    StorageError::InvalidImport(message.into())
}

fn parse(bytes: &[u8]) -> Result<Collection, StorageError> {
    if bytes.len() > 1024 * 1024 {
        return Err(invalid("Collection exceeds 1 MiB"));
    }
    let mut c: Collection = serde_json::from_slice(bytes)?;
    let text =
        |s: &str, max: usize| !s.is_empty() && s.len() <= max && !s.chars().any(char::is_control);
    let valid_date = |date: &str| {
        if date.len() != 20 || !date.is_ascii() {
            return false;
        }
        let digits = |a: usize, b: usize| date[a..b].parse::<u32>().ok();
        let Some(year) = digits(0, 4) else {
            return false;
        };
        let Some(month) = digits(5, 7) else {
            return false;
        };
        let Some(day) = digits(8, 10) else {
            return false;
        };
        let max = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        date.as_bytes()[4] == b'-'
            && date.as_bytes()[7] == b'-'
            && date.as_bytes()[10] == b'T'
            && date.as_bytes()[13] == b':'
            && date.as_bytes()[16] == b':'
            && date.ends_with('Z')
            && year >= 1970
            && day >= 1
            && day <= max
            && digits(11, 13).is_some_and(|v| v < 24)
            && digits(14, 16).is_some_and(|v| v < 60)
            && digits(17, 19).is_some_and(|v| v < 60)
    };
    if c.schema != 1
        || !text(&c.hostname, 100)
        || !matches!(c.os.as_str(), "windows" | "linux")
        || c.address.parse::<IpAddr>().is_err()
        || !valid_date(&c.collected_at)
        || c.services.len() > 256
    {
        return Err(invalid(
            "Invalid collection schema, host, timestamp or listener count",
        ));
    }
    let mut keys = HashSet::new();
    for s in &c.services {
        if s.port == 0
            || s.protocol != "TCP"
            || !text(&s.name, 160)
            || s.version.len() > 120
            || s.version.chars().any(char::is_control)
            || (s.bind != "*" && s.bind.parse::<IpAddr>().is_err())
            || !keys.insert((s.port, s.bind.clone()))
        {
            return Err(invalid(
                "Invalid or duplicate listener; only TCP and IP/wildcard bindings are supported",
            ));
        }
    }
    // IPv4 and IPv6 wildcard sockets represent one host service, not duplicate assets.
    for service in &mut c.services {
        if matches!(service.bind.as_str(), "0.0.0.0" | "::") {
            service.bind = "*".into();
        }
    }
    c.services
        .sort_by(|a, b| (a.port, &a.bind).cmp(&(b.port, &b.bind)));
    c.services
        .dedup_by(|a, b| a.port == b.port && a.bind == b.bind);
    Ok(c)
}

#[derive(Default, Clone)]
struct Choice {
    name: bool,
    version: bool,
}
struct Review {
    collection: Collection,
    choices: Vec<Choice>,
    baseline: String,
}

fn baseline(repo: &Repository) -> Result<String, StorageError> {
    let mut q=repo.connection.prepare("SELECT id,name,ip_address,coalesce(archived_at,''),purpose,tags FROM server_records ORDER BY id")?;
    let servers = q
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut q=repo.connection.prepare("SELECT i.id,i.data,i.hidden,h.server_id FROM operational_inventory i LEFT JOIN operational_hosts h ON h.inventory_id=i.id ORDER BY i.id,h.server_id")?;
    let entries = q
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i32>(2)?,
                r.get::<_, Option<i64>>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(serde_json::to_string(&(servers, entries))?)
}

fn server(repo: &Repository, c: &Collection) -> Result<Option<(i64, String, bool)>, StorageError> {
    let mut q=repo.connection.prepare("SELECT id,name,archived_at IS NOT NULL FROM server_records WHERE ip_address=?1 ORDER BY id")?;
    let rows = q
        .query_map([&c.address], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    if rows.len() > 1 {
        return Err(invalid(
            "Multiple servers share this address. Resolve their identity before importing.",
        ));
    }
    if rows.first().is_some_and(|r: &(i64, String, bool)| r.2) {
        return Err(invalid(
            "This server is hidden. Restore it explicitly before importing.",
        ));
    }
    Ok(rows.into_iter().next())
}

fn matching(
    repo: &Repository,
    host: Option<i64>,
    s: &Listener,
) -> Result<Option<(i64, Details)>, StorageError> {
    let Some(host) = host else { return Ok(None) };
    let mut q=repo.connection.prepare("SELECT i.id,i.data FROM operational_inventory i JOIN operational_hosts h ON h.inventory_id=i.id WHERE i.kind=0 AND h.server_id=?1 ORDER BY i.id")?;
    let rows = q
        .query_map([host], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let host_address: String = repo.connection.query_row(
        "SELECT ip_address FROM server_records WHERE id=?1",
        [host],
        |r| r.get(0),
    )?;
    let mut matches = Vec::new();
    for (id, json) in rows {
        let d: Details = serde_json::from_str(&json)?;
        let bind = if s.bind == "*" || s.bind == "0.0.0.0" || s.bind == "::" {
            ""
        } else {
            &s.bind
        };
        if d.ports == s.port.to_string()
            && (d.transport == "TCP" || d.transport == "Unspecified" || d.transport.is_empty())
            && ((bind.is_empty() && (d.address == host_address || d.address.is_empty()))
                || (!bind.is_empty() && d.address == bind))
        {
            matches.push((id, d));
        }
    }
    if matches.len() > 1 {
        return Err(invalid(
            "Several services match one listener. Resolve duplicate host/port identities first.",
        ));
    }
    if let Some((id, _)) = matches.first() {
        let hidden: bool = repo.connection.query_row(
            "SELECT hidden FROM operational_inventory WHERE id=?1",
            [id],
            |r| r.get(0),
        )?;
        if hidden {
            return Err(invalid(
                "A matching service is hidden. Restore or resolve it before importing.",
            ));
        }
    }
    Ok(matches.pop())
}

fn describe(repo: &Repository, r: &Review, index: usize) -> Result<String, StorageError> {
    let c = &r.collection;
    let host = server(repo, c)?;
    if index == 0 {
        return Ok(format!(
            "{} ({}) • {} • collected {}\nServer name: {}\nObserved name: {}\nAddress: {}\nOnly checked fields replace existing values. Other fields, notes, credentials and relationships are preserved. Missing listeners are never deleted.",
            c.hostname,
            c.os,
            c.address,
            c.collected_at,
            host.as_ref().map(|h| h.1.as_str()).unwrap_or("New server"),
            c.hostname,
            c.address
        ));
    }
    let s = &c.services[index - 1];
    let old = matching(repo, host.map(|h| h.0), s)?;
    Ok(format!(
        "TCP {} • bind {}\nName: {} → {}\nVersion: {} → {}\n{}\nCollection is evidence of a local listener, not proof of external reachability or health.",
        s.port,
        s.bind,
        old.as_ref()
            .map(|v| v.1.name.as_str())
            .unwrap_or("New service"),
        s.name,
        old.as_ref()
            .map(|v| v.1.version.as_str())
            .unwrap_or("Not recorded"),
        if s.version.is_empty() {
            "Not observed"
        } else {
            &s.version
        },
        if old.is_some() {
            "Default: retain existing fields. Choose each replacement explicitly."
        } else {
            "New listener will be added as pending confirmation."
        }
    ))
}

fn apply(repo: &mut Repository, r: &Review) -> Result<(), StorageError> {
    if baseline(repo)? != r.baseline {
        return Err(invalid(
            "Assets changed after preview. Reopen the collection and review again.",
        ));
    }
    let c = &r.collection;
    let host = server(repo, c)?;
    // Resolve all identities before beginning the transaction; failure cannot leave a partial import.
    let matches = c
        .services
        .iter()
        .map(|s| matching(repo, host.as_ref().map(|h| h.0), s))
        .collect::<Result<Vec<_>, _>>()?;
    let tx = repo.connection.transaction()?;
    let host_id = if let Some((id, _, _)) = host {
        if r.choices[0].name {
            tx.execute(
                "UPDATE server_records SET name=?1,updated_at=CURRENT_TIMESTAMP WHERE id=?2",
                params![c.hostname, id],
            )?;
        }
        id
    } else {
        tx.execute("INSERT INTO server_records(name,ip_address,ports,environment,status,purpose,tags,position) VALUES(?1,?2,'22','Unspecified','Recorded','Read-only host collection','',(SELECT coalesce(max(position),-1)+1 FROM server_records))",params![c.hostname,c.address])?;
        let id = tx.last_insert_rowid();
        crate::storage::insert_server_column_defaults(&tx, id)?;
        id
    };
    for (index, (s, old)) in c.services.iter().zip(matches).enumerate() {
        let choice = &r.choices[index + 1];
        if let Some((id, mut d)) = old {
            if choice.name {
                d.name = s.name.clone();
            }
            if choice.version && !s.version.is_empty() {
                d.version = s.version.clone();
            }
            let json = serde_json::to_string(&d)?;
            tx.execute("UPDATE operational_inventory SET verified_at=CASE WHEN data<>?1 THEN NULL ELSE verified_at END,data=?1 WHERE id=?2",params![json,id])?;
        } else {
            let count: i64 =
                tx.query_row("SELECT count(*) FROM operational_inventory", [], |r| {
                    r.get(0)
                })?;
            if count >= 5000 {
                return Err(invalid(
                    "Inventory safety limit reached; entire collection rolled back",
                ));
            }
            let d = Details {
                name: s.name.clone(),
                address: if matches!(s.bind.as_str(), "*" | "0.0.0.0" | "::") {
                    c.address.clone()
                } else {
                    s.bind.clone()
                },
                ports: s.port.to_string(),
                version: s.version.clone(),
                transport: "TCP".into(),
                pending_confirmation: true,
                notes: format!(
                    "Read-only {} collection at {}. Bind: {}. Review reachability before connecting.",
                    c.os, c.collected_at, s.bind
                ),
                ..Default::default()
            };
            tx.execute(
                "INSERT INTO operational_inventory(kind,data) VALUES(0,?1)",
                [serde_json::to_string(&d)?],
            )?;
            tx.execute(
                "INSERT INTO operational_hosts(inventory_id,server_id) VALUES(?1,?2)",
                params![tx.last_insert_rowid(), host_id],
            )?;
        }
    }
    // Add only a proposed SSH access point when absent; never infer running SSH from this default.
    crate::operational::seed_server_services(&tx, host_id, true)?;
    let key = format!("host_collection:{}", c.address);
    tx.execute("INSERT INTO app_settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,serde_json::to_string(c)?])?;
    tx.commit()?;
    Ok(())
}

pub fn setup(w: &AppWindow, repo: Rc<RefCell<Repository>>) {
    let state: Rc<RefCell<Option<Review>>> = Rc::new(RefCell::new(None));
    let weak = w.as_weak();
    let r = repo.clone();
    let s = state.clone();
    w.on_choose_collector(move || {
        let Some(w) = weak.upgrade() else { return };
        if w.get_demo_mode() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("ITGLA host collection", &["json"])
            .pick_file()
        else {
            return;
        };
        let result = (|| {
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .map_err(|_| invalid("Could not open collection file"))?
                .take(1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| invalid("Could not read collection file"))?;
            let collection = parse(&bytes)?;
            let mut labels = vec!["Server".into()];
            labels.extend(
                collection
                    .services
                    .iter()
                    .map(|s| format!("TCP {} • {}", s.port, s.bind).into()),
            );
            let review = Review {
                choices: vec![Choice::default(); collection.services.len() + 1],
                collection,
                baseline: baseline(&r.borrow())?,
            };
            // Validate every identity before presenting a confirm action.
            let host = server(&r.borrow(), &review.collection)?;
            for listener in &review.collection.services {
                matching(&r.borrow(), host.as_ref().map(|h| h.0), listener)?;
            }
            w.set_collector_items(ModelRc::new(VecModel::from(labels)));
            w.set_collector_index(0);
            w.set_collector_use_name(false);
            w.set_collector_use_version(false);
            w.set_collector_summary(describe(&r.borrow(), &review, 0)?.into());
            *s.borrow_mut() = Some(review);
            w.set_collector_open(true);
            Ok::<_, StorageError>(())
        })();
        if let Err(e) = result {
            crate::show_error(&w, &e);
        }
    });
    let weak = w.as_weak();
    let r = repo.clone();
    let s = state.clone();
    w.on_collector_select(move || {
        let Some(w) = weak.upgrade() else { return };
        let state = s.borrow();
        let Some(review) = state.as_ref() else { return };
        let index = w.get_collector_index().max(0) as usize;
        if let Some(choice) = review.choices.get(index) {
            w.set_collector_use_name(choice.name);
            w.set_collector_use_version(choice.version);
            match describe(&r.borrow(), review, index) {
                Ok(text) => w.set_collector_summary(text.into()),
                Err(e) => {
                    w.set_collector_summary(format!("Import was not applied: {e}").into());
                    crate::show_error(&w, &e);
                }
            }
        }
    });
    let weak = w.as_weak();
    let s = state.clone();
    w.on_collector_flags(move || {
        let Some(w) = weak.upgrade() else { return };
        if let Some(review) = s.borrow_mut().as_mut()
            && let Some(choice) = review
                .choices
                .get_mut(w.get_collector_index().max(0) as usize)
        {
            choice.name = w.get_collector_use_name();
            choice.version = w.get_collector_use_version();
        }
    });
    let weak = w.as_weak();
    w.on_apply_collector(move || {
        let Some(w)=weak.upgrade() else{return};
        if !w.get_collector_open() || w.get_demo_mode(){return;}
        let state_ref=state.borrow();
        let Some(review)=state_ref.as_ref() else{return};
        let result=apply(&mut repo.borrow_mut(),review);
        drop(state_ref);
        match result {
            Ok(())=>{
                *state.borrow_mut()=None;
                w.set_collector_open(false);
                w.invoke_workspace_refresh();
                w.invoke_inventory_refresh();
                crate::show_status(&w,"Collection imported. Existing fields were preserved unless selected; review proposed services.");
            },
            Err(e)=>{
                w.set_collector_summary(format!("Import was not applied: {e}").into());
                crate::show_error(&w,&e);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_popup_blocks_background_navigation_and_cancel_is_read_only()
    -> Result<(), StorageError> {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("test window");
        w.set_onboarding_open(false);
        w.set_active_tab(8);
        w.set_font_size_step(3);
        w.set_collector_items(slint::ModelRc::new(slint::VecModel::from(vec![
            "Server".into(),
            "TCP 5432 | 127.0.0.1".into(),
        ])));
        let repo = Rc::new(RefCell::new(Repository::in_memory()?));
        setup(&w, repo.clone());
        let weak = w.as_weak();
        w.on_tab_selected(move |tab| weak.upgrade().expect("window").set_active_tab(tab));
        w.show().expect("show");
        w.set_collector_open(true);
        slint::platform::update_timers_and_animations();
        ElementHandle::find_by_accessible_label(&w, "Assets")
            .next()
            .expect("Assets")
            .invoke_accessible_default_action();
        assert_eq!(w.get_active_tab(), 8);
        assert!(!w.get_asset_shortcuts_open());
        // PopupWindow has its own accessibility root on native backends.
        // Keep this test about background shielding and read-only cancellation;
        // native snapshot evidence checks the actual popup controls.
        assert!(w.get_collector_open());
        w.set_collector_open(false);
        w.invoke_apply_collector();
        assert!(crate::workspace::assets(&repo.borrow())?.is_empty());
        Ok(())
    }
    #[test]
    fn failed_listener_write_rolls_back_host_defaults_and_evidence() -> Result<(), StorageError> {
        let mut repo = Repository::in_memory()?;
        let r = Review {
            collection: sample(),
            choices: vec![Choice::default(); 2],
            baseline: baseline(&repo)?,
        };
        repo.connection.execute_batch("CREATE TRIGGER fail_listener_insert BEFORE INSERT ON operational_inventory BEGIN SELECT RAISE(ABORT,'test listener failure'); END;")?;
        assert!(apply(&mut repo, &r).is_err());
        let count: i64 =
            repo.connection
                .query_row("SELECT count(*) FROM server_records", [], |r| r.get(0))?;
        assert_eq!(count, 0);
        assert!(repo.setting("host_collection:192.0.2.7").is_none());
        Ok(())
    }
    fn sample() -> Collection {
        parse(br#"{"schema":1,"hostname":"db-host","os":"linux","address":"192.0.2.7","collected_at":"2026-11-25T08:00:00Z","services":[{"name":"postgres","port":5432,"protocol":"TCP","version":"17","bind":"127.0.0.1"}]}"#).expect("fixture")
    }
    #[test]
    fn import_is_reviewed_idempotent_and_preserves_manual_fields() -> Result<(), StorageError> {
        let mut repo = Repository::in_memory()?;
        let c = sample();
        let mut r = Review {
            choices: vec![Choice::default(); 2],
            collection: c,
            baseline: baseline(&repo)?,
        };
        apply(&mut repo, &r)?;
        let first = repo.inventory_entries()?.len();
        repo.connection.execute("UPDATE operational_inventory SET data=json_set(data,'$.name','manual name','$.version','manual version','$.notes','keep notes') WHERE json_extract(data,'$.ports')='5432'",[])?;
        r.baseline = baseline(&repo)?;
        apply(&mut repo, &r)?;
        let item = repo
            .inventory_entries()?
            .into_iter()
            .find(|i| i.details.ports == "5432")
            .expect("listener");
        assert_eq!(item.details.name, "manual name");
        assert_eq!(item.details.address, "127.0.0.1");
        assert_eq!(item.details.version, "manual version");
        assert_eq!(repo.inventory_entries()?.len(), first);
        r.baseline = baseline(&repo)?;
        r.choices[1].version = true;
        apply(&mut repo, &r)?;
        let item = repo
            .inventory_entries()?
            .into_iter()
            .find(|i| i.details.ports == "5432")
            .expect("listener");
        assert_eq!(item.details.version, "17");
        assert_eq!(item.details.name, "manual name");
        assert_eq!(item.details.notes, "keep notes");
        assert!(apply(&mut repo, &r).is_err(), "stale review must fail");
        Ok(())
    }
    #[test]
    fn strict_offline_contract_rejects_unknown_fields_bad_dates_and_duplicates() {
        let good = serde_json::json!({"schema":1,"hostname":"host","os":"windows","address":"192.0.2.1","collected_at":"2026-02-30T12:00:00Z","services":[]});
        assert!(parse(&serde_json::to_vec(&good).expect("json")).is_err());
        let mut good = good;
        good["collected_at"] = "2026-11-25T12:00:00Z".into();
        assert!(parse(&serde_json::to_vec(&good).expect("json")).is_ok());
        good["password"] = "secret".into();
        assert!(parse(&serde_json::to_vec(&good).expect("json")).is_err());
        assert!(parse(&vec![b' '; 1024 * 1024 + 1]).is_err());
    }
}
