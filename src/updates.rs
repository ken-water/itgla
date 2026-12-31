//! Manual upgrades, explicit network preferences and optional anonymous reports.
use crate::{AppWindow, storage::Repository};
use serde::{Deserialize, Serialize};
use slint::ComponentHandle;
use std::{
    cell::RefCell,
    process::{Command, Stdio},
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MANIFEST_URL: &str = "https://itgla.com/release.json";
const EVENTS_URL: &str = "https://itgla.com/api/client-events";
const DOWNLOAD_URL: &str = "https://itgla.com/downloads.html";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn version(value: &str) -> Option<[u32; 3]> {
    let parts = value.split('.').collect::<Vec<_>>();
    if parts.len() != 3 || value.len() > 30 {
        return None;
    }
    let mut out = [0; 3];
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty()
            || part.len() > 9
            || (part.len() > 1 && part.starts_with('0'))
            || !part.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        out[index] = part.parse().ok()?;
    }
    Some(out)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    schema: u8,
    pub version: String,
    download_url: String,
    pub summary: String,
    #[serde(default)]
    pub packages: Vec<crate::in_app_update::Package>,
}

pub fn parse_release(bytes: &[u8]) -> Result<Release, String> {
    if bytes.len() > 16384 {
        return Err("Update response exceeds 16 KiB".into());
    }
    let release: Release = serde_json::from_slice(bytes).map_err(|_| "Invalid update response")?;
    if release.schema != 1
        || version(&release.version).is_none()
        || release.download_url != DOWNLOAD_URL
        || release.summary.len() > 1200
    {
        return Err("Unsupported or unsafe release information".into());
    }
    let mut keys = std::collections::HashSet::new();
    if release.packages.len() > 8
        || release.packages.iter().any(|p| {
            !p.validate(&release.version) || !keys.insert((&p.platform, &p.arch, &p.format))
        })
    {
        return Err("Invalid update package manifest".into());
    }
    Ok(release)
}

pub(crate) fn newer(candidate: &str, installed: &str) -> bool {
    matches!((version(candidate),version(installed)),(Some(a),Some(b)) if a>b)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateEvent {
    event_id: String,
    installation_id: String,
    event: String,
    version: String,
    from_version: Option<String>,
    target_version: Option<String>,
    platform: String,
    arch: String,
}

fn queue_event(
    repo: &Repository,
    name: &str,
    from: Option<String>,
    target: Option<String>,
) -> Result<(), crate::storage::StorageError> {
    if repo.setting("update_reports").as_deref() != Some("1") {
        return Ok(());
    }
    (|| -> Result<(), crate::storage::StorageError> {
        let identity = match repo.setting("update_installation_id") {
            Some(value) => value,
            None => {
                let value: String =
                    repo.connection
                        .query_row("select lower(hex(randomblob(16)))", [], |r| r.get(0))?;
                repo.set_setting("update_installation_id", &value)?;
                value
            }
        };
        let key: String =
            repo.connection
                .query_row("select lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        let mut queue: Vec<UpdateEvent> =
            serde_json::from_str(&repo.setting("update_pending_events").unwrap_or_default())
                .unwrap_or_default();
        // Drop the oldest optional report instead of ever growing without bound.
        if queue.len() >= 32 {
            queue.remove(0);
        }
        queue.push(UpdateEvent {
            event_id: key,
            installation_id: identity,
            event: name.into(),
            version: CURRENT.into(),
            from_version: from,
            target_version: target,
            platform: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
        });
        let json = serde_json::to_string(&queue).map_err(|_| {
            crate::storage::StorageError::InvalidImport("Could not prepare update report".into())
        })?;
        repo.set_setting("update_pending_events", &json)
    })()
}

pub(crate) fn event(repo: &Repository, name: &str, from: Option<String>, target: Option<String>) {
    if let Err(error) = queue_event(repo, name, from, target) {
        eprintln!("Could not save optional update report: {error}");
    }
}

fn curl(url: &str, body: Option<&str>) -> Result<Vec<u8>, String> {
    let mut command = Command::new("curl");
    command.args([
        "--disable",
        "--silent",
        "--show-error",
        "--fail",
        "--proto",
        "=https",
        "--connect-timeout",
        "4",
        "--max-time",
        "10",
        "--max-filesize",
        "16384",
        "--write-out",
        "\n%{http_code}",
        "--user-agent",
        concat!("ITGLA/", env!("CARGO_PKG_VERSION")),
    ]);
    if body.is_some() {
        command.args([
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
        ]);
    }
    command
        .arg(url)
        .stdin(if body.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|_| "Update check needs the system curl program")?;
    if let Some(body) = body {
        use std::io::Write;
        if child
            .stdin
            .take()
            .is_none_or(|mut input| input.write_all(body.as_bytes()).is_err())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Could not send update report".into());
        }
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .ok_or("Missing update response")?
        .take(16390)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > 16389 {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Update response failed or exceeds 16 KiB".into());
    }
    let status = child.wait().map_err(|_| "Update request failed")?;
    if !status.success() {
        return Err("Could not reach ITGLA. Your data is unchanged; retry later.".into());
    }
    let split = bytes
        .iter()
        .rposition(|b| *b == b'\n')
        .ok_or("Missing update HTTP status")?;
    let status =
        std::str::from_utf8(&bytes[split + 1..]).map_err(|_| "Invalid update HTTP status")?;
    if status != if body.is_some() { "202" } else { "200" } {
        return Err("Unexpected update HTTP status; retry later".into());
    }
    bytes.truncate(split);
    if bytes.len() > 16384 {
        return Err("Update response exceeds 16 KiB".into());
    }
    Ok(bytes)
}

struct Outcome {
    release: Option<Result<Release, String>>,
    sent: Vec<String>,
}

fn record_start(repo: &Repository) -> Result<(), crate::storage::StorageError> {
    let tx = repo.connection.unchecked_transaction()?;
    let previous = repo.setting("update_last_version");
    if let Some(previous) = previous.filter(|old| newer(CURRENT, old)) {
        queue_event(repo, "upgraded", Some(previous), Some(CURRENT.into()))?;
    }
    repo.set_setting("update_last_version", CURRENT)?;
    tx.commit()?;
    Ok(())
}

/// Wire independent update preferences and retain a bounded UI polling timer.
pub fn setup(window: &AppWindow, repo: Rc<RefCell<Repository>>) -> slint::Timer {
    window.set_installed_version(CURRENT.into());
    window
        .set_auto_update_check(repo.borrow().setting("update_auto_check").as_deref() == Some("1"));
    window.set_update_reports(repo.borrow().setting("update_reports").as_deref() == Some("1"));
    if let Err(error) = record_start(&repo.borrow()) {
        eprintln!("Could not save version baseline: {error}");
    }
    if let Some(cached) = repo.borrow().setting("update_cached_release")
        && let Ok(release) = parse_release(cached.as_bytes())
        && newer(&release.version, CURRENT)
    {
        window.set_available_version(release.version.clone().into());
        window.set_update_status(
            format!(
                "ITGLA {} is available. {}",
                release.version, release.summary
            )
            .into(),
        );
    }
    let report_allowed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
        window.get_update_reports(),
    ));
    let (sender, receiver) = std::sync::mpsc::sync_channel::<Outcome>(1);
    let running = Rc::new(std::cell::Cell::new(false));
    let start: Rc<dyn Fn(bool)> = {
        let repo = repo.clone();
        let weak = window.as_weak();
        let running = running.clone();
        let report_allowed = report_allowed.clone();
        Rc::new(move |check| {
            let Some(w) = weak.upgrade() else { return };
            if w.get_demo_mode() || running.replace(true) {
                return;
            }
            w.set_update_busy(true);
            if check {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let _ = repo
                    .borrow()
                    .set_setting("update_last_attempt", &now.to_string());
                w.set_update_status("Checking itgla.com...".into());
            }
            let pending: Vec<UpdateEvent> = if w.get_update_reports() {
                serde_json::from_str(
                    &repo
                        .borrow()
                        .setting("update_pending_events")
                        .unwrap_or_default(),
                )
                .unwrap_or_default()
            } else {
                Vec::new()
            };
            let sender = sender.clone();
            let report_allowed = report_allowed.clone();
            std::thread::spawn(move || {
                let release =
                    check.then(|| curl(MANIFEST_URL, None).and_then(|bytes| parse_release(&bytes)));
                let mut sent = Vec::new();
                for item in pending.into_iter().take(8) {
                    if !report_allowed.load(std::sync::atomic::Ordering::Acquire) {
                        break;
                    }
                    let Ok(body) = serde_json::to_string(&item) else {
                        continue;
                    };
                    if curl(EVENTS_URL, Some(&body)).is_err() {
                        break;
                    }
                    sent.push(item.event_id);
                }
                let _ = sender.send(Outcome { release, sent });
            });
        })
    };
    let weak = window.as_weak();
    let callback_repo = repo.clone();
    let begin = start.clone();
    window.on_check_update(move || {
        if let Some(w) = weak.upgrade()
            && !w.get_demo_mode()
            && !w.get_update_busy()
        {
            event(&callback_repo.borrow(), "check", None, None);
            begin(true);
        }
    });
    let weak = window.as_weak();
    let callback_repo = repo.clone();
    window.on_update_preferences(move || {
        let Some(w) = weak.upgrade() else { return };
        if w.get_demo_mode() {
            return;
        }
        report_allowed.store(w.get_update_reports(), std::sync::atomic::Ordering::Release);
        let r = callback_repo.borrow();
        let result = r
            .set_setting(
                "update_auto_check",
                if w.get_auto_update_check() { "1" } else { "0" },
            )
            .and_then(|()| {
                r.set_setting(
                    "update_reports",
                    if w.get_update_reports() { "1" } else { "0" },
                )
            });
        if !w.get_update_reports() {
            let _ = r.set_setting("update_pending_events", "[]");
        }
        if let Err(error) = result {
            crate::show_error(&w, &error);
        }
    });
    let timer = slint::Timer::default();
    let weak = window.as_weak();
    let callback_repo = repo.clone();
    let periodic = start.clone();
    let mut next_attempt = std::time::Instant::now() + Duration::from_secs(60);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(200),
        move || {
            let Ok(outcome) = receiver.try_recv() else {
                if std::time::Instant::now() >= next_attempt {
                    next_attempt = std::time::Instant::now() + Duration::from_secs(60);
                    if let Some(w) = weak.upgrade() {
                        let last = callback_repo
                            .borrow()
                            .setting("update_last_check")
                            .and_then(|v| v.parse::<u64>().ok())
                            .unwrap_or(0);
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs();
                        let attempt = callback_repo
                            .borrow()
                            .setting("update_last_attempt")
                            .and_then(|v| v.parse::<u64>().ok())
                            .unwrap_or(0);
                        let due = w.get_auto_update_check()
                            && now.saturating_sub(last) >= 86400
                            && now.saturating_sub(attempt) >= 3600;
                        let pending = callback_repo
                            .borrow()
                            .setting("update_pending_events")
                            .is_some_and(|v| v != "[]");
                        if due || (w.get_update_reports() && pending) {
                            periodic(due);
                        }
                    }
                }
                return;
            };
            running.set(false);
            let Some(w) = weak.upgrade() else { return };
            w.set_update_busy(false);
            if w.get_demo_mode() {
                return;
            }
            let r = callback_repo.borrow();
            let queue: Vec<UpdateEvent> =
                serde_json::from_str(&r.setting("update_pending_events").unwrap_or_default())
                    .unwrap_or_default();
            let remaining = queue
                .into_iter()
                .filter(|e| !outcome.sent.contains(&e.event_id))
                .collect::<Vec<_>>();
            if let Ok(json) = serde_json::to_string(&remaining) {
                let _ = r.set_setting("update_pending_events", &json);
            }
            if let Some(result) = outcome.release {
                match result {
                    Ok(release) => {
                        if let Ok(json) = serde_json::to_string(&release) {
                            let _ = r.set_setting("update_cached_release", &json);
                        }
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs();
                        let _ = r.set_setting("update_last_check", &now.to_string());
                        if newer(&release.version, CURRENT) {
                            let first = w.get_available_version() != release.version;
                            w.set_available_version(release.version.clone().into());
                            w.set_update_status(
                                format!(
                                    "ITGLA {} is available. {}",
                                    release.version, release.summary
                                )
                                .into(),
                            );
                            if first {
                                event(&r, "offered", None, Some(release.version));
                            }
                        } else {
                            w.set_available_version("".into());
                            w.set_update_status(format!("ITGLA {CURRENT} is up to date.").into());
                        }
                    }
                    Err(error) => w.set_update_status(error.into()),
                }
            }
        },
    );
    let last = repo
        .borrow()
        .setting("update_last_check")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let check = window.get_auto_update_check() && now.saturating_sub(last) >= 86400;
    if check || window.get_update_reports() {
        slint::Timer::single_shot(Duration::from_secs(2), move || start(check));
    }
    timer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_start_private_persist_and_optout_clears_pending_reports()
    -> Result<(), crate::storage::StorageError> {
        i_slint_backend_testing::init_no_event_loop();
        let w = AppWindow::new().expect("test window");
        let repo = Rc::new(RefCell::new(Repository::in_memory()?));
        let _timer = setup(&w, repo.clone());
        assert!(!w.get_auto_update_check());
        assert!(!w.get_update_reports());
        assert!(!w.get_update_busy());
        w.set_update_reports(true);
        w.set_auto_update_check(true);
        w.invoke_update_preferences();
        assert_eq!(
            repo.borrow().setting("update_reports").as_deref(),
            Some("1")
        );
        event(&repo.borrow(), "check", None, None);
        assert_eq!(queued(&repo.borrow()).len(), 1);
        w.set_update_reports(false);
        w.invoke_update_preferences();
        assert!(queued(&repo.borrow()).is_empty());
        assert_eq!(
            repo.borrow().setting("update_auto_check").as_deref(),
            Some("1")
        );
        Ok(())
    }
    #[test]
    fn failed_report_storage_does_not_advance_upgrade_baseline()
    -> Result<(), crate::storage::StorageError> {
        let repo = Repository::in_memory()?;
        repo.set_setting("update_reports", "1")?;
        repo.set_setting("update_last_version", "0.1.0")?;
        repo.connection.execute_batch("CREATE TRIGGER fail_optional_queue BEFORE INSERT ON app_settings WHEN NEW.key='update_pending_events' BEGIN SELECT RAISE(ABORT,'test queue failure'); END;")?;
        assert!(record_start(&repo).is_err());
        assert_eq!(
            repo.setting("update_last_version").as_deref(),
            Some("0.1.0")
        );
        assert!(
            repo.setting("update_installation_id").is_none(),
            "identity and queue roll back together"
        );
        Ok(())
    }
    fn queued(repo: &Repository) -> Vec<UpdateEvent> {
        serde_json::from_str(
            &repo
                .setting("update_pending_events")
                .unwrap_or_else(|| "[]".into()),
        )
        .expect("event queue")
    }
    #[test]
    fn upgrade_requires_consent_and_baseline_and_is_not_recounted()
    -> Result<(), crate::storage::StorageError> {
        let repo = Repository::in_memory()?;
        record_start(&repo)?;
        assert!(queued(&repo).is_empty());
        assert!(repo.setting("update_installation_id").is_none());
        repo.set_setting("update_last_version", "0.1.0")?;
        record_start(&repo)?;
        assert!(queued(&repo).is_empty(), "reporting is off by default");
        repo.set_setting("update_reports", "1")?;
        record_start(&repo)?;
        assert!(
            queued(&repo).is_empty(),
            "enabling consent is not an upgrade"
        );
        repo.set_setting("update_last_version", "0.1.0")?;
        record_start(&repo)?;
        let events = queued(&repo);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event, "upgraded");
        assert_eq!(events[0].from_version.as_deref(), Some("0.1.0"));
        let id = events[0].event_id.clone();
        record_start(&repo)?;
        assert_eq!(queued(&repo).len(), 1);
        assert_eq!(
            queued(&repo)[0].event_id,
            id,
            "offline retry retains the idempotency key"
        );
        repo.set_setting("update_last_version", "99.0.0")?;
        record_start(&repo)?;
        assert_eq!(queued(&repo).len(), 1, "downgrade is not an upgrade");
        Ok(())
    }
    #[test]
    fn optional_queue_is_bounded_and_disabling_reports_stops_enqueuing()
    -> Result<(), crate::storage::StorageError> {
        let repo = Repository::in_memory()?;
        repo.set_setting("update_reports", "1")?;
        for _ in 0..40 {
            event(&repo, "check", None, None);
        }
        let queue = queued(&repo);
        assert_eq!(queue.len(), 32);
        assert_eq!(
            queue
                .iter()
                .map(|e| &e.installation_id)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            1
        );
        repo.set_setting("update_reports", "0")?;
        repo.set_setting("update_pending_events", "[]")?;
        event(&repo, "check", None, None);
        assert!(queued(&repo).is_empty());
        Ok(())
    }
    #[test]
    fn published_manifest_is_readable_and_never_advertises_an_unbuilt_version() {
        let release = parse_release(include_bytes!("../website/release.json"))
            .expect("checked release manifest");
        assert_eq!(release.version, CURRENT);
        let expected = [
            ("windows", "exe"),
            ("linux", "deb"),
            ("linux", "rpm"),
            ("linux", "appimage"),
        ];
        assert_eq!(release.packages.len(), expected.len());
        for (platform, format) in expected {
            assert!(release.packages.iter().any(|package| {
                package.platform == platform && package.format == format && package.arch == "x86_64"
            }));
        }
        assert!(
            release
                .packages
                .iter()
                .all(|package| package.platform != "macos")
        );
    }

    #[test]
    fn update_manifest_is_strict_and_download_origin_cannot_be_replaced() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(!newer("0.6.4", "0.6.4"));
        for bad in [
            "1.2",
            "1.2.3-beta",
            "1.2.3.4",
            "-1.2.3",
            "01.2.3",
            "1000000000.0.0",
        ] {
            assert!(version(bad).is_none());
        }
        let good=br#"{"schema":1,"version":"0.6.5","download_url":"https://itgla.com/downloads.html","summary":"Improvements"}"#;
        assert!(parse_release(good).is_ok());
        assert!(parse_release(&vec![b' '; 16385]).is_err());
        let bad = String::from_utf8_lossy(good).replace(
            "https://itgla.com/downloads.html",
            "https://evil.example/install.exe",
        );
        assert!(parse_release(bad.as_bytes()).is_err());
    }
}
