//! the room server Tri-Force-Madness players meet on, run as a service on a small machine shared w/ others
//! it keeps to the limits in its settings file and writes how much it has passed this month to its status file

use std::path::{Path, PathBuf};
use std::time::Duration;

use zakuro_room::{Limits, Server, DEFAULT_PORT};

const USAGE: &str = "\
usage: tfh-server [settings file]          be the room server
       tfh-server status [settings file]   show rooms, members and this month's traffic

The settings file defaults to tfh-server.txt next to the program.";

/// what the settings file sets
#[derive(Debug, PartialEq)]
struct Settings {
    port: u16,
    limits: Limits,
    status: PathBuf,
}

impl Settings {
    fn parse(text: &str, folder: &Path) -> Result<Settings, String> {
        let mut settings = Settings { port: DEFAULT_PORT, limits: Limits::default(), status: folder.join("status.txt") };
        for (number, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let wrong = || format!("line {} of the settings, {line}, is not right", number + 1);
            let (key, value) = line.split_once('=').ok_or_else(wrong)?;
            let value = value.trim();
            let whole = || value.parse::<u64>().map_err(|_| wrong());
            let limits = &mut settings.limits;
            match key.trim() {
                "port" => settings.port = value.parse().map_err(|_| wrong())?,
                "rooms" => limits.rooms = whole()? as usize,
                "members" => limits.members = whole()? as usize,
                "room kib per second" => limits.room_bytes_per_second = whole()? * 1024,
                "tries per minute" => limits.tries_per_minute = whole()? as u32,
                "month gb" => limits.month_bytes = whole()? * 1_000_000_000,
                "status" => settings.status = PathBuf::from(value),
                _ => return Err(wrong()),
            }
        }
        Ok(settings)
    }

    fn load(file: &Path) -> Result<Settings, String> {
        let folder = file.parent().unwrap_or(Path::new("."));
        match std::fs::read_to_string(file) {
            Ok(text) => Settings::parse(&text, folder),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::parse("", folder),
            Err(error) => Err(format!("could not read {}, {error}", file.display())),
        }
    }
}

/// log lines on stderr, which the service's journal keeps
struct Logger;

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{} {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!("{USAGE}");
        return;
    }
    let status = args.first().is_some_and(|arg| arg == "status");
    if status {
        args.remove(0);
    }
    let file = match args.first() {
        Some(file) => PathBuf::from(file),
        None => std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("tfh-server.txt"))).unwrap_or_else(|| "tfh-server.txt".into()),
    };
    let settings = Settings::load(&file).unwrap_or_else(|error| {
        eprintln!("tfh-server: {error}");
        std::process::exit(2);
    });
    if status {
        match std::fs::read_to_string(&settings.status) {
            Ok(text) => print!("{text}"),
            Err(error) => {
                eprintln!("tfh-server: no status at {}, {error}", settings.status.display());
                std::process::exit(1);
            }
        }
        return;
    }

    let _ = log::set_logger(&Logger).map(|()| log::set_max_level(log::LevelFilter::Info));
    let limits = settings.limits.clone();
    let _server = Server::start(settings.port, settings.limits, Some(settings.status)).unwrap_or_else(|error| {
        eprintln!("tfh-server: could not open port {}, {error}", settings.port);
        std::process::exit(1);
    });
    log::info!(
        "{} rooms of {} at most, {} KiB/s a room, {} tries a minute, {} GB a month",
        limits.rooms,
        limits.members,
        limits.room_bytes_per_second / 1024,
        limits.tries_per_minute,
        limits.month_bytes / 1_000_000_000
    );
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_as_written() {
        let text = "# a comment\nport = 3000\nrooms = 20\nmembers = 3\nroom kib per second = 64\ntries per minute = 6\nmonth gb = 500\nstatus = /tmp/s.txt\n";
        let settings = Settings::parse(text, Path::new("here")).unwrap();
        assert_eq!(settings.port, 3000);
        assert_eq!(settings.limits, Limits { rooms: 20, members: 3, room_bytes_per_second: 64 * 1024, tries_per_minute: 6, month_bytes: 500_000_000_000 });
        assert_eq!(settings.status, PathBuf::from("/tmp/s.txt"));
        assert_eq!(Settings::parse("", Path::new("here")).unwrap().status, Path::new("here").join("status.txt"));
        assert!(Settings::parse("rooms = many", Path::new("")).is_err());
        assert!(Settings::parse("colour = red", Path::new("")).is_err());
    }
}
