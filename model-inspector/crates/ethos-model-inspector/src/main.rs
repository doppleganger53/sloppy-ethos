#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod desktop_tools;
#[cfg(windows)]
mod native;
#[cfg(windows)]
mod sensor_dialogs;
#[cfg(windows)]
mod session;

#[cfg(windows)]
fn open_advanced(session: &session::Session) -> Result<(), String> {
    if session.unsaved {
        return Err("Save a copy or undo the staged edits before opening Advanced tools.".into());
    }
    let mut cmd = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    cmd.arg("--advanced");
    if let Some(current) = &session.current {
        if let Some(backup) = &session.backup {
            cmd.arg(&backup.path);
        }
        // After export the staged model is on disk at last_export. After Undo
        // clears all edits, the session once again represents the original.
        let path = if session.has_edits() {
            session
                .last_export
                .as_ref()
                .ok_or("Save the staged model first.")?
        } else {
            &current.path
        };
        cmd.arg(path);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open Advanced tools: {e}"))
}

#[cfg(windows)]
fn main() {
    let mut args = std::env::args_os().skip(1).peekable();
    let advanced = args.next_if(|arg| arg == "--advanced").is_some();
    let paths = args.map(std::path::PathBuf::from).collect();
    let result = if advanced {
        native::run(paths)
    } else {
        desktop::run(paths).map_err(|error| {
            format!("{error}\n\nTo open the classic Inspector, run ethos-model-inspector.exe --advanced.")
        })
    };
    if let Err(msg) = result {
        native_windows_gui::error_message("ETHOS Model Inspector", &msg);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The desktop inspector runs on Windows. Use the ethos-model CLI on this platform.");
    std::process::exit(2);
}
