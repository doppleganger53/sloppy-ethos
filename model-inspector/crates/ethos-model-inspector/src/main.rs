#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod backup_history;
#[cfg(windows)]
mod delete_review;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod desktop_tools;
#[cfg(windows)]
mod fleet_search;
#[cfg(windows)]
mod sensor_management;
#[cfg(windows)]
mod sensor_table;
#[cfg(windows)]
mod session;

#[cfg(windows)]
fn main() {
    let mut args = std::env::args_os().skip(1).peekable();
    let advanced = args.next_if(|arg| arg == "--advanced").is_some();
    let paths = args.map(std::path::PathBuf::from).collect();
    if let Err(message) = desktop::run(paths, advanced) {
        rfd::MessageDialog::new()
            .set_title("ETHOS Model Inspector")
            .set_description(message)
            .set_level(rfd::MessageLevel::Error)
            .show();
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The desktop inspector runs on Windows. Use the ethos-model CLI on this platform.");
    std::process::exit(2);
}
