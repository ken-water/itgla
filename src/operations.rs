//! OpenSSH terminals and an optional Python operations companion, outside the UI thread.
use std::{cell::RefCell, fs, io, path::Path, process::Command, rc::Rc};

use slint::ComponentHandle;

use crate::{AppWindow, storage::Repository};

const FILES: &[(&str, &[u8])] = &[
    ("engine.py", include_bytes!("../operations/engine.py")),
    (
        "authorization.py",
        include_bytes!("../operations/authorization.py"),
    ),
    ("licensing.py", include_bytes!("../operations/licensing.py")),
    ("runner.py", include_bytes!("../operations/runner.py")),
    ("launcher.py", include_bytes!("../operations/launcher.py")),
    ("index.html", include_bytes!("../operations/index.html")),
    ("app.js", include_bytes!("../operations/app.js")),
    ("style.css", include_bytes!("../operations/style.css")),
];

fn ssh_arguments(command: &str) -> io::Result<Vec<String>> {
    let parts = command.split_whitespace().collect::<Vec<_>>();
    if parts.len() != 4 || parts[0] != "ssh" || parts[1] != "-p" {
        return Err(io::Error::other("Invalid generated SSH command"));
    }
    let port = parts[2]
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .ok_or_else(|| io::Error::other("Invalid SSH port"))?;
    let host = parts[3];
    if host.starts_with('-')
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-:_".contains(&c))
    {
        return Err(io::Error::other("Invalid SSH host"));
    }
    Ok(vec![
        "-p".into(),
        port.to_string(),
        "-o".into(),
        "ConnectTimeout=12".into(),
        "-o".into(),
        "StrictHostKeyChecking=ask".into(),
        "-o".into(),
        "ForwardAgent=no".into(),
        "-o".into(),
        "ClearAllForwardings=yes".into(),
        "--".into(),
        host.into(),
    ])
}

/// Launch a native terminal. OpenSSH handles passwords, configured users, keys and host trust.
pub(crate) fn open_ssh(command: &str) -> io::Result<()> {
    let args = ssh_arguments(command)?;
    #[cfg(windows)]
    let mut child = {
        use std::os::windows::process::CommandExt;
        Command::new("ssh")
            .args(&args)
            .creation_flags(0x00000010)
            .spawn()?
    };
    #[cfg(target_os = "macos")]
    let mut child = {
        // Validated arguments contain no quotes, shell metacharacters or whitespace.
        let text = format!("ssh {}", args.join(" "));
        let literal = serde_json::to_string(&text).map_err(io::Error::other)?;
        Command::new("osascript")
            .args([
                "-e",
                &format!("tell application \"Terminal\" to do script {literal}"),
            ])
            .spawn()?
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut child = {
        let mut launched = None;
        for (terminal, separator) in [
            ("x-terminal-emulator", "-e"),
            ("gnome-terminal", "--"),
            ("konsole", "-e"),
            ("xterm", "-e"),
        ] {
            match Command::new(terminal)
                .args([separator, "ssh"])
                .args(&args)
                .spawn()
            {
                Ok(child) => {
                    launched = Some(child);
                    break;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            }
        }
        launched.ok_or_else(|| io::Error::other("Install OpenSSH and a terminal emulator"))?
    };
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn materialize(directory: &Path) -> io::Result<std::path::PathBuf> {
    use std::hash::{DefaultHasher, Hasher};
    let mut hash = DefaultHasher::new();
    for (_, bytes) in FILES {
        hash.write(bytes);
    }
    let runtime = directory.join(format!("runtime-{:016x}", hash.finish()));
    fs::create_dir_all(&runtime)?;
    for (name, bytes) in FILES {
        let path = runtime.join(name);
        if !path.exists() {
            fs::write(path, bytes)?;
        }
    }
    Ok(runtime)
}

pub(crate) fn setup(window: &AppWindow, repository: Rc<RefCell<Repository>>) {
    let weak = window.as_weak();
    window.on_open_operations(move || {
        let Some(window) = weak.upgrade() else { return };
        if window.get_demo_mode() { return; }
        let Some(directory) = repository.borrow().operations_directory() else {
            crate::show_status(&window, "Operations require a saved local workspace.");
            return;
        };
        let language = match window.get_language_index() { 1 => "de", 2 => "fr", _ => "en" };
        // Materialize the bundled, immutable runtime. Never execute files supplied by an asset.
        let result = materialize(&directory).and_then(|runtime| {
            let mut last_error = io::Error::other("Install Python 3.10+ to use the operations console");
            for executable in ["python3", "python"] {
                let mut command = Command::new(executable);
                command.arg(runtime.join("launcher.py")).arg("--directory").arg(&directory)
                    .args(["--language", language]);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    command.creation_flags(0x08000000);
                }
                match command.spawn() {
                    Ok(mut child) => {
                        let handle = weak.clone();
                        std::thread::spawn(move || {
                            if !child.wait().is_ok_and(|status| status.success()) {
                                let _ = handle.upgrade_in_event_loop(|window| crate::show_status(&window, "Operations could not start. Install Python 3.10+ and OpenSSH."));
                            }
                        });
                        return Ok(());
                    }
                    Err(error) => last_error = error,
                }
            }
            Err(last_error)
        });
        match result {
            Ok(()) => crate::show_status(&window, "Opening operations console. Python 3.10+ and OpenSSH are required."),
            Err(error) => crate::show_error(&window, &error),
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn terminal_accepts_only_validated_generated_connections() {
        assert!(super::ssh_arguments("ssh -p 2222 2001:db8::10").is_ok());
        for command in [
            "ssh -p 0 host",
            "ssh -p 22 --proxy",
            "ssh -p 22 host;id",
            "ssh -p 22 host extra",
            "ssh -p 22 $(id)",
        ] {
            assert!(super::ssh_arguments(command).is_err(), "{command}");
        }
    }
}
