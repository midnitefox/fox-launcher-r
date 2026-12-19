//! Setup collects only the two player-owned paths. Fox's own runtime is an
//! installation component, never the title executable selected by the player.
use super::*;
use config::GAME_EXE;
use std::io::{Read, Seek, SeekFrom};

fn check_folder(dir: &Path) -> Result<()> {
    ensure!(
        dir.is_absolute() && dir.is_dir(),
        "Choose the Game folder containing appdata0.rpf."
    );
    for &(rel, _) in pcsetup::GAME_FILES {
        ensure!(
            dir.join(rel).is_file(),
            "Missing {rel}. Choose the folder with the complete game files."
        );
    }
    Ok(())
}

fn check_exe(path: &Path) -> Result<()> {
    ensure!(
        path.is_absolute()
            && path
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(GAME_EXE)),
        "Select {GAME_EXE} inside Game. Other executables cannot be used here."
    );
    let mut f = fs::File::open(path)
        .with_context(|| format!("Can't open {GAME_EXE}. Browse to the game executable again."))?;
    let mut head = [0u8; 64];
    ensure!(
        f.read_exact(&mut head).is_ok() && head.starts_with(b"MZ"),
        "The file has no readable Windows header. Check your game files."
    );
    let pe = u32::from_le_bytes(head[60..64].try_into()?) as u64;
    let mut sig = [0u8; 24];
    ensure!(
        pe >= 64
            && f.seek(SeekFrom::Start(pe)).is_ok()
            && f.read_exact(&mut sig).is_ok()
            && sig.starts_with(b"PE\0\0\x64\x86")
            && sig[23] & 0x20 == 0,
        "Expected the x64 game executable. Check your copy of {GAME_EXE}."
    );
    Ok(())
}

pub fn check_pair(folder: &Path, exe: &Path) -> Result<()> {
    check_folder(folder)?;
    check_exe(exe)?;
    // The runtime mounts the executable's parent as the game volume.
    ensure!(
        exe.parent() == Some(folder)
            || exe
                .parent()
                .context("Missing parent folder")?
                .canonicalize()?
                == folder.canonicalize()?,
        "These paths point to different installations. Choose {GAME_EXE} inside the selected folder, or change the game folder."
    );
    Ok(())
}

pub fn resolve_runtime(c: &mut Config, base: &Path) {
    let saved = &c.paths.larp_exe;
    if saved.is_file()
        && !saved
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(GAME_EXE))
        && !config::is_launcher_exe(saved)
    {
        return;
    }
    c.paths.larp_exe = ["Runtime", "", "bin"]
        .into_iter()
        .flat_map(|sub| {
            ["fox-runtime.exe", "vodka.exe", "larp.exe"].map(|name| base.join(sub).join(name))
        })
        .find(|p| p.is_file() && !config::is_launcher_exe(p))
        .unwrap_or_default();
}

#[derive(Default)]
pub struct Draft {
    dir: PathBuf,
    exe: PathBuf,
    pub returning: bool,
}
impl Draft {
    fn current(c: &Config) -> Self {
        Self {
            dir: c.paths.game_dir.clone(),
            exe: c.paths.title_exe(),
            returning: false,
        }
    }
    fn folder(&mut self, path: PathBuf) {
        let inner = path.join("Game");
        self.dir = if !path.join(GAME_EXE).is_file()
            && !path.join("appdata0.rpf").is_file()
            && (inner.join(GAME_EXE).is_file() || inner.join("appdata0.rpf").is_file())
        {
            inner
        } else {
            path
        };
        self.exe = self.dir.join(GAME_EXE);
        if !self.exe.is_file() {
            self.exe.clear()
        }
    }
    fn file(&mut self, path: PathBuf) {
        if check_folder(&self.dir).is_err() && check_exe(&path).is_ok() {
            self.dir = path.parent().unwrap().to_owned();
        }
        self.exe = path;
    }
    fn show(&self, ui: &Fox) {
        let folder = check_folder(&self.dir);
        let file = check_exe(&self.exe);
        let pair = check_pair(&self.dir, &self.exe);
        let first = if self.dir.as_os_str().is_empty() {
            String::new()
        } else {
            self.dir.display().to_string()
        };
        let second = self.exe.display().to_string();
        let error = if !second.is_empty() && file.is_err() {
            file.as_ref().err()
        } else if first.is_empty() {
            None
        } else if folder.is_err() {
            folder.as_ref().err()
        } else if second.is_empty() {
            None
        } else {
            pair.as_ref().err()
        };
        ui.set_setup_error(error.map(ToString::to_string).unwrap_or_default().into());
        ui.set_folder_ok(folder.is_ok());
        ui.set_title_ok(file.is_ok() && (folder.is_err() || pair.is_ok()));
        ui.set_setup_folder(first.into());
        ui.set_setup_file(second.into());
        ui.set_setup_complete(pair.is_ok());
        ui.set_setup_recover(
            folder.is_ok() && pair.is_err() && check_exe(&self.dir.join(GAME_EXE)).is_ok(),
        );
    }
    fn commit(&self, original: &Config, base: &Path) -> Result<Config> {
        check_pair(&self.dir, &self.exe)?;
        let mut c = original.clone();
        resolve_runtime(&mut c, base);
        let p = &mut c.paths;
        // Keep user-defined bindings. Re-evaluate only a missing or game-relative default.
        let previous = p.game_dir.join("bindings.ini");
        if p.bindings.as_os_str().is_empty() || !p.bindings.is_file() || p.bindings == previous {
            let local = self.dir.join("bindings.ini");
            p.bindings = if local.is_file() {
                local
            } else {
                p.data_dir.join("bindings.ini")
            };
        }
        p.game_dir = self.dir.clone();
        p.game_exe = self.exe.clone();
        Ok(c)
    }
}

impl State {
    pub(super) fn paths_ok(&self) -> bool {
        check_pair(&self.cfg.paths.game_dir, &self.cfg.paths.title_exe()).is_ok()
    }
    pub(super) fn setup_status(&self, ui: &Fox) {
        let p = &self.cfg.paths;
        let root = p.larp_exe.parent();
        let runtime = dir(&self.cfg).is_ok();
        let shaders = runtime
            && root
                .and_then(|r| pcsetup::resolve_shader_replace_dir(&self.cfg, r))
                .is_some_and(|d| {
                    fs::read_dir(d).is_ok_and(|mut files| {
                        files.any(|e| {
                            e.is_ok_and(|f| {
                                f.path()
                                    .extension()
                                    .is_some_and(|x| x.eq_ignore_ascii_case("dxil"))
                                    && f.path().is_file()
                            })
                        })
                    })
                });
        let core = runtime && root.is_some_and(runtimes::agility_ready);
        let paths = self.paths_ok();
        let saved = self.home.join("launcher-config.json").is_file();
        let message = if !runtime {
            "Extract the full Fox Launcher R ZIP. Keep Runtime beside the launcher."
        } else if !shaders && !p.shader_replace.as_os_str().is_empty() {
            "Check the shader override in Settings → Game & Paths."
        } else if !shaders {
            "Missing shader files. Extract the full Runtime folder from the Fox Launcher R ZIP."
        } else if !core {
            "Setup will download Direct3D 12 Agility from Microsoft and verify its files. Internet required."
        } else {
            ""
        };
        ui.set_setup_notice(message.into());
        ui.set_needs_runtime(runtime && shaders && !core);
        ui.set_configured(paths && saved);
        ui.set_launchable(paths && saved && message.is_empty());
    }
    pub(super) fn get_agility(&mut self, ui: &Fox, initial: bool) -> Result<()> {
        ensure!(
            !self.testing && !self.worker && !self.run.busy(),
            "Finish the current operation first."
        );
        let root = dir(&self.cfg)?;
        let tx = self.tx.clone();
        let cfg = self.cfg.clone();
        self.worker = true;
        ui.set_busy(true);
        ui.set_status("Getting Direct3D 12 Agility from Microsoft…".into());
        thread::spawn(move || {
            let result = idle(&cfg).and_then(|_| {
                runtimes::install(&tx, &root, Some("agility"))?;
                ensure!(
                    runtimes::agility_ready(&root),
                    "Direct3D 12 verification failed."
                );
                Ok(())
            });
            let _ = tx.0.send(Event::Agility(initial, result));
        });
        Ok(())
    }
    pub(super) fn begin_setup(&mut self, ui: &Fox) {
        self.setup_status(ui);
        let mut setup = Draft::current(&self.cfg);
        if !setup.dir.as_os_str().is_empty()
            && !setup.dir.join(GAME_EXE).is_file()
            && !setup.exe.is_file()
        {
            setup.exe.clear();
        }
        if setup.dir.as_os_str().is_empty() {
            let sub = self.base.join("Game");
            if sub.join(GAME_EXE).is_file() {
                setup.folder(sub)
            } else if self
                .base
                .parent()
                .is_some_and(|p| p.join("Game").join(GAME_EXE).is_file())
            {
                setup.folder(self.base.parent().unwrap().join("Game"));
            }
        }
        setup.returning = ui.get_configured();
        ui.set_setup_edit(setup.returning);
        setup.show(ui);
        self.setup = Some(setup);
        ui.set_dialog("".into());
        ui.set_setting_up(true);
    }

    pub(super) fn setup_action(&mut self, ui: &Fox, k: &str) -> Result<()> {
        let draft = self.setup.as_mut().context("Open game setup first.")?;
        match k {
            "setup-later" => {
                self.setup = None;
                ui.set_setting_up(false);
            }
            "setup-recover" => {
                draft.folder(draft.dir.clone());
                draft.show(ui);
            }
            "setup-folder" | "setup-file" => {
                ensure!(!self.testing, "File selection unavailable in tests");
                let mut picker = rfd::FileDialog::new();
                if draft.dir.is_dir() {
                    picker = picker.set_directory(&draft.dir)
                }
                if k == "setup-folder" {
                    if let Some(path)=picker.set_title("Choose Game — the folder containing appdata0.rpf and game_scarlett_master.exe").pick_folder(){
                        draft.folder(path);
                    }else{return Ok(())}
                } else if let Some(path) = picker
                    .set_title("Select game_scarlett_master.exe inside the Game folder")
                    .set_file_name(GAME_EXE)
                    .add_filter("Game executable", &["exe"])
                    .pick_file()
                {
                    draft.file(path);
                } else {
                    return Ok(());
                }
                draft.show(ui);
            }
            "setup-save" => {
                let initial = !draft.returning;
                let cfg = draft.commit(&self.cfg, &self.base)?;
                let stored = read_cfg(&self.home)?;
                ensure!(
                    stored == self.cfg,
                    "Settings changed outside Fox. Reopen Fox to reload them."
                );
                profiles::record_paths(&self.base, &self.home, &cfg)?;
                cfg.save(&self.home)?;
                self.setup = None;
                ui.set_setting_up(false);
                self.reload(ui)?;
                if !self.testing {
                    self.refresh_libs(ui)
                }
                self.nav(ui, 0, 0);
                if ui.get_needs_runtime() && !self.testing {
                    return self.get_agility(ui, initial);
                }
                ui.set_status(
                    if ui.get_launchable() {
                        "Game paths saved. You can prepare shaders before your first launch."
                    } else {
                        ""
                    }
                    .into(),
                );
                if initial {
                    self.offer_saves(ui, true)?;
                }
            }
            _ => anyhow::bail!("Unknown setup action"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game(dir: &Path) -> Result<PathBuf> {
        for &(file, _) in pcsetup::GAME_FILES {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, b"fixture")?;
        }
        let exe = dir.join(GAME_EXE);
        let mut bytes = [0u8; 96];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60] = 64;
        bytes[64..70].copy_from_slice(b"PE\0\0\x64\x86");
        fs::write(&exe, bytes)?;
        Ok(exe)
    }
    #[test]
    fn folder_parent_or_file_lead_to_the_same_install() -> Result<()> {
        let t = tempfile::tempdir()?;
        let folder = t.path().join("Game");
        let exe = game(&folder)?;
        let original = read_cfg(t.path())?;
        for choice in [folder.clone(), t.path().to_path_buf(), exe.clone()] {
            let mut d = Draft::default();
            if choice.is_dir() {
                d.folder(choice)
            } else {
                d.file(choice)
            }
            let c = d.commit(&original, t.path())?;
            assert_eq!(c.paths.game_dir, folder);
            assert_eq!(c.paths.title_exe(), exe);
            assert_eq!(c.paths.data_dir, original.paths.data_dir);
            assert_ne!(c.paths.data_dir, folder.join("data"));
            assert!(!t.path().join("launcher-config.json").exists());
        }
        Ok(())
    }
    #[test]
    fn stale_files_wrong_programs_and_mixed_folders_never_commit() -> Result<()> {
        let t = tempfile::tempdir()?;
        let dir = t.path().join("Game");
        let exe = game(&dir)?;
        let other = game(&t.path().join("second"))?;
        let mut d = Draft::default();
        d.folder(dir.clone());
        d.file(other);
        assert!(d.commit(&Config::default(), t.path()).is_err());
        let wrong = dir.join("victory.exe");
        fs::copy(&exe, &wrong)?;
        assert!(check_pair(&dir, &wrong).is_err());
        fs::write(&exe, b"MZ")?;
        assert!(check_pair(&dir, &exe).is_err());
        game(&dir)?;
        for &(name, _) in pcsetup::GAME_FILES {
            fs::remove_file(dir.join(name))?;
            assert!(check_pair(&dir, &exe).is_err());
            game(&dir)?;
        }
        Ok(())
    }
    #[test]
    fn restart_uses_saved_executable_and_existing_bindings() -> Result<()> {
        let t = tempfile::tempdir()?;
        let folder = t.path().join("Game");
        let exe = game(&folder)?;
        let controls = folder.join("bindings.ini");
        fs::write(&controls, b"; keep")?;
        let mut c = read_cfg(t.path())?;
        c.paths.bindings.clear();
        let mut d = Draft::default();
        d.file(exe.clone());
        d.commit(&c, t.path())?.save(t.path())?;
        let mut restored = read_cfg(t.path())?;
        assert_eq!(restored.paths.game_exe, exe);
        assert_eq!(restored.paths.bindings, controls);
        assert_eq!(fs::read(&controls)?, b"; keep");
        let own = t.path().join("mine.ini");
        fs::write(&own, b"; custom")?;
        restored.paths.bindings = own.clone();
        assert_eq!(d.commit(&restored, t.path())?.paths.bindings, own);
        fs::remove_file(&exe)?;
        assert!(check_pair(&folder, &restored.paths.title_exe()).is_err());
        Ok(())
    }
    #[test]
    fn legacy_profile_uses_sibling_without_rewriting_config() -> Result<()> {
        let t = tempfile::tempdir()?;
        let mut c = Config::default();
        c.paths.game_dir = t.path().join("Game");
        let exe = game(&c.paths.game_dir)?;
        c.save(t.path())?;
        let file = t.path().join("launcher-config.json");
        let before = fs::read(&file)?;
        assert_eq!(read_cfg(t.path())?.paths.title_exe(), exe);
        assert_eq!(before, fs::read(file)?);
        Ok(())
    }
}
