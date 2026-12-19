use crate::{settings::Values, *};
use serde_json::Value;

pub fn clean(s: &str) -> String {
    s.replace("vodka.exe", "the game engine")
        .replace("VODKA", "Fox")
        .replace("Vodka", "Fox")
        .replace("vodka", "engine")
        .replace("LARP launcher", "Fox Launcher R")
        .replace("LarpCity", "older launcher")
}
pub fn display(s: &str) -> String {
    match s {
        "true" | "on" => "On",
        "false" | "off" => "Off",
        "default" | "auto" => "Auto",
        "native" => "Native / DLAA",
        "series-x" => "Series X",
        "series-s" => "Series S",
        "dlss" => "DLSS",
        "fsr" => "FSR",
        "xess" => "XeSS",
        "taa" => "TAA",
        "visibility" => "Balanced",
        "original" => "Original",
        "soft" => "Low",
        "standard" => "Standard",
        "custom" => "Custom",
        "borderless" => "Borderless",
        "windowed" => "Windowed",
        "xbox" => "Xbox",
        "playstation" => "PlayStation",
        "keys" => "Keyboard",
        "dynamic" => "Dynamic",
        "strong" => "Strong",
        "weak" => "Weak",
        "medium" => "Medium",
        "full" => "Full",
        "balanced" => "Balanced",
        "fast" => "Fast",
        "sdl" => "SDL",
        "" => "Default",
        other => return clean(other),
    }
    .to_string()
}
#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub note: String,
    pub value: String,
    pub kind: String,
    pub opts: Vec<(String, String)>,
    pub group: i32,
}
impl Row {
    pub(super) fn new(id: &str, name: &str, note: &str, value: &str, kind: &str) -> Self {
        Self {
            id: id.into(),
            name: clean(name),
            note: clean(note),
            value: value.into(),
            kind: kind.into(),
            opts: vec![],
            group: 0,
        }
    }
    pub fn button(id: &str, name: &str, note: &str, value: &str) -> Self {
        Self::new(id, name, note, value, "button")
    }
    pub fn info(name: &str, note: &str, value: &str) -> Self {
        Self::new("", name, note, value, "info")
    }
    pub fn heading(name: &str) -> Self {
        Self::new("", name, "", "", "heading")
    }
    pub fn toggle(id: &str, name: &str, note: &str, enabled: bool) -> Self {
        Self::new(id, name, note, if enabled { "On" } else { "Off" }, "switch")
    }
    pub fn pick(
        id: &str,
        name: &str,
        note: &str,
        value: &str,
        items: Vec<(String, String)>,
    ) -> Self {
        Self {
            opts: items,
            ..Self::new(id, name, note, value, "pick")
        }
    }
    pub fn item(&self) -> Item {
        Item {
            id: self.id.as_str().into(),
            title: self.name.as_str().into(),
            sub: self.note.as_str().into(),
            value: clean(&self.value).into(),
            kind: self.kind.as_str().into(),
        }
    }
    pub fn group(mut self, n: i32) -> Self {
        self.group = n;
        self
    }
}
fn setting_group(k: &str, adv: bool) -> i32 {
    if adv {
        4
    } else if k.contains("_stick_") {
        2
    } else if k.starts_with("upscaler")
        || matches!(
            k,
            "frame_generator"
                | "frame_generation"
                | "reflex"
                | "frame_warp"
                | "frame_warp_reach"
                | "ray_reconstruction"
        )
    {
        1
    } else if k == "rain_fix" {
        3
    } else {
        0
    }
}
fn opts(items: &str) -> Vec<(String, String)> {
    items
        .split('|')
        .map(|x| (x.to_string(), display(x)))
        .collect()
}
pub fn fields(cfg: &Config, values: &Values, home: &Path) -> Vec<Row> {
    let launch = serde_json::to_value(&cfg.launch).unwrap();
    let mut all = vec![];
    let mut option = |group: i32, key: &str, name: &str, note: &str, options: &str| {
        let v = &launch[key];
        let raw = match v {
            Value::Null => String::new(),
            Value::String(t) => t.clone(),
            x => x.to_string(),
        };
        let mut row = if let Some(b) = v.as_bool() {
            Row::toggle(key, name, note, b)
        } else if options.is_empty() {
            Row::new(
                key,
                name,
                note,
                if raw.is_empty() { "Default" } else { &raw },
                "edit",
            )
        } else {
            let mut p = opts(options);
            if key == "foxBloom" {
                for (id, label) in &mut p {
                    *label = format!("{id}%");
                }
            }
            if key == "dsInput" {
                p[1].1 = "Native".into();
            }
            let label = p
                .iter()
                .find(|x| x.0 == raw)
                .map(|x| x.1.clone())
                .unwrap_or_else(|| display(&raw));
            Row::pick(key, name, note, &label, p)
        };
        row.group = group;
        all.push(row)
    };
    option(
        0,
        "console",
        "Console profile",
        "Series X shows more detail. Series S uses less video memory.",
        "series-x|series-s",
    );
    option(
        0,
        "vsync",
        "VSync",
        "Synchronize presentation with the display.",
        "",
    );
    option(
        0,
        "allowTearing",
        "Allow tearing",
        "Only applies when VSync is off.",
        "",
    );
    option(
        0,
        "ultrawide",
        "Ultrawide",
        "Use the wider display layout.",
        "",
    );
    option(
        1,
        "dlssPreset",
        "DLSS model preset",
        "Use Auto to let the driver choose.",
        "default|M|L|K|J|E|D|C|B|A",
    );
    option(
        1,
        "dlssInt8",
        "DLSS INT8",
        "For supported RTX 20 and 30 series cards.",
        "off|auto-precision|auto-performance|m-int8|m-perf|l-int8|l-perf",
    );
    option(
        1,
        "useMfgUnlocker",
        "Frame generation unlocker",
        "Requires a compatible installed library.",
        "",
    );
    option(
        2,
        "dsInput",
        "PlayStation input",
        "Choose how the controller connects.",
        "auto|native|sdl",
    );
    option(2, "dsTriggers", "Adaptive triggers", "", "");
    option(
        2,
        "dsTriggerStrength",
        "Trigger strength",
        "",
        "strong|medium|weak|off",
    );
    option(
        2,
        "dsLightbar",
        "Light bar",
        "",
        "dynamic|off|blue|red|amber|magenta|white",
    );
    option(
        2,
        "dsHaptics",
        "DualSense haptics",
        "USB connection required.",
        "",
    );
    option(
        3,
        "gameLanguage",
        "Game language",
        "",
        "auto|en-US|fr-FR|de-DE|it-IT|es-ES|es-MX|pt-BR|pt-PT|ru-RU|pl-PL|ko-KR|zh-CN|zh-TW",
    );
    for (n, k, l) in [
        (3, "skipIntro", "Skip intro movies"),
        (3, "autoMinimize", "Minimize while playing"),
        (
            3,
            "rememberWindowState",
            "Remember window size and position",
        ),
        (3, "weatherFix", "Dynamic weather fix"),
        (4, "perfOverlay", "Performance overlay"),
        (4, "hidePipelineBanner", "Hide shader progress"),
        (4, "asyncCompute", "Async compute"),
        (4, "gpuCrashDiagnostics", "GPU crash diagnostics"),
        (4, "ultimateEdition", "Ultimate edition"),
        (4, "viceCityPack", "Vice City pack"),
    ] {
        option(n, k, l, "", "")
    }
    option(
        4,
        "prepareMode",
        "Shader preparation",
        "",
        "full|balanced|fast",
    );
    option(
        4,
        "lazyPipelines",
        "Lazy pipeline compilation",
        "Shortens startup but may cause stuttering in new areas.",
        "",
    );
    option(4, "subrenderWorkers", "Rendering threads", "", "5|6|7|8");
    for (k, l) in [
        ("mipBias", "Texture mip bias"),
        ("streamBudget", "Stream budget (MB)"),
        ("cardBudget", "Video memory limit (MB)"),
        ("keptMipsMb", "Texture cache (MB)"),
        ("dstorageCacheGb", "DirectStorage cache (GB)"),
    ] {
        option(4, k, l, "Leave blank for the default.", "")
    }
    for def in settings::definitions() {
        let k = def.key;
        if def.launch_only && k != "resolution" {
            continue;
        }
        let raw = if k == "resolution" {
            cfg.launch.resolution.as_str()
        } else {
            values.get(k).map(String::as_str).unwrap_or("default")
        };
        let mut choices = vec![("default".to_string(), "Auto".into())];
        for x in def.choices {
            if x == "default" || x == "ultra performance" {
                continue;
            }
            choices.push((x.to_string(), display(x)))
        }
        let label = choices
            .iter()
            .find(|p| p.0 == raw)
            .map(|p| p.1.clone())
            .unwrap_or_else(|| display(raw));
        all.push(
            Row::pick(
                k,
                if k == "scaling_mode" {
                    "Render scale"
                } else {
                    def.label
                },
                match k {
                    "resolution" => "Output size in pixels.",
                    "display_mode" => {
                        "Auto uses the game default. Press Alt+Enter in game to switch modes."
                    }
                    "scaling_mode" => "Sets the internal resolution when upscaling is off.",
                    "frame_rate" => "Limits rendered frames per second before frame generation.",
                    _ => def.description,
                },
                &label,
                choices,
            )
            .group(setting_group(k, def.advanced)),
        )
    }
    if let Ok(payload) = bindings::load(&cfg.paths.bindings) {
        if let Ok(Value::Object(obj)) = serde_json::to_value(&payload.bindings) {
            for (k, v) in obj {
                if k == "keys" {
                    continue;
                }
                let name = k
                    .chars()
                    .enumerate()
                    .map(|(i, c)| {
                        if i == 0 {
                            c.to_ascii_uppercase().to_string()
                        } else if c.is_uppercase() {
                            format!(" {c}")
                        } else {
                            c.to_string()
                        }
                    })
                    .collect::<String>();
                let id = format!("bind:{k}");
                let row = if let Some(b) = v.as_bool() {
                    Row::toggle(&id, &name, "", b)
                } else if let Some(raw) = v.as_str() {
                    let choices = match k.as_str() {
                        "prompts" => "auto|xbox|playstation|keys",
                        "sprintMode" => "tap|click|hold|holda",
                        _ => "auto|on|off",
                    };
                    Row::pick(&id, &name, "", &display(raw), opts(choices))
                } else {
                    Row::new(&id, &name, "", &v.to_string(), "edit")
                };
                all.push(row.group(2))
            }
        }
        for (action, keys) in payload.bindings.keys {
            all.push(
                Row::new(
                    &format!("key:{action}"),
                    &action,
                    "Separate multiple keys with commas.",
                    &keys.join(", "),
                    "edit",
                )
                .group(2),
            )
        }
    }
    for (id, l, path) in [
        ("gameDir", "Game folder", &cfg.paths.game_dir),
        ("gameExe", "Game executable", &cfg.paths.title_exe()),
        ("cacheDir", "Shader cache", &cfg.paths.cache_dir),
        (
            "shaderReplace",
            "Shader override",
            &cfg.paths.shader_replace,
        ),
        ("modsDir", "Additional mods", &cfg.paths.mods_dir),
        ("bindings", "Key bindings", &cfg.paths.bindings),
        (
            "mfgUnlocker",
            "Frame generation library",
            &cfg.launch.mfg_unlocker,
        ),
    ] {
        let mut entry = Row::button(id, l, "", "Browse").group(3);
        entry.note = path.display().to_string();
        all.push(entry);
    }
    all.push(
        Row::button(
            "collection",
            "Save profiles",
            "View story slots, switch profiles, import saves or restore a backup.",
            "Manage saves",
        )
        .group(3),
    );
    let mut preset = vec![
        Row::button(
            "newpic",
            "Save current picture",
            "Graphics and upscaling settings.",
            "Save new",
        ),
        Row::button(
            "importpic",
            "Import picture settings",
            "Import a Fox picture JSON file without applying it.",
            "Import JSON",
        ),
    ];
    if let Ok(p) = pictures::edit(home, "list", "") {
        for n in p.names {
            preset.push(Row::pick(
                &format!("pic:{n}"),
                &n,
                "",
                "Manage",
                opts("Apply|Export JSON|Remove"),
            ));
        }
    }

    all.splice(0..0, preset.into_iter().map(|p| p.group(3)));
    all
}

pub fn categorized(mut rows: Vec<Row>) -> Vec<Row> {
    fn category(r: &Row) -> (u8, &'static str) {
        let id = r.id.as_str();
        match id {
            "console" | "resolution" | "display_mode" | "ultrawide" | "scaling_mode"
            | "panel_scale" => (0, "Display"),
            "frame_rate" | "vsync" | "allowTearing" | "sync_interval" => (1, "Frame rate & sync"),
            "foxLighting" | "foxShadows" | "foxBloom" | "foxHighlights" | "gamma" => {
                (2, "Lighting & brightness")
            }
            k if k.starts_with("hdr") => (3, "HDR"),
            "texture_detail" | "draw_scale" | "traffic_density" | "crowd_density" => {
                (4, "World detail")
            }
            "first_person" | "first_person_fov" => (5, "Camera"),
            "motion_blur" | "motion_blur_limit" | "motion_blur_scale" | "aim_vignette"
            | "vignette" | "dark_edges" | "heat_haze" | "depth_of_field" => (6, "Post-processing"),
            "upscaler" | "upscaler_mode" | "taa" | "dlssPreset" | "dlssInt8"
            | "ray_reconstruction" => (7, "Image reconstruction"),
            k if k.starts_with("upscaler_sharp") => (8, "Sharpening"),
            "frame_generator" | "frame_generation" | "useMfgUnlocker" => (9, "Frame generation"),
            "reflex" | "frame_warp" | "frame_warp_reach" => (10, "Latency"),
            k if k.starts_with("ds") && k != "dstorageCacheGb" => (11, "DualSense"),
            k if k.contains("_stick_") => (12, "Analog sticks"),
            k if k.starts_with("bind:") => (13, "Input preferences"),
            k if k.starts_with("key:") => (14, "Key bindings"),
            "skipIntro" | "autoMinimize" | "rememberWindowState" | "gameLanguage" => {
                (15, "Startup & language")
            }
            "weatherFix" | "rain_fix" => (16, "Weather"),
            "gameDir" | "gameExe" | "dataDir" | "cacheDir" | "shaderReplace" | "modsDir"
            | "bindings" | "mfgUnlocker" | "larpExe" => (17, "Files & folders"),
            "collection" => (18, "Saved games"),
            k if k.contains("pic") => (19, "Picture presets"),
            "lazyPipelines" | "prepareMode" | "asyncCompute" | "subrenderWorkers"
            | "hidePipelineBanner" => (20, "Rendering & shaders"),
            "mipBias" | "streamBudget" | "cardBudget" | "keptMipsMb" | "dstorageCacheGb"
            | "trim" | "undo-trim" => (21, "Video memory & streaming"),
            "perfOverlay" | "gpuCrashDiagnostics" | "perf_alerts" => (22, "Diagnostics"),
            "ultimateEdition" | "viceCityPack" => (23, "Game content"),
            _ if r.name == "Estimated VRAM" => (21, "Video memory & streaming"),
            _ => (24, "Other options"),
        }
    }
    rows.sort_by_key(|r| category(r).0);
    let mut list = Vec::new();
    let mut prev = "";
    for row in rows {
        let name = category(&row).1;
        if name != prev {
            list.push(Row::heading(name));
            prev = name;
        }
        list.push(row);
    }
    list
}
fn mod_title(file: &str) -> String {
    let base = file.rsplit_once('.').map(|p| p.0).unwrap_or(file);
    let mut out = String::new();
    let mut prev = None;
    let mut chars = base.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '_' | '-' | ' ') {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            if c.is_uppercase()
                && prev.is_some_and(|p: char| {
                    p.is_lowercase()
                        || p.is_uppercase() && chars.peek().is_some_and(|n| n.is_lowercase())
                })
            {
                out.push(' ');
            }
            if out.is_empty() || out.ends_with(' ') {
                out.extend(c.to_uppercase())
            } else {
                out.push(c)
            }
        }
        prev = Some(c);
    }
    out.split_whitespace()
        .map(|word| match word {
            "Gps" => "GPS",
            "Vise" => "VISE",
            "Mnk" => "Mouse & Keyboard",
            "Vfs" => "Virtual File System",
            "Hud" => "HUD",
            "Ui" => "UI",
            "Fps" => "FPS",
            "Shvi" => "ScriptHook VI",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn mod_row(id: &str, file: &str, detail: &str, enabled: bool, conflict: bool) -> Row {
    let mut r = if conflict {
        Row::info("", "", "Conflict")
    } else {
        Row::toggle(id, "", "", enabled)
    };
    r.name = mod_title(file);
    r.note = file.to_string();
    if !detail.is_empty() {
        r.note.push_str("  ·  ");
        r.note.push_str(detail);
    }
    r
}

fn menu_hint(dir: &Path) -> String {
    let file = dir.join("vise-menu-settings.json");
    let defaults = "Default: Insert or RB / R1 + D-pad Left. Use after loading into story mode.";
    if !file.exists() {
        return defaults.into();
    }
    let saved = fs::symlink_metadata(&file)
        .ok()
        .filter(|m| m.is_file() && !save_import::save_layout::linked(m) && m.len() <= 1024 * 1024)
        .and_then(|_| fs::read(file).ok())
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok());
    let Some(profile) = saved else {
        return defaults.into();
    };
    let key = match profile.get("toggle_vk").and_then(Value::as_i64) {
        Some(45) => "Insert",
        Some(115) => "F4 / Insert",
        Some(116) => "F5",
        Some(36) => "Home",
        Some(97) => "Numpad 1",
        _ => return defaults.into(),
    };
    let combo = match profile.get("gamepad_combo").and_then(Value::as_i64) {
        Some(0) => "RB / R1 + D-pad Left",
        Some(1) => "RB / R1 + A / Cross",
        Some(2) => "LB / L1 + D-pad Left",
        Some(3) => "LB / L1 + D-pad Right",
        _ => return format!("Saved key: {key}. See the in-game menu for controller settings."),
    };
    format!("Saved controls: {key} or {combo}. Use in story mode.")
}
pub fn mod_rows(cfg: &Config, root: &Path) -> Vec<Row> {
    let data = mods::list(cfg);
    if data.folders.iter().all(|f| !f.default) {
        return vec![
            Row::heading("Set up mods"),
            Row::button(
                "setup-open",
                "Check your installation",
                "Fox needs the bundled Runtime folder to manage mods.",
                "Game setup",
            ),
        ];
    }
    let mut rows = vec![Row::heading("Native mods")];
    rows.push(if data.no_mods {
        Row::info(
            "Native mods",
            "The LARP_NO_MODS environment setting disables native loading.",
            "Forced off",
        )
    } else {
        Row::toggle(
            "nativeMods",
            "Enable native mods",
            "Controls native DLLs and ASIs, including ScriptHook VI.",
            !cfg.launch.disable_native_mods,
        )
    });
    for warning in &data.warnings {
        rows.push(Row::info("Check installation", warning, ""))
    }
    let active = !cfg.launch.disable_native_mods && !data.no_mods;
    let extra = data.folders.iter().find(|f| !f.default);
    let mut tools = vec![Row::button(
        "open:default",
        "Native mods",
        "",
        "Open folder",
    )];
    if let Some(f) = extra {
        let mut r = Row::button(
            "open:extra",
            if f.from_env {
                "Additional folder from environment"
            } else {
                "Additional mods"
            },
            "",
            "Open folder",
        );
        r.note = f.path.display().to_string();
        tools.push(r);
    }
    tools.push(Row::button(
        "modsDir",
        "Additional mods folder",
        "Files here take priority over native mods with the same name.",
        if extra.is_some() {
            "Change folder"
        } else {
            "Browse"
        },
    ));
    if data.mods.is_empty() {
        rows.push(Row::info(
            "No native mods found",
            "Install a file or ZIP, or select an existing mods folder below.",
            "",
        ))
    }
    for m in &data.mods {
        let mut notes = vec![];
        if let Some(f) = extra {
            notes.push(if m.folder == f.path {
                "Additional folder"
            } else {
                "Default folder"
            });
        }
        if m.shadowed {
            notes.push("Another copy takes priority")
        } else if !active {
            notes.push("Native mods off")
        } else if m.via_vice_hook {
            notes.push("ViceHook")
        }
        if m.conflict {
            notes.push("Resolve duplicate files in this folder")
        }
        let size = if m.size < 1048576 {
            format!("{} KiB", m.size.div_ceil(1024))
        } else {
            format!("{:.1} MiB", m.size as f64 / 1048576.)
        };
        notes.insert(0, &size);
        rows.push(mod_row(
            &format!("mod:{}", m.path.display()),
            &m.name,
            &notes.join("  ·  "),
            m.enabled,
            m.conflict,
        ));
    }
    if let Some(v) = &data.vise {
        rows.push(Row::heading("VISE & plugins"));
        rows.push(if v.can_toggle {
            Row::toggle(
                "vise",
                "Enable VISE",
                "Loads the selected plugins and scripts.",
                v.enabled,
            )
        } else {
            Row::info("VISE", "Check the installed loader files.", "Unavailable")
        });
        for (kind, list) in [("plugin", &v.plugins), ("script", &v.scripts)] {
            tools.push(Row::button(
                &format!("open:{kind}s"),
                &format!("VISE {kind}s"),
                "",
                "Open folder",
            ));
            if list.is_empty() {
                continue;
            }
            if kind == "script" {
                rows.push(Row::heading("VISE scripts"))
            }
            for m in list {
                let hint;
                let note = if m.conflict {
                    "Resolve duplicate files"
                } else if !v.enabled {
                    "VISE off"
                } else if kind == "plugin" && m.name.eq_ignore_ascii_case("vise-menu.asi") {
                    hint = menu_hint(&v.plugins_dir);
                    &hint
                } else if kind == "script" && !mods::install::luau_active(v) {
                    "Requires the VISE Luau plugin"
                } else {
                    ""
                };
                rows.push(mod_row(
                    &format!("{kind}:{}", m.name),
                    &m.name,
                    note,
                    m.enabled,
                    m.conflict,
                ));
            }
        }
    }
    if mods::install::hook_installed(&data) || !data.hooks.is_empty() {
        tools.push(Row::button(
            "open:hook",
            "ScriptHook VI plugins",
            "",
            "Open folder",
        ));
        let hook = active
            && mods::install::hook_installed(&data)
            && data.mods.iter().any(|m| {
                m.name.eq_ignore_ascii_case("ScriptHookVI.dll") && m.enabled && !m.shadowed
            });
        if !data.hooks.is_empty() {
            rows.push(Row::heading("ScriptHook VI plugins"))
        }
        for m in data.hooks {
            rows.push(mod_row(
                &format!("hook:{}", m.name),
                &m.name,
                if hook {
                    ""
                } else {
                    "Requires an enabled ScriptHook VI loader"
                },
                m.enabled,
                m.conflict,
            ))
        }
    }
    rows.push(Row::heading("Folders & tools"));
    rows.extend(tools);
    if root.join("VISE Controls.txt").is_file() {
        rows.push(Row::button(
            "keys",
            "Local controls guide",
            "VISE Controls.txt",
            "View controls",
        ));
    }
    rows
}

pub fn show_recent(all: &mut Vec<Row>, receipt: &mods::install::Receipt) {
    let prefix = match receipt.loader {
        mods::install::Target::Native => "mod:",
        mods::install::Target::Plugin => "plugin:",
        mods::install::Target::Script => "script:",
        mods::install::Target::Hook => "hook:",
    };
    let mut recent = vec![];
    all.retain(|r| {
        if r.id.starts_with(prefix)
            && receipt.names.iter().any(|name| {
                r.note == *name
                    || r.note
                        .strip_prefix(name.as_str())
                        .is_some_and(|tail| tail.starts_with("  ·  "))
            })
        {
            recent.push(r.clone());
            false
        } else {
            true
        }
    });
    if recent.is_empty() {
        return;
    }
    let mut previous_heading = false;
    all.reverse();
    all.retain(|r| {
        let omit = previous_heading && r.kind == "heading";
        previous_heading = r.kind == "heading";
        !omit
    });
    all.reverse();
    recent.insert(
        0,
        Row::heading(&format!("Last install  ·  {}", receipt.loader.name())),
    );
    all.splice(0..0, recent);
}
pub fn filter_mods(all: &[Row], term: &str) -> Vec<Row> {
    if term.is_empty() {
        return all.to_vec();
    }
    let mut result = vec![];
    let mut heading = None;
    let mut group = false;
    for row in all {
        if row.kind == "heading" {
            heading = Some(row);
            group = row.name.to_lowercase().contains(term);
            continue;
        }
        if group
            || format!("{} {}", row.name, row.note)
                .to_lowercase()
                .contains(term)
        {
            if let Some(h) = heading.take() {
                result.push(h.clone());
            }
            result.push(row.clone());
        }
    }
    if result.is_empty() {
        result.push(Row::info(
            "No matches",
            "Try the file name or loader name.",
            "",
        ))
    }
    result
}
pub fn libraries(root: &Path) -> (String, Vec<Row>) {
    let mut rows = vec![];
    let mut count = 0;
    for package in runtimes::list(Some(root)) {
        let p = serde_json::to_value(package).unwrap();
        let title = p["title"].as_str().unwrap_or("");
        let state = p["status"].as_str().unwrap_or("");

        let id = p["id"].as_str().unwrap_or("");
        if id.starts_with("dlss-nr") {
            continue;
        }
        if state == "Verified" {
            count += 1;
        }
        let state = match state {
            "Installed" => "Hash mismatch",
            "" => "Unchecked",
            other => other,
        };
        rows.push(Row::pick(
            &format!("lib:{id}"),
            title,
            p["detail"].as_str().unwrap_or(""),
            state,
            opts(if id == "dlss-latewarp" {
                "Import local files"
            } else {
                "Download and verify|Import local files"
            }),
        ));
    }
    (
        if count == 1 {
            "1 runtime verified".into()
        } else {
            format!("{count} runtimes verified")
        },
        rows,
    )
}
pub fn setup(cfg: &Config, root: &Path, v: &Values) -> Vec<Row> {
    pcsetup::run_checks(
        cfg,
        root,
        &cfg.launch.console,
        v.get("texture_detail")
            .map(String::as_str)
            .unwrap_or("default"),
    )
    .into_iter()
    .map(|x| {
        let title = x.title;
        let desc = x.detail;
        if let Some(label) = x.fix {
            Row::button(
                &format!("fix:{}", x.id),
                title,
                &desc,
                match x.id {
                    "shaders" => "Inspect folder",
                    "driver" => "Update instructions",
                    _ => label,
                },
            )
        } else {
            Row::info(title, &desc, &format!("{:?}", x.status))
        }
    })
    .collect()
}
pub fn trim(v: &Values, mut estimate: f64, limit: f64) -> Option<(Values, Values, String)> {
    let (mut edits, mut old, mut labels) = (Values::new(), Values::new(), vec![]);
    for (key, label, next) in [
        ("ray_reconstruction", "Ray reconstruction", "off"),
        ("frame_warp", "Frame Warp", "off"),
        ("frame_generation", "Frame generation", "off"),
        ("upscaler_mode", "Upscaler mode", "performance"),
    ] {
        if estimate < limit {
            break;
        }
        let Some(current) = v.get(key) else { continue };
        let gain = match (key, current.as_str()) {
            ("ray_reconstruction", "on") => 0.9,
            ("frame_warp", "on") => 0.25,
            ("frame_generation", "4x") => 0.75,
            ("frame_generation", "3x") => 0.60,
            ("frame_generation", "2x") => 0.45,
            ("upscaler_mode", "native") => 0.45,
            ("upscaler_mode", "ultra quality") => 0.3,
            ("upscaler_mode", "quality") => 0.15,
            _ => continue,
        };
        estimate -= gain;
        labels.push(format!("{label} → {}", display(next)));
        edits.insert(key.into(), next.into());
        old.insert(key.into(), current.clone());
    }
    (!edits.is_empty() && estimate < limit).then(|| (edits, old, labels.join(" · ")))
}
#[test]
fn memory_changes_are_reversible_and_must_fit() {
    let v = Values::from([
        ("frame_generation".into(), "4x".into()),
        ("upscaler_mode".into(), "native".into()),
    ]);
    assert!(trim(&v, 7.4, 13.7).is_none());
    assert!(trim(&v, 7.4, 6.).is_none());
    let (delta, before, _) = trim(&v, 7.4, 7.).unwrap();
    assert_eq!(delta.len(), 1);
    assert_eq!(before["frame_generation"], "4x");
}
