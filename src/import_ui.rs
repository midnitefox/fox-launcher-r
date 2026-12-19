use super::*;
use mods::install::{Package, Plan, Receipt, Target};

#[derive(Default)]
pub struct Imports {
    pending: Option<Package>,
    plan: Option<Plan>,
    pub undo: Option<Receipt>,
    pub home: PathBuf,
    pub rows: Vec<Row>,
}

fn help(cfg: &Config) -> String {
    let data = mods::list(cfg);
    let mut options = vec!["Native mods  ·  DLL or ASI".to_string()];
    if let Some(v) = data.vise.as_ref().filter(|v| v.can_toggle) {
        options.push(format!(
            "VISE plugins  ·  ASI{}",
            if v.enabled { "" } else { "  ·  VISE off" }
        ));
        if v.plugins
            .iter()
            .any(|m| m.name.eq_ignore_ascii_case("vise-luau.asi") && !m.conflict)
        {
            options.push(format!(
                "VISE scripts  ·  Luau{}",
                if mods::install::luau_active(v) {
                    ""
                } else {
                    "  ·  Luau plugin off"
                }
            ));
        }
    }
    if mods::install::hook_installed(&data) {
        options.push("ScriptHook VI plugins  ·  ASI".into());
    }
    format!(
        "Choose one ZIP or select loose files together. Include any matching INI or JSON settings.\n\nDetected destinations\n{}\n\nUse the loader specified by the mod author. Install missing loaders and complex folder packs separately, then select Refresh.",
        options.join("\n")
    )
}

pub(super) fn sheet(ui: &Fox, title: &str, body: &str, notice: &str, action: &str, key: &str) {
    ui.set_review_body(body.into());
    ui.set_review_note(notice.into());
    ui.set_review_button(action.into());
    ui.set_review_key(key.into());
    ui.set_review_title(title.into());
}

impl State {
    pub(super) fn mod_context(&self) -> Result<()> {
        idle(&self.cfg)?;
        let disk = read_cfg(&self.home)?;
        ensure!(
            disk.paths.larp_exe == self.cfg.paths.larp_exe
                && disk.paths.mods_dir == self.cfg.paths.mods_dir
                && disk.launch.disable_native_mods == self.cfg.launch.disable_native_mods,
            "Mod settings changed. Reopen Fox before continuing."
        );
        dir(&self.cfg)?;
        Ok(())
    }
    pub(super) fn dismiss_review(&mut self, ui: &Fox) {
        self.clear_transfer();
        self.imports.plan = None;
        self.imports.pending = None;
        ui.set_review_title("".into());
        ui.set_review_key("".into());
    }
    pub(super) fn mod_error(&mut self, ui: &Fox, e: anyhow::Error) {
        self.dismiss_review(ui);
        ui.set_dialog("".into());
        ui.set_status("".into());
        sheet(ui, "Check mod setup", &format!("{e:#}"), "", "", "")
    }
    pub(super) fn select_package(&mut self, ui: &Fox, p: Package) -> Result<()> {
        if let Some(t) = p.target {
            return self.preview(ui, p, t);
        }
        self.imports.pending = Some(p);
        let data = mods::list(&self.cfg);
        let mut choices = vec![("native".into(), "Native ASI  ·  mods".into())];
        if data.vise.is_some() {
            choices.push(("plugin".into(), "VISE  ·  plugins".into()))
        }
        if mods::install::hook_installed(&data) {
            choices.push(("hook".into(), "ScriptHook VI  ·  shvi/plugins".into()))
        }
        self.modal(ui,Row::pick("import-mod:route","Which loader does this ASI use?",
            "Check the author’s instructions. Only detected destinations are listed. If your loader is missing, cancel and set it up first.","",choices));
        Ok(())
    }
    fn preview(&mut self, ui: &Fox, p: Package, t: Target) -> Result<()> {
        self.mod_context()?;
        let plan = Plan::prepare(&self.cfg, p, t)?;
        sheet(
            ui,
            "Review installation",
            &plan.review(),
            "Mods can run code on your PC. Only install files you trust. Fox cannot verify safety or compatibility. Enable the mod after installation.",
            "Install disabled",
            "import-mod:apply",
        );
        self.imports.plan = Some(plan);
        Ok(())
    }
    pub(super) fn import_action(
        &mut self,
        ui: &Fox,
        key: &str,
        arg: &str,
        picked: bool,
    ) -> Result<()> {
        ensure!(ui.get_page() == 3, "Open Mods first.");
        self.mod_context()?;
        match key {
            "start" => {
                self.dismiss_review(ui);
                sheet(
                    ui,
                    "Install a mod",
                    &help(&self.cfg),
                    "Up to 64 entries and 64 MiB unpacked. You’ll review the files before Fox copies them.",
                    "Choose files…",
                    "import-mod:pick",
                );
            }
            "pick" => {
                ensure!(!self.testing, "No file picker during verification.");
                self.dismiss_review(ui);
                if let Some(paths) = rfd::FileDialog::new()
                    .set_title("Choose one ZIP or loose mod files")
                    .add_filter("Mod files", &["zip", "dll", "asi", "luau", "ini", "json"])
                    .pick_files()
                {
                    self.worker = true;
                    ui.set_busy(true);
                    ui.set_status("Reading mod files…".into());
                    let tx = self.tx.clone();
                    thread::spawn(move || {
                        let _ = tx.0.send(Event::ModRead(Package::read(&paths)));
                    });
                }
            }
            "route" if picked => {
                let target = match arg {
                    "native" => Target::Native,
                    "plugin" => Target::Plugin,
                    "hook" => Target::Hook,
                    _ => anyhow::bail!("Unknown loader"),
                };
                let p = self
                    .imports
                    .pending
                    .take()
                    .context("Choose your files again.")?;
                self.preview(ui, p, target)?;
            }
            "apply" => {
                ensure!(
                    ui.get_review_key() == "import-mod:apply",
                    "Review the files first."
                );
                let plan = self
                    .imports
                    .plan
                    .take()
                    .context("Choose the files again.")?;
                self.dismiss_review(ui);
                self.worker = true;
                ui.set_busy(true);
                ui.set_status("Installing mod files…".into());
                let tx = self.tx.clone();
                let cfg = self.cfg.clone();
                thread::spawn(move || {
                    let _ =
                        tx.0.send(Event::ModSaved(idle(&cfg).and_then(|_| plan.apply(&cfg))));
                });
            }
            "undo" | "remove" => {
                let receipt = self
                    .imports
                    .undo
                    .as_ref()
                    .filter(|_| self.imports.home == self.home)
                    .context("No recent installation for this collection.")?;
                if key == "undo" {
                    sheet(
                        ui,
                        "Undo last installation?",
                        &receipt.review(),
                        "Disable the new mods first. Fox moves unchanged files to Fox Mod Backups beside the engine. Edited files stop the operation.",
                        "Move to backup",
                        "import-mod:remove",
                    );
                } else {
                    ensure!(
                        ui.get_review_key() == "import-mod:remove",
                        "Review the files first."
                    );
                    let path = receipt.undo(&self.cfg)?;
                    self.imports.undo = None;
                    self.dismiss_review(ui);
                    self.nav(ui, 3, 0);
                    ui.set_status(format!("Moved to {}", path.display()).into())
                }
            }
            _ => anyhow::bail!("Choose the mod files again."),
        }
        Ok(())
    }
}
