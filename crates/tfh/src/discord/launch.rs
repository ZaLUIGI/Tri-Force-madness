//! how Discord starts the program for a player who takes an invite while it isn't running:
//! it opens `discord-<app id>://`, so the program tells Windows what that runs, the game it's playing included,
//! and once started it hears the room's secret over the pipe, never on the command line

use std::path::Path;

/// options that are this run's alone, w/ the value each takes
const THIS_RUN: [(&str, bool); 6] = [("--room", true), ("--room-host", false), ("--room-server", true), ("--headless", true), ("--state-save", true), ("--state-load", true)];
/// the rest that take a value
const VALUED: [&str; 10] = ["--renderer", "--rasterizer", "--scale", "--recompiled", "--data", "--settings", "--nick", "--server", "--fast-forward", "--at"];

/// this run's options, less the ones about this run alone and the game named on the command line
pub fn kept_options(args: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut kept = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if let Some(&(_, valued)) = THIS_RUN.iter().find(|(option, _)| *option == arg) {
            if valued {
                args.next();
            }
        } else if VALUED.contains(&arg.as_str()) {
            kept.push(arg);
            kept.extend(args.next());
        } else if arg.starts_with('-') {
            kept.push(arg);
        }
    }
    kept
}

fn quoted(arg: &str) -> String {
    if arg.is_empty() || arg.contains([' ', '\t', '"']) {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_owned()
    }
}

/// the command that starts this program on game, as it runs now
pub fn command(game: &Path) -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let game = std::path::absolute(game).ok()?;
    let mut words = vec![quoted(&program.to_string_lossy())];
    words.extend(kept_options(std::env::args().skip(1)).iter().map(|arg| quoted(arg)));
    words.push(quoted(&game.to_string_lossy()));
    Some(words.join(" "))
}

/// has `discord-<app>://` run command, for this user alone
#[cfg(windows)]
pub fn register(app: &str, command: &str) {
    use std::os::windows::process::CommandExt;
    /// no console flashes up for reg.exe
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let key = format!(r"HKCU\Software\Classes\discord-{app}");
    let program = std::env::current_exe().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    let values = [
        (key.clone(), None, format!("URL:Run game {app} protocol")),
        (key.clone(), Some("URL Protocol"), String::new()),
        (format!(r"{key}\DefaultIcon"), None, program),
        (format!(r"{key}\shell\open\command"), None, command.to_owned()),
    ];
    for (key, name, data) in values {
        let mut reg = std::process::Command::new("reg");
        reg.args(["add", &key]);
        match name {
            Some(name) => reg.args(["/v", name]),
            None => reg.arg("/ve"),
        };
        reg.args(["/d", &data, "/f"]).creation_flags(CREATE_NO_WINDOW).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if !reg.status().is_ok_and(|status| status.success()) {
            log::warn!("Discord can't start the game for an invite, {key} couldn't be written");
            return;
        }
    }
}

/// elsewhere Discord starts the game thru a desktop entry, which isn't made yet
#[cfg(not(windows))]
pub fn register(_app: &str, _command: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(args: &str) -> String {
        kept_options(args.split(' ').map(str::to_owned)).join(" ")
    }

    #[test]
    fn options_about_this_run_alone_are_left_out() {
        assert_eq!(kept("--room 10.0.0.2:24873 --nick Green --mute game.cci"), "--nick Green --mute");
        assert_eq!(kept("--room-host --settings green.toml --state-load a.state game.cci"), "--settings green.toml");
        assert_eq!(kept("game.cci"), "");
        assert_eq!(kept("--server rooms.example.net:24873 --room-host game.cci"), "--server rooms.example.net:24873");
    }

    #[test]
    fn words_w_spaces_are_quoted() {
        assert_eq!(quoted(r"C:\Games\Tri Force\game.cci"), r#""C:\Games\Tri Force\game.cci""#);
        assert_eq!(quoted("--mute"), "--mute");
    }
}
