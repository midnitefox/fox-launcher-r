//! Profile IDs come from the direct children of Profiles. Display names never become paths.
use super::*;
use save_import::{
    TITLE, plain_dir,
    slots::{self, Slot},
};
use std::time::{SystemTime, UNIX_EPOCH};

const NAME: &str = "profile-name.txt";
const CONFIG: &str = "launcher-config.json";
pub const MAIN: &str = "main";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub home: PathBuf,
    pub data: PathBuf,
    pub slots: Vec<Slot>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    pub date: String,
    pub label: String,
}

fn small(path: &Path, limit: u64) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || save_import::save_layout::linked(&meta) || meta.len() > limit {
        return None;
    }
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= 36
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
pub fn check_name<'a>(profiles: &[Profile], except: &str, input: &'a str) -> Result<&'a str> {
    let name = input.trim();
    ensure!(
        valid_name(name),
        "Use 1 to 36 characters for the profile name."
    );
    ensure!(
        !profiles
            .iter()
            .any(|p| p.id != except && p.name.to_lowercase() == name.to_lowercase()),
        "That profile name is already in use."
    );
    Ok(name)
}
fn direct(root: &Path) -> impl Iterator<Item = PathBuf> {
    let dirs = if plain_dir(root) {
        fs::read_dir(root).ok()
    } else {
        None
    };
    dirs.into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| plain_dir(p))
}
pub fn tree(data: &Path) -> PathBuf {
    data.join(TITLE).join("saves")
}
fn safe_dirs(data: &Path) -> bool {
    [data.to_owned(), data.join(TITLE), tree(data)]
        .iter()
        .all(|p| match fs::symlink_metadata(p) {
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
            Ok(m) => m.is_dir() && !save_import::save_layout::linked(&m),
        })
}
pub fn snapshot(data: &Path) -> Vec<Slot> {
    if safe_dirs(data) {
        slots::list(&tree(data))
    } else {
        vec![]
    }
}
pub fn label(home: &Path, base: &Path) -> String {
    small(&home.join(NAME), 160)
        .filter(|s| valid_name(s))
        .unwrap_or_else(|| {
            if home == base {
                "Main".into()
            } else {
                home.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }
        })
}
// Discovered profiles may carry paths from another computer. A secondary
// profile can use the installation defaults or paths chosen in Fox on this PC.
fn path_set(cfg: &Config) -> Value {
    json!([&cfg.paths, &cfg.launch.mfg_unlocker])
}
fn known_paths(base: &Path) -> Result<std::collections::BTreeMap<String, Value>> {
    let path = base.join("profile-paths.json");
    if !path.try_exists()? {
        return Ok(Default::default());
    }
    let contents = small(&path, 4 << 20).context("Could not read saved profile paths.")?;
    Ok(serde_json::from_str(&contents)?)
}
pub fn record_paths(base: &Path, home: &Path, cfg: &Config) -> Result<()> {
    if base == home {
        return Ok(());
    }
    let mut map = known_paths(base)?;
    let key = home
        .file_name()
        .and_then(|s| s.to_str())
        .context("Missing profile ID")?;
    map.insert(key.into(), path_set(cfg));
    settings::atomic_write(&base.join("profile-paths.json"), &serde_json::to_vec(&map)?)
}
fn approved_paths(p: &Profile, base: &Path, cfg: &Config) -> Result<bool> {
    let main = read_cfg(base)?;
    let paths = &cfg.paths;
    let initial = paths.game_dir == main.paths.game_dir
        && paths.title_exe() == main.paths.title_exe()
        && paths.larp_exe == main.paths.larp_exe
        && paths.mods_dir == main.paths.mods_dir
        && paths.shader_replace == main.paths.shader_replace
        && paths.cache_dir == main.paths.cache_dir
        && cfg.launch.mfg_unlocker == main.launch.mfg_unlocker
        && (paths.bindings == p.home.join("bindings.ini")
            || paths.bindings == p.data.join("bindings.ini")
            || paths.bindings == main.paths.bindings);
    Ok(initial || known_paths(base)?.get(&p.id) == Some(&path_set(cfg)))
}
fn identity(dir: &Path) -> String {
    fs::canonicalize(dir)
        .unwrap_or_else(|_| dir.to_owned())
        .to_string_lossy()
        .to_lowercase()
}

pub fn inventory(base: &Path, main: &Config) -> Vec<Profile> {
    let make = |id: String, home: PathBuf, data: PathBuf| Profile {
        name: label(&home, base),
        id,
        home,
        slots: snapshot(&data),
        data,
    };
    let mut profiles = vec![make(MAIN.into(), base.into(), main.paths.data_dir.clone())];
    let mut seen = std::collections::HashSet::from([identity(&main.paths.data_dir)]);
    for home in direct(&base.join("Profiles")) {
        let Some(id) = home.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if id.starts_with('.')
            || id.eq_ignore_ascii_case(MAIN)
            || id.trim() != id
            || id.contains(char::is_control)
        {
            continue;
        }
        let data = home.join("data");
        if !safe_dirs(&data) || (!home.join(CONFIG).is_file() && !plain_dir(&tree(&data))) {
            continue;
        }
        if seen.insert(identity(&data)) {
            profiles.push(make(id.to_owned(), home, data));
        }
    }
    profiles[1..].sort_by_cached_key(|p| p.name.to_lowercase());
    profiles
}
pub fn selected(base: &Path, profiles: &[Profile]) -> Option<Profile> {
    let id = small(&base.join("collection.txt"), 1024).unwrap_or_default();
    profiles
        .iter()
        .find(|p| {
            p.id.eq_ignore_ascii_case(if id.is_empty() { MAIN } else { &id })
        })
        .cloned()
}
impl Profile {
    pub fn check(&self, base: &Path) -> Result<()> {
        ensure!(
            plain_dir(&self.home)
                && (self.home == base
                    || (plain_dir(&base.join("Profiles"))
                        && self.home.parent() == Some(&base.join("Profiles"))))
                && safe_dirs(&self.data),
            "The save folder has moved or contains a folder link."
        );
        let config = self.home.join(CONFIG);
        if config.try_exists()? {
            let meta = fs::symlink_metadata(&config)?;
            ensure!(
                meta.is_file() && !save_import::save_layout::linked(&meta),
                "Choose a profile without links."
            );
            let cfg = read_cfg(&self.home)?;
            ensure!(
                cfg.paths.data_dir == self.data,
                "This profile points to another location. Import its saves into a new profile instead."
            );
            if self.home != base {
                ensure!(
                    approved_paths(self, base, &cfg)?,
                    "This profile has different installation paths. Choose Import saves to copy progress without external settings."
                );
            }
        } else if self.home == base {
            ensure!(
                read_cfg(base)?.paths.data_dir == self.data,
                "The save location changed."
            );
        }
        Ok(())
    }
    pub fn backups(&self) -> Vec<Backup> {
        let mut out = vec![];
        if !safe_dirs(&self.data) {
            return vec![];
        }
        for (dir, prefix, automatic) in [
            (self.data.join("Backups"), "Custom-", false),
            (self.data.join(TITLE), "saves-backup-", true),
        ] {
            for p in direct(&dir) {
                let Some(n) = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.strip_prefix(prefix))
                    .and_then(|n| n.parse::<u64>().ok())
                else {
                    continue;
                };
                let path = if automatic {
                    p
                } else if plain_dir(&p.join(TITLE)) {
                    tree(&p)
                } else {
                    continue;
                };
                if !plain_dir(&path) {
                    continue;
                }
                let label = if automatic {
                    "Before restore"
                } else {
                    "Save backup"
                };
                out.push((
                    n,
                    Backup {
                        path,
                        date: slots::date(n / 1_000_000_000, true),
                        label: label.into(),
                    },
                ));
            }
        }
        out.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        out.into_iter().map(|(_, b)| b).collect()
    }
}

// Resolve only conventional paths beneath the chosen folder. Never search the disk.
pub fn source(folder: &Path) -> Result<PathBuf> {
    ensure!(plain_dir(folder), "Choose a regular folder without links.");

    for parts in [
        &["data", TITLE, "saves"][..],
        &[TITLE, "saves"],
        &["saves"],
        &[],
    ] {
        if parts.is_empty()
            && !folder
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("saves") || n.starts_with("saves-backup-"))
        {
            continue;
        }
        let mut p = folder.to_path_buf();
        if parts.iter().all(|part| {
            p.push(part);
            plain_dir(&p)
        }) && !slots::list(&p).is_empty()
        {
            return Ok(p);
        }
    }
    anyhow::bail!(
        "No complete story saves found. Choose the installation, data, 7952987A or saves folder, or a Fox backup."
    )
}
pub fn seed(active: &Config, home: &Path, stage: &Path) -> Result<()> {
    let mut cfg = active.clone();
    cfg.paths.data_dir = home.join("data");
    cfg.paths.bindings = cfg.paths.data_dir.join("bindings.ini");
    let data = stage.join("data");
    fs::create_dir_all(data.join(TITLE))?;
    for (from, to) in [
        (
            settings::path(&active.paths.data_dir),
            settings::path(&data),
        ),
        (active.paths.bindings.clone(), data.join("bindings.ini")),
    ] {
        if !to.try_exists()? && from.is_file() {
            let meta = fs::symlink_metadata(&from)?;
            ensure!(
                !save_import::save_layout::linked(&meta),
                "Copy settings only from regular files."
            );
            settings::atomic_write(&to, &fs::read(from)?)?;
        }
    }
    cfg.save(stage)
}

pub fn create(base: &Path, active: &Config, name: &str, import: Option<&Path>) -> Result<String> {
    let list = inventory(base, &read_cfg(base)?);
    let name = check_name(&list, "", name)?;
    let parent = base.join("Profiles");
    if !parent.try_exists()? {
        fs::create_dir(&parent)?;
    }
    ensure!(plain_dir(&parent), "Profiles must be a regular folder.");
    let id = format!(
        "profile-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let home = parent.join(&id);
    let stage = tempfile::Builder::new()
        .prefix(".fox-")
        .tempdir_in(&parent)?;
    seed(active, &home, stage.path())?;
    settings::atomic_write(&stage.path().join(NAME), name.as_bytes())?;
    if let Some(path) = import {
        save_import::import_tree(path, &stage.path().join("data"))?;
    }
    ensure!(!home.try_exists()?, "Profile already exists.");
    let staged = read_cfg(stage.path())?;
    record_paths(base, &home, &staged)?;
    fs::rename(stage.path(), home)?;
    Ok(id)
}
pub fn rename(base: &Path, p: &Profile, name: &str) -> Result<()> {
    let list = inventory(base, &read_cfg(base)?);
    let name = check_name(&list, &p.id, name)?;
    ensure!(
        list.contains(p),
        "The profile changed. Refresh before renaming."
    );
    p.check(base)?;
    settings::atomic_write(&p.home.join(NAME), name.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(root: &Path, id: &str) -> Result<PathBuf> {
        let file = tree(root).join("user/game").join(id).join("save");
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(&file, b"story")?;
        Ok(file)
    }

    #[test]
    fn no_duplicate_or_foreign_executable_in_discovery() -> Result<()> {
        let t = tempfile::tempdir()?;
        let base = t.path();
        let mut main = read_cfg(base)?;
        let home = base.join("Profiles/Other");
        main.paths.data_dir = home.join("data");
        sample(&main.paths.data_dir, "SARC0001")?;
        assert_eq!(inventory(base, &main).len(), 1);
        main.paths.data_dir = base.join("data");
        main.save(base)?;
        let mut cfg = main.clone();
        cfg.paths.data_dir = home.join("data");
        cfg.paths.game_exe = base.join("foreign.exe");
        cfg.save(&home)?;
        let p = inventory(base, &main).remove(1);
        assert!(p.check(base).is_err());
        record_paths(base, &home, &cfg)?;
        p.check(base)?;
        cfg.paths.mods_dir = base.join("foreign");
        cfg.save(&home)?;
        assert!(p.check(base).is_err());
        Ok(())
    }

    #[test]
    fn detects_third_collection_and_new_slot_ignoring_staging_and_backups() -> Result<()> {
        let t = tempfile::tempdir()?;
        let base = t.path();
        let main = read_cfg(base)?;
        let extra = base.join("Profiles/Campaign/data");
        sample(&base.join("Profiles/Earlier/data"), "SARC0000")?;
        sample(&extra, "SARC0000")?;
        sample(&base.join("Profiles/.fox-private/data"), "SARC0001")?;
        sample(&extra.join("Backups/Custom-4"), "SARC0003")?;
        let rows = inventory(base, &main);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1].slots.len(), 1);
        sample(&extra, "SARC0002")?;
        assert_eq!(inventory(base, &main)[1].slots.len(), 2);
        fs::write(base.join("collection.txt"), "earlier")?;
        assert_eq!(selected(base, &rows).unwrap().id, "Earlier");
        fs::write(base.join("collection.txt"), "../Campaign")?;
        assert!(selected(base, &rows).is_none());
        Ok(())
    }

    #[test]
    fn create_rename_and_restart_keep_independent_paths_and_controls() -> Result<()> {
        let t = tempfile::tempdir()?;
        let base = t.path();
        let mut main = read_cfg(base)?;
        main.paths.data_dir = base.join("data");
        main.paths.bindings = base.join("bindings.ini");
        main.save(base)?;
        fs::write(&main.paths.bindings, b"[Gamepad]")?;
        sample(&main.paths.data_dir, "SARC0000")?;
        fs::write(settings::path(&main.paths.data_dir), b"draw_scale=1")?;
        let id = create(base, &main, "Trip", None)?;
        let p = inventory(base, &main).remove(1);
        p.check(base)?;
        assert_eq!(p.id, id);
        assert!(p.slots.is_empty());
        let copy = read_cfg(&p.home)?;
        assert_eq!(copy.paths.data_dir, p.home.join("data"));
        assert_eq!(fs::read(&copy.paths.bindings)?, b"[Gamepad]");
        assert_eq!(fs::read(settings::path(&p.data))?, b"draw_scale=1");
        fs::write(copy.paths.bindings, b"Different")?;
        assert_eq!(fs::read(&main.paths.bindings)?, b"[Gamepad]");
        assert!(rename(base, &p, "maIN").is_err());
        assert!(rename(base, &p, " ").is_err());
        assert!(create(base, &main, "TRIP", None).is_err());
        rename(base, &p, "Night shift")?;
        fs::write(base.join("collection.txt"), &id)?;
        let after = selected(base, &inventory(base, &main)).unwrap();
        assert_eq!(after.name, "Night shift");
        assert_eq!(after.home, p.home);
        assert_eq!(snapshot(&main.paths.data_dir).len(), 1);
        Ok(())
    }

    #[test]
    fn import_recognizes_parent_locations_keeps_source_and_isolates_executable() -> Result<()> {
        let t = tempfile::tempdir()?;
        let base = t.path();
        let main = read_cfg(base)?;
        let install = base.join("External");
        let data = install.join("data");
        let save = sample(&data, "SARC0000")?;
        fs::write(install.join(CONFIG), b"foreign config")?;
        fs::write(save.with_file_name("empty"), b"")?;
        for path in [&install, &data, &data.join(TITLE), &tree(&data)] {
            assert_eq!(source(path)?, tree(&data));
        }
        let id = create(base, &main, "Imported", Some(&source(&install)?))?;
        let p = inventory(base, &main)
            .into_iter()
            .find(|p| p.id == id)
            .unwrap();
        assert_eq!(p.slots.len(), 1);
        assert_eq!(read_cfg(&p.home)?.paths.larp_exe, main.paths.larp_exe);
        assert!(tree(&p.data).join("user/game/SARC0000/empty").exists());
        fs::write(tree(&p.data).join("user/game/SARC0000/save"), b"updated")?;
        assert_eq!(fs::read(save)?, b"story");
        assert!(!tree(&main.paths.data_dir).exists());
        assert!(create(base, &main, "Rejected", Some(&data.join("unknown"))).is_err());
        assert_eq!(inventory(base, &main).len(), 2);
        Ok(())
    }
    #[test]
    fn save_history_covers_backups_and_reversible_restore_into_empty_profile() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path();
        let main = read_cfg(base)?;
        let p = inventory(base, &main).remove(0);
        let external = base.join("outside");
        sample(&external, "SARC0001")?;
        save_import::import_tree(&tree(&external), &p.data)?;
        assert!(p.backups().is_empty());
        save_import::backup_custom(&p.data)?;
        let backup = p.backups().remove(0);
        let active = tree(&p.data).join("user/game/SARC0001/save");
        fs::write(&active, b"later")?;
        save_import::import_tree(&backup.path, &p.data)?;
        assert_eq!(fs::read(&active)?, b"story");
        let both = p.backups();
        assert_eq!(both.len(), 2);
        let undo = &both
            .iter()
            .find(|b| b.label == "Before restore")
            .unwrap()
            .path;
        assert_eq!(source(undo)?, *undo);
        save_import::import_tree(undo, &p.data)?;
        assert_eq!(fs::read(&active)?, b"later");
        assert_eq!(p.backups().len(), 3);
        Ok(())
    }
}
