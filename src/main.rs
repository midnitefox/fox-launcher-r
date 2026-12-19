#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(dead_code)]
use anyhow::{Context, Result, ensure};
use config::Config;
use events::{Channel, Event};
use model::{Row, clean, display};
use process::Kind;
use serde_json::{Value, json};
#[cfg(test)]
use slint::Model;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
    thread,
    time::Duration,
};

#[path = "../bridge/bindings.rs"]
mod bindings;
#[path = "../bridge/config.rs"]
mod config;
#[path = "../bridge/cpu.rs"]
mod cpu;
mod events;
mod frame;
#[path = "../bridge/hardware.rs"]
mod hardware;
mod import_ui;
mod model;
#[path = "../bridge/mods.rs"]
mod mods;
#[path = "../bridge/pcsetup.rs"]
mod pcsetup;
#[path = "../bridge/pictures.rs"]
mod pictures;
#[path = "../bridge/process.rs"]
mod process;
#[path = "../bridge/runtimes.rs"]
mod runtimes;
#[path = "../bridge/save_import.rs"]
mod save_import;
#[path = "../bridge/settings.rs"]
mod settings;
use settings::Values;
#[cfg(test)]
mod preview;
mod profiles;
mod save_ui;
mod setup;
slint::include_modules!();

fn array<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(v)).into()
}
fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    array(v.into_iter().map(Into::into).collect())
}
fn dir(cfg: &Config) -> Result<PathBuf> {
    process::runtime_dir(&cfg.paths.larp_exe)
}
fn explorer_path(p: &Path) -> Result<PathBuf> {
    ensure!(
        p.is_absolute() && p.is_dir(),
        "Folder unavailable: {}",
        p.display()
    );
    // Explorer interprets forward slashes as command switches.
    Ok(p.components().collect())
}
fn folder(p: &Path) -> Result<()> {
    ensure!(p.is_dir(), "Folder unavailable: {}", p.display());
    let exe = PathBuf::from(std::env::var_os("WINDIR").context("Windows path unavailable")?)
        .join("explorer.exe");
    process::command(exe).arg(explorer_path(p)?).spawn()?;
    Ok(())
}
fn idle(cfg: &Config) -> Result<()> {
    let selected = cfg
        .paths
        .larp_exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let list = process::command(
        PathBuf::from(std::env::var_os("SystemRoot").context("Windows unavailable")?)
            .join("System32/tasklist.exe"),
    )
    .args(["/nh", "/fo", "csv"])
    .output()?;
    ensure!(list.status.success(), "Unable to check game status");
    for l in String::from_utf8_lossy(&list.stdout).lines() {
        let exe = l
            .split(',')
            .next()
            .unwrap_or("")
            .trim_matches('"')
            .to_lowercase();
        ensure!(
            (selected.is_empty() || exe != selected)
                && !matches!(
                    exe.as_str(),
                    "fox-runtime.exe"
                        | "vodka.exe"
                        | "larp.exe"
                        | "game_scarlett_master.exe"
                        | "vodka-launcher.exe"
                ),
            "Close the current game first."
        )
    }
    Ok(())
}
fn read_cfg(home: &Path) -> Result<Config> {
    if !home.join("launcher-config.json").try_exists()? {
        let mut cfg = Config::initial(home);
        // The game's data directory contains title assets, not Fox profiles.
        if std::env::var_os("LARP_DATA_DIR").is_none_or(|v| v.is_empty()) {
            cfg.paths.data_dir = home.join("data");
        }
        if cfg.paths.bindings.as_os_str().is_empty() {
            cfg.paths.bindings = cfg.paths.data_dir.join("bindings.ini");
        }
        cfg.paths.larp_exe.clear();
        setup::resolve_runtime(&mut cfg, home);
        cfg.launch.fox_lighting = "original".into();
        return Ok(cfg);
    }
    let bytes =
        fs::read(home.join("launcher-config.json")).context("Launcher configuration missing")?;
    #[allow(unused_mut)]
    let mut cfg: Config =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
    cfg.launch.fox_lighting = "original".into();
    setup::resolve_runtime(&mut cfg, home);
    cfg.validate()?;
    Ok(cfg)
}
fn value(cfg: &Config, vals: &settings::Values, k: &str) -> String {
    match k {
        "console" => display(&cfg.launch.console),
        "resolution" => display(&cfg.launch.resolution).replace('x', "×"),
        _ => display(vals.get(k).map(String::as_str).unwrap_or("default")),
    }
}
fn logtail(path: &Path) -> VecDeque<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else {
        return VecDeque::new();
    };
    let _ = f.seek(SeekFrom::End(-65536));
    let mut bytes = vec![];
    let _ = f.take(65536).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes)
        .lines()
        .rev()
        .take(100)
        .map(clean)
        .collect()
}
fn extract(s: &str, key: &str) -> Option<f64> {
    s.split_once(key)?
        .1
        .split_whitespace()
        .next()?
        .trim_end_matches(',')
        .parse()
        .ok()
}

struct State {
    base: PathBuf,
    home: PathBuf,
    cfg: Config,
    vals: settings::Values,
    setup: Option<setup::Draft>,
    imports: import_ui::Imports,
    manager: save_ui::Manager,
    fields: Vec<Row>,
    current: Vec<Row>,
    libs: Vec<Row>,
    library_scan: u64,
    tx: Channel,
    run: process::Runner,
    worker: bool,
    checking: bool,
    logs: VecDeque<String>,
    prompt: String,
    options: Vec<(String, String)>,
    gpu: String,
    mem: f64,
    testing: bool,
    trim: Option<(Values, Values)>,
}
impl State {
    fn load(base: PathBuf, tx: Channel, testing: bool) -> Result<Self> {
        let main = read_cfg(&base)?;
        let profiles = profiles::inventory(&base, &main);
        let home = profiles::selected(&base, &profiles)
            .filter(|p| p.home.join("launcher-config.json").is_file() && p.check(&base).is_ok())
            .map(|p| p.home)
            .unwrap_or_else(|| base.clone());
        let cfg = read_cfg(&home)?;
        let vals = settings::load(&cfg.paths.data_dir)?;
        let hw = serde_json::to_value(hardware::detect())?;
        let mem = hw["vramBytes"].as_f64().unwrap_or_default() / 1073741824.;
        let gpu = format!(
            "{}  ·  {:.1} GiB",
            hw["gpu"]
                .as_str()
                .unwrap_or("GPU")
                .replace("NVIDIA GeForce ", ""),
            mem
        );
        let logs = logtail(&base.join("logs/launcher.log"));
        Ok(Self {
            base,
            home,
            cfg,
            vals,
            setup: None,
            imports: Default::default(),
            manager: Default::default(),
            fields: vec![],
            current: vec![],
            libs: vec![],
            library_scan: 0,
            tx,
            run: process::Runner::default(),
            worker: false,
            checking: false,
            logs,
            prompt: String::new(),
            options: vec![],
            gpu: if mem > 0.0 {
                gpu
            } else {
                "GPU memory unavailable".into()
            },
            mem,
            testing,
            trim: None,
        })
    }
    fn reload(&mut self, ui: &Fox) -> Result<()> {
        self.cfg = read_cfg(&self.home)?;
        self.setup_status(ui);
        self.vals = settings::load(&self.cfg.paths.data_dir)?;
        self.fields = model::fields(&self.cfg, &self.vals, &self.home);
        let summary: Vec<_> = ["console", "resolution", "display_mode", "frame_rate"]
            .iter()
            .map(|k| value(&self.cfg, &self.vals, k))
            .collect();
        self.refresh_saves(ui, true)?;
        ui.set_summary(strings(summary));
        let mut quick = vec![];
        for (k, l) in [
            ("upscaler", "Upscaler"),
            ("upscaler_mode", "Upscaler mode"),
            ("frame_generation", "Frame generation"),
            ("frame_generator", "Frame generator"),
        ] {
            let mut row = self
                .fields
                .iter()
                .find(|x| x.id == k)
                .context("Incomplete picture settings")?
                .clone();
            row.name = l.into();
            if k == "upscaler_mode"
                && row.value == "Native / DLAA"
                && self.vals.get("upscaler").map(String::as_str) != Some("dlss")
            {
                row.value = "Native".into()
            }
            quick.push(row.item());
        }
        ui.set_quick(array(quick));
        ui.set_folder(self.cfg.paths.game_dir.display().to_string().into());
        ui.set_gpu(self.gpu.as_str().into());
        self.view(ui);
        Ok(())
    }
    fn estimate(&self) -> f64 {
        let cost = if self.cfg.launch.console == "series-x" {
            5.7
        } else {
            5.4
        };
        let pixels = self
            .cfg
            .launch
            .resolution
            .split_once('x')
            .and_then(|(x, y)| Some(x.parse::<f64>().ok()? * y.parse::<f64>().ok()?))
            .unwrap_or(0.);
        let extra = if pixels <= 3686400. {
            (pixels - 2073600.).max(0.) * 0.5 / 1612800.
        } else {
            0.5 + (pixels - 3686400.) * 0.6 / 4608000.
        };
        let val = |k: &str| self.vals.get(k).map(String::as_str).unwrap_or("");
        let estimate = cost
            + extra
            + match val("frame_generation") {
                "2x" => 0.45,
                "3x" => 0.60,
                "4x" => 0.75,
                _ => 0.,
            }
            + if val("ray_reconstruction") == "on" {
                0.9
            } else {
                0.
            }
            + if val("frame_warp") == "on" { 0.25 } else { 0. }
            + match val("upscaler_mode") {
                "native" => 0.45,
                "quality" => 0.15,
                "ultra quality" => 0.3,
                _ => 0.,
            };
        estimate
    }
    fn view(&mut self, ui: &Fox) {
        let page = ui.get_page();
        let section = ui.get_section();
        let term = ui.get_search().trim().to_lowercase();
        self.current = match page {
            1 => vec![Row::info(
                "PC Setup",
                "Checking local hardware and game files…",
                "",
            )],
            2 => {
                let mut r: Vec<_> = self
                    .fields
                    .iter()
                    .filter(|x| {
                        if term.is_empty() {
                            x.group == section
                        } else {
                            x.kind != "heading"
                                && format!("{} {} {}", x.id, x.name, x.note)
                                    .to_lowercase()
                                    .contains(&term)
                        }
                    })
                    .cloned()
                    .collect();
                if !term.is_empty() {
                    r.sort_by_key(|x| !x.name.to_lowercase().contains(&term));
                }
                if section == 0 && term.is_empty() && self.mem > 0.0 {
                    let estimate = self.estimate();
                    let limit = self.mem * 0.88;
                    if self.trim.as_ref().is_some_and(|(sig, _)| sig == &self.vals) {
                        r.insert(
                            0,
                            Row::button(
                                "undo-trim",
                                "Memory adjustments",
                                "Return to the previous graphics choices.",
                                "Undo trim",
                            ),
                        );
                    } else if estimate >= limit && limit > 0. {
                        if let Some((_, _, note)) = model::trim(&self.vals, estimate, limit) {
                            r.insert(
                                0,
                                Row::button("trim", "Suggested changes", &note, "Trim to fit"),
                            );
                        }
                    }
                    r.insert(
                        0,
                        Row::info(
                            "Estimated VRAM",
                            if estimate >= limit {
                                "Above the estimated budget. Review upscaling and frame generation."
                            } else {
                                "Within the estimated graphics memory budget."
                            },
                            &format!("{estimate:.2} / {limit:.2} GiB"),
                        ),
                    );
                }
                if r.is_empty() {
                    r.push(Row::info(
                        "No matching settings",
                        "Try a different search.",
                        "",
                    ))
                }
                if term.is_empty() {
                    model::categorized(r)
                } else {
                    r
                }
            }
            3 => {
                self.imports.rows = model::mod_rows(&self.cfg, &self.base);
                let receipt = self
                    .imports
                    .undo
                    .as_ref()
                    .filter(|r| self.imports.home == self.home && r.matches_engine(&self.cfg));
                ui.set_mod_ready(self.imports.rows.iter().any(|r| r.id == "open:default"));
                ui.set_can_undo(receipt.is_some());
                if let Some(r) = receipt {
                    model::show_recent(&mut self.imports.rows, r);
                }
                model::filter_mods(&self.imports.rows, &term)
            }
            4 => self.libs.clone(),
            5 => {
                self.show_log(ui);
                vec![]
            }
            _ => vec![],
        };
        self.show_rows(ui);
    }
    fn show_rows(&self, ui: &Fox) {
        ui.set_rows(array(self.current.iter().map(Row::item).collect()))
    }
    fn show_log(&self, ui: &Fox) {
        ui.set_log(
            self.logs
                .iter()
                .take(100)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
                .into(),
        )
    }
    fn refresh_libs(&mut self, ui: &Fox) {
        self.library_scan = self.library_scan.wrapping_add(1);
        let scan = self.library_scan;
        self.libs = vec![Row::info(
            "Checking files",
            "Comparing local files with expected hashes…",
            "",
        )];
        ui.set_runtime("Checking libraries…".into());
        if ui.get_page() == 4 {
            self.view(ui);
        }
        let tx = self.tx.clone();
        let exe = self.cfg.paths.larp_exe.clone();
        thread::spawn(move || {
            if !exe.is_file() {
                let _ = tx.0.send(Event::Libraries(
                    scan,
                    "Runtime unavailable".into(),
                    vec![Row::info(
                        "Runtime unavailable",
                        "Keep the Runtime folder beside Fox Launcher R, then check again.",
                        "",
                    )],
                ));
            } else if let Some(p) = exe.parent() {
                let (label, items) = model::libraries(p);
                let _ = tx.0.send(Event::Libraries(scan, label, items));
            }
        });
    }
    fn nav(&mut self, ui: &Fox, page: i32, section: i32) {
        if page == 6 {
            if ui.get_page() != 6 {
                self.manager.focus.clear();
                ui.set_history_view(false);
                ui.set_status("".into());
            }
            ui.set_page(page);
            if let Err(e) = self.refresh_saves(ui, true) {
                self.alert(ui, e);
            }
        } else {
            ui.set_page(page);
        }
        ui.set_section(section);
        ui.set_search("".into());
        ui.set_dialog("".into());
        self.view(ui);
        if page == 1 && !self.checking && !self.testing {
            self.checking = true;
            let tx = self.tx.clone();
            let c = self.cfg.clone();
            let v = self.vals.clone();
            thread::spawn(move || {
                let rows = match dir(&c) {
                    Ok(root) => model::setup(&c, &root, &v),
                    Err(_) => vec![Row::info(
                        "Fox runtime",
                        "Keep the Runtime folder beside Fox Launcher R, then check again.",
                        "Missing",
                    )],
                };
                let _ = tx.0.send(Event::List(rows));
            });
        }
        if page == 4 && !self.testing {
            self.refresh_libs(ui)
        }
    }
    fn modal(&mut self, ui: &Fox, row: Row) {
        ui.set_entry_error("".into());
        ui.set_submit_label("Save".into());
        self.prompt = row.id;
        self.options = row.opts;
        ui.set_help(row.note.into());
        ui.set_editing(row.kind == "edit");
        ui.set_cancel_only(row.kind == "info");
        ui.set_entry(if row.value == "Default" {
            "".into()
        } else {
            row.value.as_str().into()
        });
        ui.set_selected(row.value.into());
        ui.set_choices(strings(self.options.iter().map(|x| x.1.clone()).collect()));
        ui.set_dialog(row.name.into());
    }
    fn confirm(&mut self, ui: &Fox, k: &str, title: &str, msg: &str, button: &str) {
        self.modal(
            ui,
            Row::pick(k, title, msg, "", vec![("confirm".into(), button.into())]),
        )
    }
    fn alert(&mut self, ui: &Fox, e: anyhow::Error) {
        let msg = clean(&format!("{e:#}"));
        ui.set_status(msg.as_str().into());
        self.modal(ui, Row::info("Fox Launcher R", &msg, ""))
    }
    fn working(&mut self, ui: &Fox, job: impl FnOnce() -> Result<String> + Send + 'static) {
        self.worker = true;
        ui.set_busy(true);
        ui.set_status("Working…".into());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = job().unwrap_or_else(|e| format!("Failed: {e:#}"));
            let _ = tx.0.send(Event::Finish(result));
        });
    }
    fn change(&mut self, ui: &Fox, key: &str, raw: &str) -> Result<()> {
        let mut cfg = self.cfg.clone();
        if key.starts_with("key:") || key.starts_with("bind:") {
            let path = &cfg.paths.bindings;
            let mut b = bindings::load(path)?.bindings;
            if let Some(k) = key.strip_prefix("key:") {
                b.keys.insert(
                    k.to_string(),
                    raw.split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect(),
                );
            } else {
                let k = &key[5..];
                let mut v = serde_json::to_value(b)?;
                v[k] = if let Some(b) = v[k].as_bool() {
                    json!(!b)
                } else if v[k].is_number() {
                    json!(raw.parse::<f32>()?)
                } else {
                    json!(raw)
                };
                b = serde_json::from_value(v)?;
            }
            bindings::save(path, b)?;
        } else if key != "resolution" && settings::SETTINGS.iter().any(|d| d.key == key) {
            settings::save(
                &cfg.paths.data_dir,
                &Values::from([(key.into(), raw.into())]),
            )?;
        } else {
            let mut l = serde_json::to_value(&cfg.launch)?;
            ensure!(l.get(key).is_some(), "Unknown option");
            l[key] = if let Some(b) = l[key].as_bool() {
                json!(!b)
            } else if raw.is_empty() {
                Value::Null
            } else if key == "mipBias" {
                json!(raw.parse::<f32>()?)
            } else if matches!(
                key,
                "subrenderWorkers"
                    | "cardBudget"
                    | "streamBudget"
                    | "keptMipsMb"
                    | "dstorageCacheGb"
            ) {
                json!(raw.parse::<u64>()?)
            } else {
                json!(raw)
            };
            cfg.launch = serde_json::from_value(l)?;
            cfg.save(&self.home)?;
        }
        self.reload(ui)?;
        ui.set_status("Saved · Changes apply on the next launch".into());
        Ok(())
    }
    fn action(&mut self, ui: &Fox, k: &str, arg: &str) -> Result<()> {
        if k == "dismiss-review" {
            self.dismiss_review(ui);
            return Ok(());
        }
        if k == "min" {
            ui.window().set_minimized(true);
            return Ok(());
        }
        if k == "max" {
            ui.window().set_maximized(!ui.window().is_maximized());
            return Ok(());
        }
        if k == "close" {
            ensure!(
                !ui.get_busy(),
                "Keep the launcher open while a game or operation is active."
            );
            slint::quit_event_loop()?;
            return Ok(());
        }
        if !ui.get_review_title().is_empty() && ui.get_review_key() != k {
            return Ok(());
        }
        if self.setup.is_some() {
            if k.starts_with("setup-") {
                if let Err(e) = self.setup_action(ui, k) {
                    ui.set_setup_error(format!("{e:#}").into());
                }
            }
            return Ok(());
        }
        if k == "get-agility" && !ui.get_busy() {
            return self.get_agility(ui, false);
        }
        if k == "setup-recheck" {
            self.reload(ui)?;
            if ui.get_needs_runtime() {
                self.nav(ui, 4, 0);
            }
            if ui.get_launchable() {
                ui.set_status("Found the game files and runtime.".into());
            }
            return Ok(());
        }
        if k == "logs" {
            return folder(&self.base.join("logs"));
        }
        if k == "refresh" {
            self.nav(ui, ui.get_page(), ui.get_section());
            return Ok(());
        }
        if k == "prepare" && ui.get_preparing() {
            return self.run.stop();
        }
        ensure!(
            !ui.get_busy() && !self.run.busy() && !self.worker,
            "Wait for the current session to finish."
        );
        if k == "enter"
            && matches!(
                self.prompt.as_str(),
                "save-new" | "save-rename" | "save-import"
            )
            && let Err(e) = self.validate_profile_input(&self.prompt, arg)
        {
            ui.set_entry_error(e.to_string().into());
            return Ok(());
        }
        let picked = k == "choose" || k == "enter";
        let selection;
        let (k, arg) = if picked {
            selection = (
                self.prompt.clone(),
                if k == "enter" {
                    arg.to_string()
                } else {
                    self.options
                        .get(arg.parse::<usize>()?)
                        .context("Select an option")?
                        .0
                        .clone()
                },
            );
            ui.set_dialog("".into());
            (selection.0.as_str(), selection.1.as_str())
        } else {
            (k, arg)
        };
        if matches!(k, "setup-open" | "gameDir" | "gameExe") {
            self.begin_setup(ui);
            return Ok(());
        }
        if matches!(k, "play" | "prepare") {
            self.setup_status(ui);
            if !ui.get_configured() {
                self.begin_setup(ui);
                return Ok(());
            }
            if !ui.get_launchable() {
                self.nav(ui, 4, 0);
                return Ok(());
            }
        }
        if k.starts_with("save-") || matches!(k, "saves" | "backup" | "collection") {
            return self.save_action(ui, k, arg, picked);
        }
        if k.starts_with("import-mod:") {
            return self.import_action(ui, &k[11..], arg, picked);
        }
        let cfg = self.cfg.clone();
        let home = self.home.clone();
        let root =
            if matches!(k, "play" | "prepare") || k.starts_with("fix:") || k.starts_with("lib:") {
                dir(&cfg)?
            } else {
                PathBuf::new()
            };
        let data = &cfg.paths.data_dir;
        if matches!(k, "play" | "prepare") {
            ensure!(!self.testing, "Testing mode never starts a game");
            idle(&cfg)?;
            let kind = if k == "play" {
                Kind::Play
            } else {
                Kind::Shaders
            };
            ensure!(
                read_cfg(&home)? == cfg,
                "Profile settings changed. Reopen the launcher."
            );
            let current = profiles::inventory(&self.base, &read_cfg(&self.base)?);
            let selected = current
                .iter()
                .find(|p| p.home == home)
                .context("The active profile is missing. Reopen Fox to choose another.")?;
            selected.check(&self.base)?;
            ensure!(
                home == self.base || (home.join("launcher-config.json").is_file() && data.is_dir()),
                "The active profile is missing its configuration or data."
            );
            self.run
                .start(self.tx.clone(), &self.base, cfg, kind, Values::new())?;
            ui.set_busy(true);
            ui.set_preparing(kind == Kind::Shaders);
            ui.set_status("Starting…".into());
            return Ok(());
        }
        if k == "keys" {
            let guide = fs::read_to_string(self.base.join("VISE Controls.txt"))?;
            let text = guide
                .lines()
                .filter(|l| {
                    l.trim_start()
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_digit())
                })
                .map(str::trim)
                .collect::<Vec<_>>()
                .join("\n");
            ensure!(!text.is_empty(), "No shortcut reference available");
            self.modal(ui, Row::info("Shortcut reference", &text, ""));
            return Ok(());
        }
        if let Some(name) = k.strip_prefix("open:") {
            return folder(&mods::open_target(&cfg, name)?);
        }
        if matches!(
            k,
            "cacheDir" | "shaderReplace" | "modsDir" | "bindings" | "mfgUnlocker"
        ) {
            if matches!(k, "modsDir" | "shaderReplace" | "mfgUnlocker") && !picked {
                self.modal(
                    ui,
                    Row::pick(
                        k,
                        "Change optional path",
                        "Choose only files and folders you trust.",
                        "",
                        vec![
                            ("browse".into(), "Browse".into()),
                            ("clear".into(), "Clear override".into()),
                        ],
                    ),
                );
                return Ok(());
            }
            let dialog = rfd::FileDialog::new();
            let file = if arg == "clear" {
                Some(PathBuf::new())
            } else if k == "bindings" {
                dialog.add_filter("Bindings", &["ini"]).pick_file()
            } else if k == "mfgUnlocker" {
                dialog.add_filter("DLL", &["dll"]).pick_file()
            } else {
                dialog.pick_folder()
            };
            if let Some(p) = file {
                let mut cfg = cfg;
                match k {
                    "cacheDir" => cfg.paths.cache_dir = config::writable_dir(&p)?,
                    "shaderReplace" => cfg.paths.shader_replace = p,
                    "bindings" => {
                        bindings::load(&p)?;
                        cfg.paths.bindings = p
                    }
                    "modsDir" => {
                        cfg.paths.mods_dir = if p.as_os_str().is_empty() {
                            p
                        } else {
                            mods::validate_extra_dir(&cfg, &p)?
                        }
                    }
                    _ => cfg.launch.mfg_unlocker = p,
                }
                profiles::record_paths(&self.base, &home, &cfg)?;
                cfg.save(&home)?;
                self.reload(ui)?;
                ui.set_status("Path saved".into());
            }
            return Ok(());
        }
        if k == "newpic" && !picked {
            let mut row = Row::button(k, "Save picture preset", "Enter a unique preset name.", "");
            row.kind = "edit".into();
            self.modal(ui, row);
            return Ok(());
        }
        if k == "importpic"
            || k == "newpic"
            || k.starts_with("delpic:")
            || (k.starts_with("pic:") && picked)
        {
            let (action, name) = if k == "importpic" {
                let Some(p) = rfd::FileDialog::new()
                    .add_filter("Fox picture", &["json"])
                    .pick_file()
                else {
                    return Ok(());
                };
                ensure!(p.metadata()?.len() <= 262144, "File too large");
                ("import", fs::read_to_string(p)?)
            } else if k == "newpic" {
                ("save", arg.into())
            } else if let Some(n) = k.strip_prefix("delpic:") {
                ("remove", n.into())
            } else {
                let n = &k[4..];
                if arg == "Remove" {
                    self.confirm(
                        ui,
                        &format!("delpic:{n}"),
                        "Remove picture preset?",
                        n,
                        "Remove",
                    );
                    return Ok(());
                }
                (
                    if arg == "Apply" { "apply" } else { "export" },
                    n.to_string(),
                )
            };
            pictures::edit(&home, action, &name)?;
            if action == "export" {
                folder(&pictures::exports(&home))?;
            }
            self.reload(ui)?;
            ui.set_status(
                if action == "import" {
                    "Preset imported · Choose Apply to use it"
                } else {
                    "Picture presets updated"
                }
                .into(),
            );
            return Ok(());
        }
        if k == "trim" || k == "undo-trim" {
            if k == "undo-trim" {
                let (signature, old) = self.trim.as_ref().context("Nothing to undo")?;
                ensure!(
                    settings::load(data)? == *signature,
                    "Settings changed. Refresh before editing."
                );
                settings::save(data, old)?;
                self.trim = None;
            } else {
                let row = self
                    .current
                    .iter()
                    .find(|r| r.id == "trim")
                    .cloned()
                    .context("Refresh graphics settings")?;
                if !picked {
                    self.confirm(ui, "trim", "Apply memory adjustments?", &row.note, "Apply");
                    return Ok(());
                }
                let values = settings::load(data)?;
                ensure!(
                    values == self.vals,
                    "Settings changed. Refresh before editing."
                );
                let (delta, old, _) = model::trim(&values, self.estimate(), self.mem * 0.88)
                    .context("No suitable adjustment")?;
                let after = settings::save(data, &delta)?;
                self.trim = Some((after, old));
            }
            self.reload(ui)?;
            ui.set_status("Graphics updated".into());
            return Ok(());
        }
        if k == "reset" {
            if !picked {
                self.confirm(ui,"reset","Reset this tab?","Restores defaults for this tab. Paths, mods, saves and named presets stay in place.","Reset");
                return Ok(());
            }
            idle(&cfg)?;
            let mut modified = cfg.clone();
            let mut launch = serde_json::to_value(&cfg.launch)?;
            let defaults = serde_json::to_value(config::LaunchOptions::default())?;
            let mut edits = Values::new();
            for row in self.fields.iter().filter(|f| f.group == ui.get_section()) {
                if defaults.get(&row.id).is_some() && !matches!(row.id.as_str(), "mfgUnlocker") {
                    launch[&row.id] = defaults[&row.id].clone();
                } else if settings::SETTINGS
                    .iter()
                    .any(|s| s.key == row.id && !s.at_launch())
                {
                    edits.insert(row.id.clone(), "default".into());
                }
            }
            modified.launch = serde_json::from_value(launch)?;
            modified.validate()?;
            if ui.get_section() == 2 {
                bindings::reset(&cfg.paths.bindings)?;
            }
            modified.save(&home)?;
            if !edits.is_empty() {
                settings::save(data, &edits)?;
            }
            self.reload(ui)?;
            ui.set_status("Tab reset".into());
            return Ok(());
        }
        if let Some(id) = k.strip_prefix("fix:") {
            if id == "driver" {
                self.modal(ui,Row::info("NVIDIA driver","Use the Drivers tab in the NVIDIA app to update the driver, then refresh PC Setup.",""));
                return Ok(());
            }
            if id == "shaders" {
                return folder(
                    &pcsetup::resolve_shader_replace_dir(&cfg, &root)
                        .context("Missing shader folder")?,
                );
            }
            if !picked {
                self.confirm(ui,k,"Apply PC setup change?","This may change Windows or graphics driver settings and request administrator approval.","Apply");
                return Ok(());
            }
            idle(&cfg)?;
            if id == "preset" {
                let (console, texture) =
                    pcsetup::recommended_preset(self.mem).context("No preset available")?;
                let mut conf = cfg.clone();
                conf.launch.console = console.into();
                conf.save(&home)?;
                settings::save(
                    data,
                    &Values::from([("texture_detail".into(), texture.into())]),
                )?;
                self.reload(ui)?;
                self.nav(ui, 1, 0);
                return Ok(());
            }
            let id = id.to_owned();
            self.working(ui, move || pcsetup::apply(&id, &cfg, &root));
            return Ok(());
        }
        if let Some(id) = k.strip_prefix("lib:")
            && picked
        {
            idle(&cfg)?;
            let id = id.to_owned();
            let channel = self.tx.clone();
            let files = if arg == "Import local files" {
                let Some(files) = rfd::FileDialog::new().pick_files() else {
                    return Ok(());
                };
                Some(files)
            } else {
                None
            };
            self.working(ui, move || {
                if let Some(files) = files {
                    runtimes::import(&channel, &root, &id, &files)?
                } else {
                    runtimes::install(&channel, &root, Some(&id))?
                }
                Ok("Runtime installed".into())
            });
            return Ok(());
        }
        let row = self
            .current
            .iter()
            .chain(&self.fields)
            .find(|r| r.id == k)
            .cloned()
            .context("Refresh to update this option")?;
        if row.kind == "switch" && ui.get_page() == 3 {
            self.mod_context()?;
            let enable = row.value != "On";
            if k == "nativeMods" {
                let mut cfg = cfg;
                cfg.launch.disable_native_mods = !enable;
                cfg.save(&home)?;
            } else if k == "vise" {
                mods::set_vise_enabled(&cfg, enable)?
            } else if let Some(p) = k.strip_prefix("mod:") {
                mods::set_enabled(&cfg, Path::new(p), enable)?;
            } else if let Some((kind, n)) = k.split_once(':') {
                mods::set_vise_item_enabled(&cfg, kind, n, enable)?;
            }
            self.reload(ui)?;
            ui.set_status("Mods updated".into());
            return Ok(());
        }
        if !picked && arg.is_empty() && row.kind != "switch" {
            self.modal(ui, row);
            return Ok(());
        }
        let raw = if !picked && !arg.is_empty() {
            if arg == "Auto" {
                "default"
            } else {
                row.opts
                    .iter()
                    .find(|(_, l)| l == arg)
                    .map(|p| p.0.as_str())
                    .context("Unsupported setting")?
            }
        } else {
            arg
        };
        self.change(ui, k, raw)
    }
    fn receive(&mut self, ui: &Fox, rx: &mpsc::Receiver<Event>) {
        let mut log_changed = false;
        for event in rx.try_iter().take(2048) {
            match event {
                Event::Agility(initial, result) => {
                    self.worker = false;
                    ui.set_busy(false);
                    ui.set_progress(0.);
                    self.setup_status(ui);
                    self.refresh_libs(ui);
                    match result {
                        Ok(()) => {
                            ui.set_status("Direct3D 12 verified.".into());
                            if initial && let Err(e) = self.offer_saves(ui, true) {
                                self.alert(ui, e);
                            }
                        }
                        Err(e) => {
                            self.nav(ui, 4, 0);
                            self.alert(ui,e.context("Direct3D setup did not finish. Check your connection and choose Get Direct3D, or import the files under Runtimes."));
                        }
                    }
                }
                Event::ProgressFiles(result) => self.files_done(ui, result),
                Event::ModRead(result) => {
                    self.worker = false;
                    ui.set_busy(false);
                    ui.set_status("".into());
                    if let Err(e) = result.and_then(|p| self.select_package(ui, p)) {
                        self.mod_error(ui, e);
                    }
                }
                Event::ModSaved(result) => {
                    self.worker = false;
                    ui.set_busy(false);
                    match result {
                        Ok(receipt) => {
                            self.imports.undo = Some(receipt);
                            self.imports.home = self.home.clone();
                            self.nav(ui, 3, 0);
                            ui.set_status(
                                "Installed and off. Enable for the next launch, or undo before closing Fox.".into(),
                            );
                        }
                        Err(e) => self.mod_error(ui, e),
                    }
                }
                Event::State(text, busy, prog) => {
                    ui.set_busy(busy || self.worker);
                    ui.set_progress(if busy { prog } else { 0. });
                    ui.set_status(clean(&text).into());
                    if !busy {
                        ui.set_preparing(false);
                        if let Err(e) = self.reload(ui) {
                            self.alert(ui, e)
                        }
                    }
                }
                Event::Line(line) => {
                    if line.contains("card memory summary")
                        && let Some(mb) = extract(&line, "card_mb=")
                    {
                        ui.set_gpu(
                            format!("{}  ·  {:.1} GiB last reported", self.gpu, mb / 1024.).into(),
                        )
                    }
                    self.logs.push_front(clean(&line));
                    self.logs.truncate(120);
                    log_changed = true
                }
                Event::Minimize(yes) => ui.window().set_minimized(yes),
                Event::Finish(msg) => {
                    self.worker = false;
                    ui.set_busy(false);
                    ui.set_progress(0.);
                    ui.set_status(clean(&msg).into());
                    self.refresh_libs(ui);
                    if ui.get_page() == 1 {
                        self.nav(ui, 1, 0)
                    }
                }
                Event::List(rows) => {
                    self.checking = false;
                    if ui.get_page() == 1 {
                        self.current = rows;
                        self.show_rows(ui);
                    }
                }
                Event::Libraries(scan, label, rows) => {
                    if scan != self.library_scan {
                        continue;
                    }
                    self.setup_status(ui);
                    ui.set_runtime(label.into());
                    self.libs = rows;
                    if ui.get_page() == 4 {
                        self.view(ui)
                    }
                }
            }
        }
        self.poll_saves(ui);
        if log_changed && ui.get_page() == 5 {
            self.show_log(ui)
        }
    }
}

fn connect(ui: &Fox, state: Rc<RefCell<State>>) {
    let weak = ui.as_weak();
    let app = state.clone();
    ui.on_action(move |k, v| {
        let Some(ui) = weak.upgrade() else { return };
        let mut st = app.borrow_mut();
        if let Err(e) = st.action(&ui, &k, &v) {
            if ui.get_page() == 3 {
                st.mod_error(&ui, e)
            } else {
                st.alert(&ui, e)
            }
        }
    });
    let weak = ui.as_weak();
    let app = state.clone();
    ui.on_navigate(move |p, n| {
        if let Some(ui) = weak.upgrade() {
            let allow = ui.get_review_title().is_empty() && !app.borrow().worker;
            if allow && !ui.get_setting_up() {
                app.borrow_mut().nav(&ui, p, n)
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_filter(move |q| {
        if let Some(ui) = weak.upgrade() {
            let mut s = state.borrow_mut();
            if ui.get_page() == 3 {
                s.current = model::filter_mods(&s.imports.rows, &q.trim().to_lowercase());
                s.show_rows(&ui);
            } else {
                s.view(&ui)
            }
        }
    });
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade()
            && ui.get_busy()
        {
            ui.set_status("Keep Fox open while a game or operation is active.".into());
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });
}

#[test]
fn first_run_needs_no_private_profile() {
    let home = tempfile::tempdir().unwrap();
    let cfg = read_cfg(home.path()).unwrap();
    cfg.validate().unwrap();
    assert!(!home.path().join("launcher-config.json").exists());
    assert!(
        model::fields(&cfg, &Values::new(), home.path())
            .iter()
            .any(|x| x.id == "gameExe")
    );
}
fn start() -> Result<()> {
    let base = std::env::current_exe()?
        .parent()
        .context("No installation folder")?
        .to_path_buf();
    // Windows releases this advisory lock even when the app is interrupted.
    let _session = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.join("fox-session.lock"))?;
    _session
        .try_lock()
        .context("Fox Launcher R is already open")?;
    let (tx, rx) = mpsc::channel();
    let mut state = State::load(base.clone(), Channel(tx), false)?;
    let ui = Fox::new()?;
    state.reload(&ui)?;
    if state.base.join("collection.txt").is_file()
        && state.base == state.home
        && !fs::read_to_string(base.join("collection.txt"))
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("main")
    {
        state.modal(&ui,Row::info("Previous profile unavailable","Fox opened the primary profile. Check Saves before you play. Your previous selection could not be verified.",""));
    }
    if !ui.get_configured() {
        state.begin_setup(&ui);
    }
    ui.set_runtime("Checking libraries…".into());
    state.refresh_libs(&ui);
    let state = Rc::new(RefCell::new(state));
    connect(&ui, state.clone());
    let memory = base.join("launcher-window.json");
    let mut pos = None;
    let mut maximize = false;
    if state.borrow().cfg.launch.remember_window_state
        && let Ok(bytes) = fs::read(&memory)
        && let Ok(v) = serde_json::from_slice::<Value>(&bytes)
        && v["layout"] == 2
    {
        let width = v["width"].as_u64().unwrap_or(1024).clamp(850, 3840) as u32;
        let height = v["height"].as_u64().unwrap_or(640).clamp(604, 2160) as u32;
        ui.window()
            .set_size(slint::PhysicalSize::new(width, height));
        if let (Some(x), Some(y)) = (v["x"].as_i64(), v["y"].as_i64()) {
            pos = Some((x as i32, y as i32))
        }
        if v["maximized"] == true {
            maximize = true;
        }
    }
    ui.show()?;
    let normal = Rc::new(RefCell::new(None));
    let mut art = frame::Artwork::new(&ui);
    let mut waiting = 8;
    let last = normal.clone();
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let st = state.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(125),
        move || {
            if let Some(ui) = weak.upgrade() {
                if waiting > 0 {
                    // Winit creates the native window on the first event loop iteration.
                    if let Err(e) = frame::attach(ui.window()) {
                        waiting -= 1;
                        if waiting > 0 {
                            return;
                        }
                        ui.set_status(e.to_string().into());
                    }
                    waiting = 0;
                    if let Some((x, y)) = pos {
                        use windows::Win32::Graphics::Gdi::{
                            MONITOR_DEFAULTTONULL, MonitorFromPoint,
                        };
                        let p = windows::Win32::Foundation::POINT {
                            x: x.saturating_add(50),
                            y: y.saturating_add(22),
                        };
                        if !unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONULL) }.is_invalid() {
                            ui.window().set_position(slint::PhysicalPosition::new(x, y))
                        }
                    }

                    *last.borrow_mut() = Some((ui.window().position(), ui.window().size()));
                    if maximize {
                        ui.window().set_maximized(true);
                    }
                }
                if !ui.window().is_maximized() && !ui.window().is_minimized() {
                    let sz = ui.window().size();
                    let p = ui.window().position();
                    if sz.width >= 850 && sz.height >= 604 && p.x > -30000 {
                        *last.borrow_mut() = Some((p, sz));
                    }
                }
                art.refresh(&ui);
                st.borrow_mut().receive(&ui, &rx)
            }
        },
    );
    slint::run_event_loop()?;
    if state.borrow().cfg.launch.remember_window_state && !ui.window().is_minimized() {
        if let Some((p, sz)) = *normal.borrow() {
            settings::atomic_write(
                &memory,
                &serde_json::to_vec(
                    &json!({"layout":2,"x":p.x,"y":p.y,"width":sz.width,"height":sz.height,"maximized":ui.window().is_maximized()}),
                )?,
            )?;
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = start() {
        let msg = clean(&format!("{e:#}"));
        rfd::MessageDialog::new()
            .set_title("Fox Launcher R")
            .set_description(msg)
            .set_level(rfd::MessageLevel::Error)
            .show();
        std::process::exit(1)
    }
}
