// Fox Launcher R compatibility port. See NOTICES.md for source and changes.
//! Local graphics presets. No executable paths, input, mods, saves or system changes.
use crate::{config::{Config, LaunchOptions},settings::{self, Values, DEFAULT, SETTINGS}};
use std::{collections::BTreeMap, path::Path, fs};
use serde::{Serialize, Deserialize};
use anyhow::{ensure, Result, Context};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Picture {
    launch: LaunchOptions,
    settings: Values,
}

fn picture_options(source: &LaunchOptions, to: &mut LaunchOptions) {
    macro_rules! copy {
        ($($field:ident),*) => { $(to.$field = source.$field.clone();)* };
    }
    copy!(console, resolution, dlss_preset, dlss_int8, rt, mip_bias, allow_tearing,
        vsync, async_compute, fox_lighting, fox_bloom, fox_shadows, fox_highlights);
}

fn picture_values(values: &Values) -> Values {
    SETTINGS.iter().filter(|def| !def.at_launch() && !def.ini_only()
        && !def.key.starts_with("neural_rendering") && !def.key.contains("_stick_")
        && def.page == settings::Page::Picture && !matches!(def.key,"perf_alerts"|"panel_scale"))
        .map(|def| (def.key.into(), values.get(def.key).cloned().unwrap_or_else(|| DEFAULT.into())))
        .collect()
}

// Share only graphics fields. The file never supplies a path or a command.
const LIMIT: usize = 256 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SharedPicture {
    format: String,
    name: String,
    #[serde(deserialize_with = "unique_fields")]
    launch: BTreeMap<String, serde_json::Value>,
    #[serde(deserialize_with = "unique_fields")]
    settings: Values,
}

const KEYS: &[&str] = &[
    "console", "resolution", "dlssPreset", "dlssInt8", "rt", "mipBias", "allowTearing",
    "vsync", "asyncCompute", "foxLighting", "foxBloom", "foxShadows", "foxHighlights",
];

// Duplicate-field rejection adapted from the VODKA 0.7.7 profile reader.
fn unique_fields<'de, D, V>(input: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: serde::Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Fields<V>(std::marker::PhantomData<V>);
    impl<'de, V: Deserialize<'de>> serde::de::Visitor<'de> for Fields<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique profile fields")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut fields = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if fields.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate profile field"));
                }
            }
            Ok(fields)
        }
    }
    input.deserialize_map(Fields(std::marker::PhantomData))
}



fn unpack(text: &str, mut cfg: Config) -> Result<(String, Picture)> {
    ensure!(text.len() <= LIMIT, "Choose a Fox picture file under 256 KB.");
    let text = text.trim_start_matches('\u{feff}').trim_start();
    ensure!(text.starts_with('{'), "Choose a Fox picture preset JSON file.");
    let p: SharedPicture = serde_json::from_str(text)
        .context("Invalid Fox picture preset. Choose a JSON file exported by Fox Launcher.")?;
    ensure!(p.format == "fox-picture-v1" && p.launch.len() == KEYS.len()
        && KEYS.iter().all(|k| p.launch.contains_key(*k)), "Unsupported picture preset.");
    let opt: LaunchOptions = serde_json::from_value(serde_json::Value::Object(p.launch.into_iter().collect()))
        .context("Invalid picture options.")?;
    ensure!(matches!(opt.fox_lighting.as_str(), "original"|"visibility"|"custom")
        && matches!(opt.fox_bloom.as_str(),"50"|"75"|"100")
        && matches!(opt.fox_shadows.as_str(),"off"|"soft"|"standard")
        && opt.mip_bias.is_none_or(|b| (-16.0..=16.0).contains(&b)), "Invalid lighting or texture options.");
    picture_options(&opt, &mut cfg.launch);
    cfg.validate()?;
    let allowed = picture_values(&Values::new());
    ensure!(p.settings.keys().eq(allowed.keys()), "Incompatible graphics settings.");
    for (k,v) in &p.settings {
        ensure!(v == DEFAULT || SETTINGS.iter().any(|d| d.key == k && d.choices.iter().any(|c| c.text == v)),
            "Unsupported graphics option for {k}.");
    }
    Ok((p.name, Picture { launch: opt, settings: p.settings }))
}

fn pack(name: &str, preset: &Picture) -> Result<String> {
    let options = serde_json::to_value(&preset.launch)?;
    let launch = KEYS.iter().map(|k| (k.to_string(), options[*k].clone())).collect();
    serde_json::to_string_pretty(&SharedPicture {
        format:"fox-picture-v1".into(), name:name.into(), launch, settings:preset.settings.clone(),
    }).map_err(Into::into)
}

pub fn exports(base: &Path) -> std::path::PathBuf { base.join("Picture Presets") }

fn share(base: &Path, name: &str, preset: &Picture, cfg: Config) -> Result<()> {
    use std::io::Write;
    let json = pack(name, preset)?;
    unpack(&json, cfg)?;
    let dir = exports(base);
    fs::create_dir_all(&dir)?;
    ensure!(dir.canonicalize()?.parent() == Some(base.canonicalize()?.as_path()),
        "The Picture Presets folder must be inside Fox Launcher.");
    let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c=='-' { c } else { '_' }).collect();
    let mut out = tempfile::NamedTempFile::new_in(&dir)?;
    out.write_all(json.as_bytes())?;
    out.flush()?;
    for i in 1..=1000 {
        let suffix = if i==1 {String::new()} else {format!("-{i}")};
        match out.persist_noclobber(dir.join(format!("Fox-{slug}{suffix}.json"))) {
            Ok(_) => return Ok(()),
            Err(e) if e.error.kind()==std::io::ErrorKind::AlreadyExists => out=e.file,
            Err(e) => return Err(e.error.into()),
        }
    }
    anyhow::bail!("Choose another preset name for export.")
}

#[derive(Serialize)]
pub struct Response {
    pub selected: String,
    pub names: Vec<String>,
    pub applied: Option<(LaunchOptions, Values)>,
}

pub fn edit(base: &Path, action: &str, name: &str) -> Result<Response> {
    let file = base.join("fox-pictures.json");
    let mut profiles: BTreeMap<String, Picture> = if file.exists() {
        ensure!(fs::metadata(&file)?.len() <= 512*1024, "Picture preset file is too large.");
        serde_json::from_slice(&fs::read(&file)?)?
    } else { BTreeMap::new() };
    let imported = if action == "import" { Some(unpack(name, Config::load(base)?)?) } else { None };
    let name = imported.as_ref().map(|pair| pair.0.as_str()).unwrap_or(name).trim().to_owned();
    let name = name.as_str();
    let mut applied = None;
    if action != "list" {
        ensure!(!name.is_empty() && name.chars().count() <= 40 && !name.chars().any(char::is_control), "Enter a preset name (1 to 40 characters).");
        if action == "export" {
            let preset = profiles.get(name).context("Choose a picture preset.")?;
            share(base, name, preset, Config::load(base)?)?;
            return Ok(Response { selected:name.into(), names:profiles.into_keys().collect(), applied:None });
        }
        let mut cfg = Config::load(base)?;
        let dir = &cfg.paths.data_dir;
        match action {
            "save" | "import" => {
                ensure!(profiles.len() < 32, "Remove a preset before adding another.");
                ensure!(!profiles.keys().any(|k| k.eq_ignore_ascii_case(name)), "Choose a different preset name.");
                let pic = if let Some((_,pic))=imported { pic } else {
                    let values = settings::load(&crate::config::data_dir(dir)?)?;
                    let mut launch = LaunchOptions::default();
                    picture_options(&cfg.launch, &mut launch);
                    Picture { launch, settings: picture_values(&values) }
                };
                profiles.insert(name.into(), pic);
            }
            "remove" => { profiles.remove(name).context("Preset no longer exists.")?; }
            "apply" => {
                let dir = crate::config::data_dir(dir)?;
                let values = settings::load(&dir)?;
                let preset = profiles.get(name).context("Choose a picture preset.")?;
                picture_options(&preset.launch, &mut cfg.launch);
                cfg.validate()?;
                let allowed = picture_values(&values);
                ensure!(preset.settings.keys().all(|k| allowed.contains_key(k)), "Incompatible picture preset.");
                let ini = settings::path(&dir);
                let old = if ini.exists() { Some(fs::read(&ini)?) } else { None };
                let after = settings::save(&dir, &preset.settings)?;
                if let Err(err) = cfg.save(base) {
                    match old {
                        Some(bytes) => settings::atomic_write(&ini, &bytes)?,
                        None if ini.exists() => fs::remove_file(&ini)?,
                        _ => (),
                    }
                    return Err(err);
                }
                applied = Some((cfg.launch, after));
            }
            _ => anyhow::bail!("Unknown preset action."),
        }
        if action != "apply" {
            let bytes = serde_json::to_vec_pretty(&profiles)?;
            ensure!(bytes.len() <= 512*1024, "Picture preset file is too large.");
            settings::atomic_write(&file, &bytes)?;
        }
    }
    Ok(Response { selected:name.into(), names: profiles.into_keys().collect(), applied })
}

#[test]
fn restores_only_picture_options_and_rejects_duplicate_names() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path();
    let mut cfg = Config::initial(base);
    cfg.paths.data_dir = base.join("data");
    fs::create_dir_all(&cfg.paths.data_dir).unwrap();
    cfg.launch.fox_lighting = "custom".into();
    cfg.save(base).unwrap();
    let set = |pairs: &[(&str,&str)]| pairs.iter().map(|(k,v)| (k.to_string(),v.to_string())).collect::<Values>();
    settings::save(&cfg.paths.data_dir,&set(&[("frame_generation","2x")])).unwrap();
    edit(base,"save","Night").unwrap();
    assert!(edit(base,"save","night").is_err());
    cfg.launch.fox_lighting = "original".into();
    cfg.launch.disable_native_mods = true;
    cfg.save(base).unwrap();
    settings::save(&cfg.paths.data_dir,&set(&[("frame_generation","4x"),("left_stick_sensitivity","80%")])).unwrap();
    let (opt, v) = edit(base,"apply","Night").unwrap().applied.unwrap();
    assert_eq!(opt.fox_lighting, "custom");
    assert!(opt.disable_native_mods);
    assert_eq!(v["frame_generation"],"2x");
    assert_eq!(v["left_stick_sensitivity"],"80%");
    assert!(edit(base,"remove","Night").unwrap().names.is_empty());
}

#[test]
fn sharing_is_explicit_portable_and_does_not_clobber_or_apply() {
    let d=tempfile::tempdir().unwrap();
    let base=d.path();
    let mut cfg=Config::initial(base);
    cfg.paths.data_dir=base.join("data");
    cfg.launch.fox_lighting="custom".into();
    cfg.launch.fox_bloom="50".into();
    fs::create_dir_all(&cfg.paths.data_dir).unwrap();
    cfg.save(base).unwrap();
    let dir=&cfg.paths.data_dir;
    settings::save(dir,&Values::from([("frame_generation".into(),"2x".into()),("left_stick_sensitivity".into(),"80%".into())])).unwrap();
    let name="../Night & Day";
    edit(base,"save",name).unwrap();
    edit(base,"export",name).unwrap();
    edit(base,"export",name).unwrap();
    let files:Vec<_>=fs::read_dir(exports(base)).unwrap().map(|f| f.unwrap().path()).collect();
    assert_eq!(files.len(),2);
    let text=fs::read_to_string(&files[0]).unwrap();
    for k in ["dataDir","mfgUnlocker","left_stick_sensitivity","modsDir","gameDir","disableNativeMods"] {
        assert!(!text.contains(k));
    }
    assert!(edit(base,"import",&text).is_err());
    edit(base,"remove",name).unwrap();
    settings::save(dir,&Values::from([("frame_generation".into(),"4x".into())])).unwrap();
    let ini=fs::read(settings::path(dir)).unwrap();
    let file=base.join("fox-pictures.json");
    let original=fs::read(&file).unwrap();
    for invalid in [
        text.replace("\"launch\": {","\"launch\": {\"gameDir\":\"X\","),
        text.replace("\"settings\": {","\"settings\": {\"frame_generation\":\"3x\","),
        text.replace("\"2x\"","\"unrecognized\""),
        text.replace("\"50\"","\"15\""),
        text.replace("\"settings\": {","\"settings\": {\"left_stick_sensitivity\":\"80%\","),
        " ".repeat(LIMIT+1), "[]".into(),
    ] {
        assert!(edit(base,"import",&invalid).is_err());
        assert_eq!(fs::read(&file).unwrap(),original);
    }
    assert_eq!(edit(base,"import",&text).unwrap().selected,name);
    assert_eq!(fs::read(settings::path(dir)).unwrap(),ini);
    let (opt,values)=edit(base,"apply",name).unwrap().applied.unwrap();
    assert_eq!(opt.fox_bloom,"50");
    assert_eq!(values["frame_generation"],"2x");
    assert_eq!(values["left_stick_sensitivity"],"80%");
}
