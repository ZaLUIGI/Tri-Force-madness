//! puts a new program in place of the running one, which Windows lets be renamed but not overwritten,
//! so the old one steps aside as .old and goes once the new one starts

use std::io::Write;
use std::path::{Path, PathBuf};

fn beside(exe: &Path, end: &str) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_owned();
    name.push(end);
    exe.with_file_name(name)
}

/// writes the new program next to exe, then trades places; on any failure exe is left as it was
pub fn install(exe: &Path, program: &[u8]) -> Result<(), String> {
    let (fresh, old) = (beside(exe, ".new"), beside(exe, ".old"));
    let written = std::fs::File::create(&fresh).and_then(|mut file| {
        file.write_all(program)?;
        file.sync_all()
    });
    if let Err(error) = written {
        let _ = std::fs::remove_file(&fresh);
        return Err(format!("couldn't write next to the program in {}, {error}", exe.parent().unwrap_or(exe).display()));
    }
    let _ = std::fs::remove_file(&old);
    if let Err(error) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(&fresh);
        return Err(format!("couldn't move the program aside, {error}"));
    }
    if let Err(error) = std::fs::rename(&fresh, exe) {
        let _ = std::fs::rename(&old, exe);
        let _ = std::fs::remove_file(&fresh);
        return Err(format!("couldn't put the new program in place, {error}"));
    }
    Ok(())
}

/// removes what an update left, the old program once it has closed, and a new one never put in place
pub fn tidy(exe: &Path) {
    let (fresh, old) = (beside(exe, ".new"), beside(exe, ".old"));
    if !fresh.exists() && !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        let _ = std::fs::remove_file(&fresh);
        // the old program may take a moment to close after starting this one
        for _ in 0..20 {
            if std::fs::remove_file(&old).is_ok() || !old.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

/// starts exe as this run was started, then ends this run
pub fn restart(exe: &Path) -> String {
    match std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn() {
        Ok(_) => std::process::exit(0),
        Err(error) => format!("couldn't start the new program, {error}. It starts the next time Tri-Force-Madness is opened."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_program_takes_the_old_ones_place() {
        let dir = std::env::temp_dir().join(format!("tfm-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Tri-Force-Madness.exe");
        std::fs::write(&exe, b"old").unwrap();
        install(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(beside(&exe, ".old")).unwrap(), b"old");
        assert!(!beside(&exe, ".new").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_install_leaves_the_program_alone() {
        let dir = std::env::temp_dir().join(format!("tfm-swap-failed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Tri-Force-Madness.exe");
        std::fs::write(&exe, b"old").unwrap();
        // a folder where the new file would go can't be written as a file
        std::fs::create_dir_all(beside(&exe, ".new")).unwrap();
        assert!(install(&exe, b"new").is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert!(!beside(&exe, ".old").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
