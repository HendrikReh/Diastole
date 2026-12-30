//! Local text saves. Only replace a file once its successor and a copy of the old one are safely on disk.

use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
};

use bevy::prelude::*;

use crate::{Screen, fx::Toast};

#[cfg(test)]
thread_local! {
    static PROFILE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Only the thread exercising the real readers and writers sees this temporary profile.
#[cfg(test)]
pub fn scratch_profile(check: impl FnOnce(&Path)) {
    let dir = unique(&std::env::temp_dir().join("diastole"), "profile");
    fs::create_dir(&dir).unwrap();
    PROFILE.set(Some(dir.clone()));
    check(&dir);
    PROFILE.set(None);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(test)]
fn file(name: &str) -> Option<PathBuf> {
    PROFILE.with_borrow(|dir| dir.as_ref().map(|d| d.join(name)))
}

/// A file in the player's own folder for this game.
#[cfg(not(test))]
fn file(name: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "APPDATA" } else { "HOME" })?);
    Some(match std::env::consts::OS {
        "macos" | "ios" => home.join("Library/Application Support/Diastole"),
        "windows" => home.join("Diastole"),
        _ => home.join(".local/share/diastole"),
    })
    .map(|dir| dir.join(name))
}

/// Developer recordings must stay outside the player's save directory, including through directory links.
pub(crate) fn inside_profile(path: &Path) -> bool {
    let Some(profile) = file("").and_then(|p| p.canonicalize().ok()) else { return false };
    let resolved = path.canonicalize().or_else(|_| path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize());
    resolved.is_ok_and(|p| p.starts_with(profile))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Good,
    Partial,
    Broken,
}

pub fn quality(rows: impl IntoIterator<Item = bool>) -> Quality {
    let (mut good, mut bad) = (false, false);
    for valid in rows {
        good |= valid;
        bad |= !valid;
    }
    if !good { Quality::Broken } else if bad { Quality::Partial } else { Quality::Good }
}

// Settings load before the window opens. Keep the most serious notice until the player can see it.
static NOTICE: AtomicU8 = AtomicU8::new(0);

pub fn report(screen: Res<State<Screen>>, mut toast: MessageWriter<Toast>) {
    if *screen.get() != Screen::Loading {
        match NOTICE.swap(0, Ordering::Relaxed) {
            1 => toast.write(Toast::small("DAMAGED SAVE. USING A BACKUP")),
            2 => toast.write(Toast::small("SOME SAVED DATA COULD NOT BE READ")),
            3 => toast.write(Toast::small("COULD NOT SAVE CHANGES")),
            _ => return,
        };
    }
}

pub struct Save {
    name: &'static str,
    check: fn(&str) -> Quality,
}

impl Save {
    pub const fn new(name: &'static str, check: fn(&str) -> Quality) -> Self {
        Self { name, check }
    }

    pub fn read(&self) -> Option<String> {
        let path = file(self.name)?;
        let (text, notice) = self.load(&path);
        if notice != 0 {
            warn!("could not read all of {}", self.name);
            NOTICE.fetch_max(notice, Ordering::Relaxed);
        }
        text
    }

    fn load(&self, path: &Path) -> (Option<String>, u8) {
        let current = read(path);
        if let Ok(Some(bytes)) = &current && let Ok(text) = std::str::from_utf8(bytes) {
            match (self.check)(text) {
                Quality::Good => return (Some(text.into()), 0),
                Quality::Partial => return (Some(text.into()), 2),
                Quality::Broken => {}
            }
        }
        let backup = read(&path.with_added_extension("bak"));
        if matches!(current, Ok(None)) && matches!(backup, Ok(None)) {
            return (None, 0);
        }
        if let Ok(Some(bytes)) = backup && let Ok(text) = String::from_utf8(bytes) && (self.check)(&text) == Quality::Good {
            return (Some(text), 1);
        }
        (None, 2)
    }

    pub fn write(&self, text: &str) {
        #[cfg(test)]
        if file(self.name).is_none() {
            return;
        }
        let path = file(self.name).ok_or_else(|| io::Error::other("no home directory"));
        if let Err(e) = path.and_then(|path| self.replace(&path, text, || Ok(()))) {
            warn!("could not save {}: {e}", self.name);
            NOTICE.store(3, Ordering::Relaxed);
        }
    }

    fn replace(&self, path: &Path, text: &str, mut checkpoint: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        if text.len() as u64 > LIMIT || (self.check)(text) != Quality::Good {
            return Err(io::Error::other("invalid new save"));
        }
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let old = read(path)?;
        if let Some(bytes) = old {
            let sound = std::str::from_utf8(&bytes).is_ok_and(|s| (self.check)(s) == Quality::Good);
            let copy = if sound { path.with_added_extension("bak") } else { unique(path, "damaged") };
            install(&copy, &bytes, &mut checkpoint)?;
        }
        install(path, text.as_bytes(), &mut checkpoint)
    }
}

// Even a full table is well under a kilobyte. Refuse to overwrite anything unexpectedly large.
const LIMIT: u64 = 64 * 1024;

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let mut bytes = vec![];
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::other("save too large"));
    }
    Ok(Some(bytes))
}

// Keep file names out of the random sequence used for a flight.
fn unique(path: &Path, suffix: &str) -> PathBuf {
    use std::sync::atomic::AtomicU64;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    path.with_added_extension(format!("{}-{stamp}-{}.{suffix}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

fn install(path: &Path, bytes: &[u8], checkpoint: &mut impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let temp = unique(path, "tmp");
    checkpoint()?;
    let mut out = File::create_new(&temp)?;
    let result = (|| {
        checkpoint()?;
        out.write_all(bytes)?;
        out.flush()?;
        checkpoint()?;
        out.sync_all()?;
        drop(out);
        if read(&temp)?.as_deref() != Some(bytes) {
            return Err(io::Error::other("save did not read back"));
        }
        checkpoint()?;
        fs::rename(&temp, path)?;
        checkpoint()?;
        #[cfg(unix)]
        File::open(path.parent().unwrap())?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: Save = Save::new("test.txt", |s| quality(s.lines().map(|l| l.parse::<u32>().is_ok())));

    fn scratch() -> PathBuf {
        let dir = unique(&std::env::temp_dir().join("diastole"), "test");
        fs::create_dir(&dir).unwrap();
        dir.join(SAVE.name)
    }

    #[test]
    fn failure_at_either_replacement_leaves_a_complete_save() {
        let path = scratch();
        for kind in [ErrorKind::StorageFull, ErrorKind::PermissionDenied, ErrorKind::Interrupted] {
            for fail in 0..10 {
                fs::write(&path, "10").unwrap();
                let mut step = 0;
                let result = SAVE.replace(&path, "20", || {
                    let fail_here = step == fail;
                    step += 1;
                    if fail_here { Err(kind.into()) } else { Ok(()) }
                });
                assert_eq!(result.unwrap_err().kind(), kind);
                let current = if fail == 9 { "20" } else { "10" };
                assert_eq!(SAVE.load(&path), (Some(current.into()), 0));
                if fail >= 4 {
                    assert_eq!(fs::read_to_string(path.with_added_extension("bak")).unwrap(), "10");
                }
            }
        }
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn recovery_never_rotates_damage_over_the_backup() {
        let path = scratch();
        let dir = path.parent().unwrap();
        assert_eq!(SAVE.load(&path), (None, 0));
        SAVE.replace(&path, "10", || Ok(())).unwrap();
        SAVE.replace(&path, "20", || Ok(())).unwrap();
        assert_eq!(SAVE.load(&path), (Some("20".into()), 0));
        fs::write(&path, [0xff]).unwrap();
        assert_eq!(SAVE.load(&path), (Some("10".into()), 1));
        SAVE.replace(&path, "30", || Ok(())).unwrap();
        assert!(fs::read_dir(dir).unwrap().filter_map(Result::ok).any(|e| fs::read(e.path()).unwrap() == [0xff]));
        fs::write(&path, "40\nbroken").unwrap();
        assert_eq!(SAVE.load(&path), (Some("40\nbroken".into()), 2));
        SAVE.replace(&path, "40", || Ok(())).unwrap();
        assert_eq!(fs::read_to_string(path.with_added_extension("bak")).unwrap(), "10");
        assert!(SAVE.replace(&path, "bad", || Ok(())).is_err());
        assert_eq!(SAVE.load(&path), (Some("40".into()), 0));
        fs::write(&path, vec![0; LIMIT as usize + 1]).unwrap();
        assert!(SAVE.replace(&path, "50", || Ok(())).is_err());
        assert_eq!(SAVE.load(&path), (Some("10".into()), 1));
        fs::remove_dir_all(dir).unwrap();
    }
}
