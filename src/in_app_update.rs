//! User-initiated download, integrity validation and native installer handoff.
use crate::{AppWindow, storage::Repository};
use serde::{Deserialize, Serialize};
use slint::ComponentHandle;
use std::{
    cell::RefCell,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub platform: String,
    pub arch: String,
    pub format: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

impl Package {
    pub fn validate(&self, version: &str) -> bool {
        let suffix = match (
            self.platform.as_str(),
            self.arch.as_str(),
            self.format.as_str(),
        ) {
            ("windows", "x86_64", "exe") => "windows-x86_64-setup.exe",
            ("linux", "x86_64", "deb") => "linux-x86_64.deb",
            ("linux", "x86_64", "rpm") => "linux-x86_64.rpm",
            ("linux", "x86_64", "appimage") => "linux-x86_64.AppImage",
            ("macos", "x86_64", "dmg") => "macos-x86_64.dmg",
            ("macos", "aarch64", "dmg") => "macos-arm64.dmg",
            _ => return false,
        };
        self.url == format!("https://itgla.com/downloads/v{version}/itgla-v{version}-{suffix}")
            && self.size > 0
            && self.size <= MAX_PACKAGE
            && self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    }
}

fn format_for_host() -> &'static str {
    if cfg!(windows) {
        "exe"
    } else if cfg!(target_os = "macos") {
        "dmg"
    } else if std::env::var_os("APPIMAGE").is_some() {
        "appimage"
    } else if Path::new("/usr/bin/dpkg").exists() {
        "deb"
    } else if Path::new("/usr/bin/rpm").exists() {
        "rpm"
    } else {
        "appimage"
    }
}

fn select(packages: &[Package]) -> Option<Package> {
    packages
        .iter()
        .find(|p| {
            p.platform == std::env::consts::OS
                && p.arch == std::env::consts::ARCH
                && p.format == format_for_host()
        })
        .cloned()
}

fn hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = command;
}

fn wait(
    mut child: std::process::Child,
    cancel: &AtomicBool,
    timeout: Duration,
    mut tick: impl FnMut(),
) -> Result<Vec<u8>, String> {
    let started = Instant::now();
    loop {
        tick();
        if cancel.load(Ordering::Acquire) || started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if cancel.load(Ordering::Acquire) {
                "Update cancelled. Your installed program is unchanged."
            } else {
                "Update timed out. Retry later."
            }
            .into());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut output = Vec::new();
                if let Some(stdout) = child.stdout.take() {
                    stdout
                        .take(4097)
                        .read_to_end(&mut output)
                        .map_err(|_| "Could not read updater result")?;
                }
                if output.len() > 4096 {
                    return Err("Unexpected updater response".into());
                }
                if !status.success() {
                    return Err("Update request or integrity tool failed. Retry later.".into());
                }
                return Ok(output);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Could not monitor update process".into());
            }
        }
    }
}

fn digest(path: &Path, cancel: &AtomicBool) -> Result<String, String> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("powershell.exe");
        c.args(["-NoProfile","-NonInteractive","-Command","[Console]::Out.Write((Get-FileHash -LiteralPath $env:ITGLA_UPDATE_FILE -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant())"]);
        c.env("ITGLA_UPDATE_FILE", path);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("shasum");
        c.args(["-a", "256", "--"]).arg(path);
        c
    } else {
        let mut c = Command::new("sha256sum");
        c.arg("--").arg(path);
        c
    };
    hidden(&mut cmd);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let output = wait(
        cmd.spawn()
            .map_err(|_| "SHA-256 verification tool is unavailable")?,
        cancel,
        Duration::from_secs(30),
        || {},
    )?;
    let hash = String::from_utf8_lossy(&output)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid SHA-256 verification result".into());
    }
    Ok(hash)
}

fn verify(path: &Path, p: &Package, cancel: &AtomicBool) -> Result<(), String> {
    if fs::metadata(path)
        .map_err(|_| "Downloaded package is missing")?
        .len()
        != p.size
    {
        return Err("Package size does not match the release. Nothing was installed.".into());
    }
    if digest(path, cancel)? != p.sha256 {
        return Err("Package checksum does not match the release. Nothing was installed.".into());
    }
    Ok(())
}

fn download(
    p: &Package,
    directory: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<PathBuf, String> {
    fs::create_dir_all(directory).map_err(|_| "Could not create update cache")?;
    let name = p.url.rsplit('/').next().ok_or("Missing package filename")?;
    let part = directory.join(format!("{name}.partial"));
    let ready = directory.join(name);
    if ready.exists() {
        if verify(&ready, p, cancel).is_ok() {
            progress(p.size);
            return Ok(ready);
        }
        if cancel.load(Ordering::Acquire) {
            return Err("Update cancelled. Your installed program is unchanged.".into());
        }
        fs::remove_file(&ready).map_err(|_| "Could not remove a damaged update cache")?;
    }
    let mut cmd = Command::new("curl");
    cmd.args([
        "--disable",
        "--silent",
        "--fail",
        "--proto",
        "=https",
        "--connect-timeout",
        "10",
        "--max-time",
        "600",
        "--max-filesize",
        &p.size.to_string(),
        "--write-out",
        "%{http_code}",
        "--output",
    ])
    .arg(&part)
    .arg("--url")
    .arg(&p.url);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hidden(&mut cmd);
    let result = (|| {
        let output = wait(
            cmd.spawn().map_err(|_| "Update download needs curl")?,
            cancel,
            Duration::from_secs(610),
            || {
                let bytes = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                progress(bytes.min(p.size));
            },
        )?;
        if output != b"200" {
            return Err("Unexpected download response. Nothing was installed.".into());
        }
        verify(&part, p, cancel)?;
        fs::rename(&part, &ready).map_err(|_| "Could not save verified update")?;
        progress(p.size);
        Ok(ready)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn launch(path: &Path, format: &str) -> Result<(), String> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new(path);
        c.arg("/ITGLAUPDATE");
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(path);
        c
    } else if format == "appimage" {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))
                .map_err(|_| "Could not make the AppImage executable")?;
        }
        let mut c = Command::new(path);
        c.env_remove("APPIMAGE");
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        c
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
        .map_err(|_| "Could not start the native installer. Retry from ITGLA.")?;
    Ok(())
}

/// Own the download timer until the main event loop exits.
pub fn setup(w: &AppWindow, repo: Rc<RefCell<Repository>>) -> slint::Timer {
    w.set_update_restart_supported(cfg!(windows) || format_for_host() == "appimage");
    let cancel = Arc::new(AtomicBool::new(false));
    let active = Rc::new(std::cell::Cell::new(false));
    let ready: Rc<RefCell<Option<(Package, PathBuf, String)>>> = Rc::new(RefCell::new(None));
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    let (verify_send, verify_receive) =
        std::sync::mpsc::sync_channel::<Result<(Package, PathBuf, String), String>>(1);
    let weak = w.as_weak();
    w.on_open_update_download(move || {
        if let Some(w) = weak.upgrade() {
            w.set_update_dialog_open(true);
        }
    });
    let c = cancel.clone();
    w.on_cancel_update(move || c.store(true, Ordering::Release));
    let weak = w.as_weak();
    let r = repo.clone();
    let c = cancel.clone();
    let a = active.clone();
    let cache = ready.clone();
    w.on_begin_update(move||{
        let Some(w)=weak.upgrade() else{return};if w.get_demo_mode() || a.get(){return;}
        let result=(||{
            let saved=r.borrow().setting("update_cached_release").ok_or("Check for updates first")?;
            let release=crate::updates::parse_release(saved.as_bytes())?;
            if !crate::updates::newer(&release.version,crate::updates::CURRENT){return Err("No newer version is available".into());}
            let p=select(&release.packages).ok_or("This release has no verified update package for this system. Try again after publication completes.")?;
            let directory=r.borrow().backup_directory().map_err(|e|e.to_string())?.parent().ok_or("Missing data directory")?.join("updates").join(&release.version);
            Ok::<_,String>((p,directory,release.version))
        })();
        let (p,directory,target)=match result{Ok(v)=>v,Err(e)=>{w.set_update_transfer_status(e.into());return;}};
        *cache.borrow_mut()=None;w.set_update_ready(false);w.set_update_transfer_progress(0.0);w.set_update_transfer_busy(true);w.set_update_transfer_status("Starting download...".into());a.set(true);c.store(false,Ordering::Release);
        crate::updates::event(&r.borrow(),"download_started",None,Some(target.clone()));
        let send=send.clone();let c=c.clone();let weak=w.as_weak();
        std::thread::spawn(move||{
            let size=p.size;let mut last=Instant::now()-Duration::from_secs(1);
            let result=download(&p,&directory,&c,|done|{if last.elapsed()>=Duration::from_millis(200) || done==size{last=Instant::now();let _=weak.upgrade_in_event_loop(move|w|{if !w.get_update_transfer_busy() || w.get_update_ready(){return;}w.set_update_transfer_progress(done as f32/size as f32);w.set_update_transfer_status(format!("Downloading: {:.1} / {:.1} MB ({}%)",done as f64/1048576.0,size as f64/1048576.0,done*100/size).into());});}});
            let _=send.send((p,target,result,c.load(Ordering::Acquire)));
        });
    });
    let weak = w.as_weak();
    let c = cancel.clone();
    let cache = ready.clone();
    let a = active.clone();
    w.on_install_update(move || {
        let Some(w) = weak.upgrade() else { return };
        if w.get_demo_mode() || a.get() {
            return;
        }
        let Some((p, path, target)) = cache.borrow().clone() else {
            return;
        };
        w.set_update_transfer_busy(true);
        w.set_update_transfer_status("Verifying package before installation...".into());
        a.set(true);
        c.store(false, Ordering::Release);
        let sender = verify_send.clone();
        let c = c.clone();
        std::thread::spawn(move || {
            let result = verify(&path, &p, &c).map(|()| (p, path, target));
            let _ = sender.send(result);
        });
    });
    let timer = slint::Timer::default();
    let weak = w.as_weak();
    timer.start(slint::TimerMode::Repeated,Duration::from_millis(200),move||{
        if let Ok(result) = verify_receive.try_recv() {
            active.set(false);
            let Some(w) = weak.upgrade() else { return };
            w.set_update_transfer_busy(false);
            let result = result.and_then(|(p, path, target)| {
                if cancel.load(Ordering::Acquire) {
                    return Err("Installation cancelled. Nothing was installed.".into());
                }
                repo.borrow().create_managed_backup(7).map_err(|e| format!("Could not back up workspace: {e}"))?;
                launch(&path, &p.format)?;
                crate::updates::event(&repo.borrow(), "install_started", None, Some(target));
                Ok(())
            });
            match result {
                Ok(()) => {
                    if w.get_update_restart_supported() {
                        let _ = slint::quit_event_loop();
                    } else {
                        w.set_update_transfer_status("System installer opened. Complete the installation, then restart ITGLA.".into());
                    }
                }
                Err(e) => {
                    *ready.borrow_mut() = None;
                    w.set_update_ready(false);
                    w.set_update_transfer_status(e.into());
                }
            }
        }
        let Ok((p,target,result,cancelled))=receive.try_recv() else{return};
        let Some(w)=weak.upgrade() else{return};active.set(false);w.set_update_transfer_busy(false);
        // The worker is finished, even when download/verification failed.
        // active is shared with the begin/install guards through its clones.
        match result{
            Ok(path)=>{crate::updates::event(&repo.borrow(),"download_verified",None,Some(target.clone()));*ready.borrow_mut()=Some((p,path,target));w.set_update_ready(true);w.set_update_transfer_progress(1.0);w.set_update_transfer_status("Download verified. Save your work, then install and restart. A workspace backup will be created first. Windows completes the upgrade locally; Linux/macOS may require confirmation in the system installer.".into());},
            Err(e)=>{crate::updates::event(&repo.borrow(),if cancelled{"download_cancelled"}else{"download_failed"},None,Some(target));w.set_update_transfer_status(e.into());}
        }
    });
    timer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_contract_rejects_wrong_origin_version_size_hash_and_format() {
        let mut p = Package {
            platform: "windows".into(),
            arch: "x86_64".into(),
            format: "exe".into(),
            url: "https://itgla.com/downloads/v0.6.5/itgla-v0.6.5-windows-x86_64-setup.exe".into(),
            size: 12,
            sha256: "a".repeat(64),
        };
        assert!(p.validate("0.6.5"));
        assert!(!p.validate("0.6.6"));
        p.size = MAX_PACKAGE + 1;
        assert!(!p.validate("0.6.5"));
        p.size = 12;
        p.url = p.url.replace("itgla.com", "evil.example");
        assert!(!p.validate("0.6.5"));
        p.url = p.url.replace("evil.example", "itgla.com");
        p.sha256 = "A".repeat(64);
        assert!(!p.validate("0.6.5"));
        p.sha256 = "a".repeat(64);
        p.format = "zip".into();
        assert!(!p.validate("0.6.5"));
    }
    #[test]
    fn changed_cached_file_cannot_pass_integrity_verification() {
        let dir = std::env::temp_dir().join(format!("itgla-updater-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("directory");
        let path = dir.join("test-package");
        fs::write(&path, b"abc").expect("fixture");
        let p = Package {
            platform: "windows".into(),
            arch: "x86_64".into(),
            format: "exe".into(),
            url: String::new(),
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        let cancel = AtomicBool::new(false);
        verify(&path, &p, &cancel).expect("known SHA-256 vector");
        cancel.store(true, Ordering::Release);
        assert!(verify(&path, &p, &cancel).is_err());
        cancel.store(false, Ordering::Release);
        fs::write(&path, b"wrong size").expect("truncated download");
        assert!(verify(&path, &p, &cancel).is_err());
        fs::write(&path, b"bad").expect("tamper");
        assert!(verify(&path, &p, &cancel).is_err());
        let _ = fs::remove_file(path);
        let _ = fs::remove_dir(dir);
    }
}
