use super::*;
use profiles::{Backup, Profile};
use save_import::slots::{self, Slot};
use std::time::Instant;

#[derive(Default)]
pub struct Manager {
    list: Vec<Profile>,
    pub(super) focus: String,
    history: Vec<Backup>,
    pending: Option<Transfer>,
    found: Vec<profiles::Found>,
    source: Option<PathBuf>,
    checked: Option<Instant>,
}

struct Transfer {
    source: PathBuf,
    slots: Vec<Slot>,
    target: Profile,
    // Import into a new isolated profile, or restore the one being viewed.
    new_name: Option<String>,
}
type Receipt = (String, String);
impl Transfer {
    fn execute(self, base: &Path, home: &Path, active: &Config) -> Result<Receipt> {
        self.target.check(base)?;
        ensure!(
            self.target.slots == profiles::snapshot(&self.target.data)
                && self.slots == slots::list(&self.source),
            "The saves changed during review. Check them again."
        );
        ensure!(
            read_cfg(home)?.paths.data_dir == active.paths.data_dir,
            "The active profile changed."
        );
        if let Some(name) = self.new_name {
            ensure!(self.target.home == home, "Active profile changed.");
            if !self.target.slots.is_empty() {
                save_import::backup_custom(&self.target.data)?;
            }
            let id = profiles::create(base, active, &name, Some(&self.source))?;
            Ok((
                id,
                format!("Imported into {name}. Choose Use profile to switch."),
            ))
        } else {
            let existing = profiles::tree(&self.target.data).try_exists()?;
            save_import::import_tree(&self.source, &self.target.data)?;
            let note = if existing {
                " Previous files are in Backups."
            } else {
                ""
            };
            Ok((
                self.target.id,
                format!("Restored {}.{note}", self.target.name),
            ))
        }
    }
}

fn count(n: usize) -> String {
    match n {
        0 => "No story saves".into(),
        1 => "1 story save".into(),
        _ => format!("{n} story saves"),
    }
}
fn summary(p: &Profile) -> String {
    p.slots
        .first()
        .map_or_else(|| p.name.clone(), |x| format!("{}  ·  {}", x.title, p.name))
}

impl State {
    pub(super) fn clear_transfer(&mut self) {
        self.manager.pending = None;
    }
    fn focused(&self) -> Result<Profile> {
        self.manager
            .list
            .iter()
            .find(|p| p.id == self.manager.focus)
            .cloned()
            .context("Refresh and choose a profile.")
    }
    pub(super) fn refresh_saves(&mut self, ui: &Fox, force: bool) -> Result<()> {
        self.manager.checked = Some(Instant::now());
        let list = profiles::inventory(&self.base, &read_cfg(&self.base)?);
        let active = list
            .iter()
            .find(|p| p.home == self.home)
            .context("The active profile is no longer available. Reopen Fox.")?;
        ensure!(
            active.data == self.cfg.paths.data_dir,
            "Save location changed. Reopen Fox."
        );
        ui.set_has_saves(!active.slots.is_empty());
        ui.set_save_label(summary(active).into());
        let p = list
            .iter()
            .find(|p| p.id == self.manager.focus)
            .unwrap_or(active);
        let history = if ui.get_page() == 6 {
            p.backups()
        } else {
            vec![]
        };
        if !force && list == self.manager.list && history == self.manager.history {
            return Ok(());
        }
        self.manager.focus = p.id.clone();
        if ui.get_page() == 6 {
            ui.set_profile_rows(array(
                list.iter()
                    .map(|entry| Item {
                        id: entry.id.as_str().into(),
                        title: entry.name.as_str().into(),
                        value: count(entry.slots.len()).into(),
                        kind: if entry.home == self.home {
                            "Active"
                        } else {
                            ""
                        }
                        .into(),
                        sub: Default::default(),
                    })
                    .collect(),
            ));
            ui.set_current_profile(p.name.as_str().into());
            ui.set_profile_id(p.id.as_str().into());
            ui.set_profile_active(p.home == self.home);
            ui.set_can_open(profiles::tree(&p.data).is_dir());
            ui.set_slot_rows(array(
                p.slots
                    .iter()
                    .map(|slot| Item {
                        id: slot.id.as_str().into(),
                        title: slot.title.as_str().into(),
                        sub: slot.when().into(),
                        kind: slot.kind.as_str().into(),
                        value: Default::default(),
                    })
                    .collect(),
            ));
            ui.set_backup_rows(array(
                history
                    .iter()
                    .enumerate()
                    .map(|(n, b)| Item {
                        id: n.to_string().into(),
                        title: b.label.as_str().into(),
                        sub: b.date.as_str().into(),
                        ..Default::default()
                    })
                    .collect(),
            ));
        }
        self.manager.list = list;
        self.manager.history = history;
        Ok(())
    }

    pub(super) fn poll_saves(&mut self, ui: &Fox) {
        if self.testing
            || !matches!(ui.get_page(), 0 | 6)
            || self.setup.is_some()
            || self.worker
            || ui.get_busy()
            || !ui.get_dialog().is_empty()
            || !ui.get_review_title().is_empty()
            || self
                .manager
                .checked
                .is_some_and(|t| t.elapsed() < Duration::from_secs(5))
        {
            return;
        }
        if let Err(e) = self.refresh_saves(ui, false) {
            ui.set_status(format!("{e:#}").into());
        }
    }
    fn switch(&mut self, ui: &Fox, p: &Profile) -> Result<()> {
        idle(&self.cfg)?;
        p.check(&self.base)?;
        ensure!(
            self.base.join("launcher-config.json").is_file(),
            "Complete game setup before switching profiles."
        );
        if !p.home.join("launcher-config.json").try_exists()? {
            ensure!(p.home != self.base, "Set up the game in Main first.");
            profiles::seed(&self.cfg, &p.home, &p.home)?;
            profiles::record_paths(&self.base, &p.home, &read_cfg(&p.home)?)?;
        }
        let cfg = read_cfg(&p.home)?;
        settings::load(&cfg.paths.data_dir)?;
        settings::atomic_write(&self.base.join("collection.txt"), p.id.as_bytes())?;
        self.home = p.home.clone();
        self.trim = None;
        self.reload(ui)?;
        if !self.testing {
            self.refresh_libs(ui);
        }
        ui.set_status(format!("{} is active for the next launch.", p.name).into());
        Ok(())
    }
    fn save_job(&mut self, ui: &Fox, job: impl FnOnce() -> Result<Receipt> + Send + 'static) {
        self.worker = true;
        ui.set_busy(true);
        ui.set_status("Checking and copying save files…".into());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.0.send(Event::ProgressFiles(job()));
        });
    }
    pub(super) fn files_done(&mut self, ui: &Fox, result: Result<Receipt>) {
        self.worker = false;
        ui.set_busy(false);
        let outcome = result.and_then(|(id, msg)| {
            if ui.get_page() != 6 && !self.manager.list.iter().any(|p| p.id == id) {
                self.nav(ui, 6, 0);
            }
            self.manager.focus = id;
            ui.set_history_view(false);
            self.refresh_saves(ui, true)?;
            ui.set_status(msg.into());
            Ok(())
        });
        if let Err(e) = outcome {
            ui.set_status("Save operation failed.".into());
            import_ui::sheet(ui, "Check save files", &format!("{e:#}"), "", "", "");
        }
    }
    pub(super) fn review_files(
        &mut self,
        ui: &Fox,
        target: Profile,
        source: PathBuf,
        new_name: Option<String>,
    ) -> Result<()> {
        target.check(&self.base)?;
        let slots = slots::list(&source);
        ensure!(!slots.is_empty(), "No readable story slots in that folder.");
        let mut details = count(slots.len());
        for slot in &slots {
            details.push_str(&format!(
                "\n{}  ·  {}  ·  {}",
                slot.title,
                slot.kind,
                slot.when()
            ));
        }
        let folder: PathBuf = source.components().collect();
        details.push_str(&format!("\n\n{}", folder.display()));
        let (title, note, action) = if let Some(name) = &new_name {
            let note = if target.slots.is_empty() {
                "Your active profile stays selected.".into()
            } else {
                format!("Fox will back up {} first. It stays active.", target.name)
            };
            (
                format!("Import into {name}?"),
                format!(
                    "{note} Only the save folder is copied, including player data and in-game preferences."
                ),
                "Import saves",
            )
        } else {
            let warning = if profiles::tree(&target.data).try_exists()? {
                format!(
                    "This replaces all saves, player data and in-game preferences in {} ({}). Fox keeps the previous folder in Backups first.",
                    target.name,
                    count(target.slots.len())
                )
            } else {
                format!(
                    "This adds the full save folder to {}, including player data and in-game preferences.",
                    target.name
                )
            };
            (
                format!("Restore {}?", target.name),
                warning,
                "Restore saves",
            )
        };
        self.manager.pending = Some(Transfer {
            source,
            slots,
            target,
            new_name,
        });
        import_ui::sheet(ui, &title, &details, &note, action, "save-commit");
        Ok(())
    }

    pub(super) fn offer_saves(&mut self, ui: &Fox, initial: bool) -> Result<()> {
        if initial && self.manager.list.iter().any(|p| !p.slots.is_empty()) {
            return Ok(());
        }
        let loc = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let user = std::env::var_os("USERPROFILE").map(PathBuf::from);
        self.manager.found = profiles::discover(
            &self.base,
            &self.cfg.paths.game_dir,
            &self.manager.list,
            if self.testing { None } else { loc.as_deref() },
            if self.testing { None } else { user.as_deref() },
        );
        if self.manager.found.is_empty() {
            if !initial {
                self.browse_import(ui)?;
            }
            return Ok(());
        }
        let mut opts: Vec<_> = self
            .manager
            .found
            .iter()
            .enumerate()
            .map(|(i, x)| (i.to_string(), x.description.clone()))
            .collect();
        opts.push(("browse".into(), "Choose another folder…".into()));
        self.modal(ui,Row::pick("save-source","Existing saves found","Choose a set of saves to review. Fox will import a separate copy only after you confirm. Cancel to skip.","",opts));
        Ok(())
    }
    fn browse_import(&mut self, ui: &Fox) -> Result<()> {
        ensure!(!self.testing, "No folder picker during tests.");
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("Choose the old Fox Launcher folder, data, saves or a backup")
            .pick_folder()
        {
            self.name_import(ui, profiles::source(&dir)?)?;
        }
        Ok(())
    }
    pub(super) fn name_import(&mut self, ui: &Fox, source: PathBuf) -> Result<()> {
        let slots = slots::list(&source);
        let latest = slots.first().context("No complete story saves found.")?;
        let description = format!(
            "{}  ·  {}  ·  {}\nChoose a name for this copy. You can review all slots before importing.",
            count(slots.len()),
            latest.title,
            latest.when()
        );
        let mut name = "Imported".to_string();
        for i in 2.. {
            if profiles::check_name(&self.manager.list, "", &name).is_ok() {
                break;
            }
            name = format!("Imported {i}");
        }
        self.manager.source = Some(source);
        self.modal(
            ui,
            Row::new(
                "save-import",
                "Name the imported profile",
                &description,
                &name,
                "edit",
            ),
        );
        ui.set_submit_label("Review".into());
        Ok(())
    }
    pub(super) fn validate_profile_input(&self, action: &str, text: &str) -> Result<()> {
        let except = if action == "save-rename" {
            self.manager.focus.as_str()
        } else {
            ""
        };
        profiles::check_name(&self.manager.list, except, text).map(|_| ())
    }

    pub(super) fn save_action(&mut self, ui: &Fox, k: &str, arg: &str, picked: bool) -> Result<()> {
        if !picked && matches!(k, "save-new" | "save-rename" | "save-import") {
            ui.set_status("".into());
        }
        if k == "save-import" && !picked {
            return self.offer_saves(ui, false);
        }
        if k == "save-source" && picked {
            if arg == "browse" {
                return self.browse_import(ui);
            }
            let found = self
                .manager
                .found
                .get(arg.parse::<usize>()?)
                .context("Refresh the list of saves.")?;
            return self.name_import(ui, found.path.clone());
        }
        if k == "collection" {
            self.manager.focus.clear();
            self.nav(ui, 6, 0);
            return Ok(());
        }
        if k == "save-commit" {
            let task = self
                .manager
                .pending
                .take()
                .context("Choose a save folder first.")?;
            self.dismiss_review(ui);
            let (base, home, cfg) = (self.base.clone(), self.home.clone(), self.cfg.clone());
            self.save_job(ui, move || {
                idle(&cfg)?;
                task.execute(&base, &home, &cfg)
            });
            return Ok(());
        }
        if k == "save-select" {
            ensure!(
                self.manager.list.iter().any(|p| p.id == arg),
                "Refresh the profile list."
            );
            self.manager.focus = arg.into();
            ui.set_history_view(false);
            ui.set_status("".into());
            return self.refresh_saves(ui, true);
        }
        if k == "save-refresh" {
            self.refresh_saves(ui, true)?;
            ui.set_status("Profile list refreshed.".into());
            return Ok(());
        }
        let active = self
            .manager
            .list
            .iter()
            .find(|p| p.home == self.home)
            .cloned()
            .context("Refresh the profile list.")?;
        let p = if matches!(k, "backup" | "saves" | "save-import") {
            active
        } else {
            self.focused()?
        };
        p.check(&self.base)?;
        match k {
            "save-use" => self.switch(ui, &p)?,
            "saves" | "save-open" => folder(&profiles::tree(&p.data))?,
            "backup" | "save-backup" => {
                let base = self.base.clone();
                let cfg = self.cfg.clone();
                self.save_job(ui, move || {
                    idle(&cfg)?;
                    p.check(&base)?;
                    save_import::backup_custom(&p.data)?;
                    Ok((p.id, format!("Verified a backup of {}.", p.name)))
                });
            }
            "save-new" | "save-rename" if !picked => {
                let (title, note, value) = match k {
                    "save-new" => (
                        "New profile",
                        "Start with empty story slots and a copy of your current launcher settings and controls. Mods remain shared.",
                        "",
                    ),
                    _ => (
                        "Rename profile",
                        "This changes the name in Fox. Your files stay in the same folder.",
                        p.name.as_str(),
                    ),
                };
                self.modal(ui, Row::new(k, title, note, value, "edit"));
                ui.set_entry(value.into());
            }
            "save-new" | "save-rename" | "save-import" => {
                let name = profiles::check_name(
                    &self.manager.list,
                    if k == "save-rename" { &p.id } else { "" },
                    arg,
                )?;
                if k == "save-import" {
                    let path = self
                        .manager
                        .source
                        .take()
                        .context("Choose the save folder again.")?;
                    self.review_files(ui, p, path, Some(name.to_owned()))?;
                } else {
                    idle(&self.cfg)?;
                    if k == "save-new" {
                        self.manager.focus = profiles::create(&self.base, &self.cfg, name, None)?;
                        ui.set_history_view(false);
                        ui.set_status(
                            format!("Created {name}. Choose Use profile to switch.").into(),
                        );
                    } else {
                        profiles::rename(&self.base, &p, name)?;
                        ui.set_status("Profile renamed.".into());
                    }
                    self.refresh_saves(ui, true)?;
                }
            }
            "save-browse" => {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Choose a Fox backup or saves folder")
                    .pick_folder()
                {
                    self.review_files(ui, p, profiles::source(&folder)?, None)?;
                }
            }
            "save-restore" | "save-location" => {
                let file = self
                    .manager
                    .history
                    .get(arg.parse::<usize>()?)
                    .context("Refresh the backup list.")?;
                ensure!(
                    p.backups().contains(file),
                    "This backup changed. Refresh the list."
                );
                if k == "save-location" {
                    folder(&file.path)?;
                } else {
                    self.review_files(ui, p, file.path.clone(), None)?;
                }
            }
            _ => anyhow::bail!("Unknown save action."),
        }
        Ok(())
    }
}
