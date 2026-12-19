//! Local mod import. Read once into a bounded preview. Never run any input.
//! Only write reviewed files, with code parked outside the active scan.
use super::*;
use std::io::Write;

const MAX: u64 = 64 * 1024 * 1024;
const COUNT: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Native,
    Plugin,
    Script,
    Hook,
}
impl Target {
    pub fn name(self) -> &'static str {
        match self {
            Self::Native => "Native mods",
            Self::Plugin => "VISE plugins",
            Self::Script => "VISE scripts",
            Self::Hook => "ScriptHook VI",
        }
    }
}

pub fn hook_installed(data: &ModList) -> bool {
    data.mods.iter().any(|m| {
        m.name.eq_ignore_ascii_case("ScriptHookVI.dll")
            && !m.conflict
            && !m.shadowed
            && data.folders.iter().any(|f| f.default && f.path == m.folder)
    })
}
pub fn luau_active(v: &Vise) -> bool {
    v.plugins
        .iter()
        .any(|m| m.name.eq_ignore_ascii_case("vise-luau.asi") && m.enabled && !m.conflict)
}
fn valid(n: &str) -> bool {
    safe_name(n) && !n.starts_with(['.',' ']) && n.encode_utf16().count()<=160
        && !n.chars().any(|c|matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200b}'..='\u{200f}'|'\u{feff}'))
}
struct FileData {
    name: String,
    bytes: Vec<u8>,
    config: bool,
}
#[derive(Default)]
pub struct Package {
    files: Vec<FileData>,
    total: u64,
    directory: Option<String>,
    docs: usize,
    pub target: Option<Target>,
    pub has_asi: bool,
}

fn binary(b: &[u8]) -> bool {
    if !b.starts_with(b"MZ") || b.len() < 64 {
        return false;
    }
    let p = u32::from_le_bytes(b[60..64].try_into().unwrap()) as usize;
    let Some(h) = b.get(p..).filter(|h| h.len() >= 26) else {
        return false;
    };
    h.starts_with(b"PE\0\0\x64\x86") && h[23] & 0x20 != 0 && h[24..26] == [0x0b, 0x02]
}

fn input(path: &Path) -> Result<fs::File> {
    #[cfg(windows)]
    ensure!(
        matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_))),
        "Choose a local drive."
    );
    ensure!(
        path.is_absolute() && path.file_name().and_then(|n| n.to_str()).is_some_and(valid),
        "Select an ordinary local file."
    );
    let meta = metadata(path)?.context("That file is no longer available.")?;
    ensure!(
        meta.is_file() && meta.len() <= MAX,
        "Choose files up to 64 MiB each."
    );
    Ok(fs::File::open(path)?)
}
// The ZIP library indexes entries by path. Compare the directory count before
// accepting an archive, so duplicate names cannot silently disappear from review.
fn zip_entries(file: &mut fs::File) -> Result<usize> {
    use std::io::{Seek, SeekFrom};
    let size = file.metadata()?.len();
    let mut tail = vec![0; size.min(65535 + 22) as usize];
    file.seek(SeekFrom::End(-(tail.len() as i64)))?;
    file.read_exact(&mut tail)?;
    file.rewind()?;
    let (at, end) = tail
        .windows(22)
        .enumerate()
        .rev()
        .find(|(i, e)| {
            e.starts_with(b"PK\x05\x06")
                && *i + 22 + u16::from_le_bytes([e[20], e[21]]) as usize == tail.len()
        })
        .context("Choose a standard single ZIP archive.")?;
    let count = u16::from_le_bytes([end[10], end[11]]) as usize;
    ensure!(count <= COUNT, "A ZIP can contain at most 64 entries.");
    let offset = u32::from_le_bytes(end[16..20].try_into()?) as u64;
    let len = u32::from_le_bytes(end[12..16].try_into()?) as u64;
    ensure!(
        end[4..8] == [0; 4]
            && end[8..10] == end[10..12]
            && offset + len == size - tail.len() as u64 + at as u64,
        "Choose a standard single-volume ZIP without an installer."
    );
    Ok(count)
}
impl Package {
    pub fn read(paths: &[PathBuf]) -> Result<Self> {
        ensure!(
            !paths.is_empty() && paths.len() <= COUNT,
            "Select up to 64 files."
        );
        let mut p = Self::default();
        for path in paths {
            let mut f = input(path)?;
            let name = path.file_name().unwrap().to_str().unwrap();
            if ext_is(name, "zip") {
                ensure!(paths.len() == 1, "Open one ZIP at a time.");
                let count = zip_entries(&mut f)?;
                let mut zip = zip::ZipArchive::new(f)
                    .context("Cannot read this ZIP. Choose an unencrypted ZIP or loose files.")?;
                ensure!(
                    zip.len() == count && !zip.has_overlapping_files()?,
                    "Duplicate or overlapping ZIP entries. Choose the files separately."
                );
                for i in 0..zip.len() {
                    let mut member = zip
                        .by_index(i)
                        .context("Choose a ZIP using standard compression without a password.")?;
                    let entry = member.name().replace('\\', "/");
                    let dir = member.is_dir();
                    ensure!(
                        !member.is_symlink()
                            && member.enclosed_name().is_some()
                            && entry
                                .strip_suffix('/')
                                .unwrap_or(&entry)
                                .split('/')
                                .all(valid),
                        "Unsafe path or link in ZIP."
                    );
                    if dir {
                        continue;
                    }
                    ensure!(member.size() <= MAX, "ZIP member too large.");
                    let (folder, file) = entry.rsplit_once('/').unwrap_or(("", &entry));
                    p.add(folder, file, &mut member)?;
                }
            } else {
                ensure!(
                    paths[0].parent() == path.parent(),
                    "Choose files from one folder."
                );
                p.add("", name, f)?;
            }
        }
        ensure!(
            p.files.iter().any(|f| !f.config),
            "No mod found. Choose a DLL, ASI or Luau script."
        );
        for side in p.files.iter().filter(|f| f.config) {
            ensure!(
                p.files
                    .iter()
                    .any(|f| !f.config && stem(&side.name) == stem(&f.name)),
                "{} needs a mod with the same base name. Install complex bundles following the author's instructions.",
                side.name
            );
        }
        let folder = p.directory.as_deref().unwrap_or("");
        let parts: Vec<_> = folder.split('/').collect();
        let (route, used) = if folder == "shvi/plugins" || folder.ends_with("/shvi/plugins") {
            (Some(Target::Hook), 2)
        } else {
            match parts.last().copied() {
                Some("mods") => (Some(Target::Native), 1),
                Some("plugins") => (Some(Target::Plugin), 1),
                Some("scripts") => (Some(Target::Script), 1),
                _ => (None, 0),
            }
        };
        let wrapper = &parts[..parts.len() - used];
        ensure!(
            wrapper.len() <= 1
                || (route == Some(Target::Hook)
                    && wrapper.ends_with(&["mods"])
                    && wrapper.len() <= 2),
            "This ZIP has a custom layout. Follow its installation guide without flattening folders."
        );
        ensure!(
            !wrapper.iter().any(|n| matches!(
                *n,
                "stream"
                    | "common"
                    | "platform"
                    | "scripts"
                    | "plugins"
                    | "bin"
                    | "lib"
                    | "x86"
                    | "win32"
                    | "system32"
                    | "data"
                    | "disabled"
            )),
            "This package needs its original folder layout."
        );
        let dll = p.files.iter().any(|f| ext_is(&f.name, "dll"));
        if dll && p.has_asi {
            ensure!(
                route == Some(Target::Native),
                "This selection mixes DLL and ASI files. Choose each mod separately or use a ZIP with an explicit mods folder."
            );
        }
        let luau = p.files.iter().any(|f| ext_is(&f.name, "luau"));
        ensure!(
            !(dll && luau) && !(luau && p.has_asi),
            "Select one loader's files at a time."
        );
        if dll {
            ensure!(
                route.is_none() || route == Some(Target::Native),
                "A DLL in a plugin folder needs manual setup."
            );
        }
        if luau {
            ensure!(
                route.is_none() || route == Some(Target::Script),
                "Luau scripts belong in the scripts directory."
            );
        }
        if p.has_asi {
            ensure!(
                route != Some(Target::Script),
                "ASI files cannot go in the scripts directory."
            );
        }
        p.target = if luau {
            Some(Target::Script)
        } else if dll {
            Some(Target::Native)
        } else {
            route
        };
        Ok(p)
    }

    fn add(&mut self, folder: &str, name: &str, reader: impl Read) -> Result<()> {
        let lower = name.to_lowercase();
        let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        if matches!(ext, "md" | "txt" | "pdf" | "rtf")
            || matches!(lower.as_str(), "license" | "readme")
        {
            self.docs += 1;
            return Ok(());
        }
        ensure!(
            valid(name)
                && !runtime_file(name)
                && !matches!(
                    lower.as_str(),
                    "dxgi.dll"
                        | "dinput8.dll"
                        | "version.dll"
                        | "winmm.dll"
                        | "xinput9_1_0.dll"
                        | "d3d11.dll"
                        | "d3d12.dll"
                        | "dsound.dll"
                        | "winhttp.dll"
                        | "xinput1_3.dll"
                        | "dbghelp.dll"
                        | "vcruntime140.dll"
                        | "msvcp140.dll"
                        | "opengl32.dll"
                        | "vicehook.dll"
                        | "scripthookvi.dll"
                ),
            "{name} needs separate setup. Use the author's instructions for loaders and runtime files."
        );
        ensure!(
            matches!(ext, "dll" | "asi" | "luau" | "ini" | "json"),
            "{name} is outside the supported formats. Use the author's instructions for assets, installers and other archives."
        );
        ensure!(
            !self.files.iter().any(|f| f.name.to_lowercase() == lower),
            "Duplicate name in package: {name}"
        );
        let folder = folder.to_lowercase();
        ensure!(
            self.directory.get_or_insert(folder.clone()) == &folder,
            "This ZIP uses multiple folders. Follow its instructions to preserve the layout."
        );
        let mut bytes = Vec::new();
        reader.take(MAX - self.total + 1).read_to_end(&mut bytes)?;
        self.total += bytes.len() as u64;
        ensure!(
            self.total <= MAX && !bytes.is_empty(),
            "Files must be nonempty and total at most 64 MiB."
        );
        if matches!(ext, "dll" | "asi") {
            ensure!(
                binary(&bytes),
                "{name} does not have a Windows x64 DLL header."
            );
        } else {
            ensure!(
                !bytes.contains(&0) && std::str::from_utf8(&bytes).is_ok(),
                "{name} must be UTF-8 text."
            );
        }
        self.has_asi |= ext == "asi";
        self.files.push(FileData {
            name: name.into(),
            config: matches!(ext, "ini" | "json"),
            bytes,
        });
        Ok(())
    }
}
fn stem(n: &str) -> String {
    n.rsplit_once('.').map(|x| x.0).unwrap_or(n).to_lowercase()
}

#[derive(PartialEq, Debug)]
struct Destination {
    folder: PathBuf,
    notice: String,
}
fn destination(cfg: &Config, target: Target, p: &Package) -> Result<Destination> {
    let root = runner(cfg)?;
    let data = list(cfg);
    let mut notices = vec![];
    if matches!(target, Target::Native | Target::Hook)
        && (cfg.launch.disable_native_mods || data.no_mods)
    {
        notices.push("Native loading is off.")
    }
    let folder = match target {
        Target::Native => root.join("mods"),
        Target::Hook => {
            ensure!(
                hook_installed(&data),
                "Install ScriptHook VI in the default mods folder first."
            );
            if !data.mods.iter().any(|m| {
                m.name.eq_ignore_ascii_case("scripthookvi.dll") && m.enabled && !m.shadowed
            }) {
                notices.push("ScriptHook VI is off.");
            }
            root.join("mods/shvi/plugins")
        }
        Target::Plugin | Target::Script => {
            let v = data.vise.as_ref().context(
                "VISE is required. Set up VISE with its author’s instructions, then refresh Mods.",
            )?;
            ensure!(
                v.can_toggle,
                "Check the VISE installation before adding plugins."
            );
            if !v.enabled {
                notices.push("VISE is off.");
            }
            if target == Target::Script {
                ensure!(
                    v.plugins
                        .iter()
                        .any(|m| m.name.eq_ignore_ascii_case("vise-luau.asi") && !m.conflict),
                    "Install the VISE Luau plugin before adding scripts."
                );
                if !luau_active(v) {
                    notices.push("Enable the VISE Luau plugin to run scripts.");
                }
                v.scripts_dir.clone()
            } else {
                v.plugins_dir.clone()
            }
        }
    };
    check_dir(&folder)?;
    let mut dirs = vec![root.join("mods"), root.join("mods/shvi/plugins")];
    if let Some(extra) = extra_dir(cfg)?
        && data.folders.iter().any(|f| !f.default)
    {
        dirs.push(extra);
    }
    if vise_root(cfg)?.is_some() {
        let settings = vise_config(root)?;
        dirs.extend([settings.plugins, settings.scripts]);
    }
    let mut seen = HashSet::new();
    for dir in &dirs {
        ensure!(
            seen.insert(dir.to_string_lossy().replace('/', "\\").to_lowercase()),
            "Loader directories overlap. Choose separate locations in your loader settings."
        );
        if !check_dir(dir)? {
            continue;
        }
        for sub in [dir.clone(), dir.join(".disabled")] {
            if !check_dir(&sub)? {
                continue;
            }
            for entry in fs::read_dir(&sub)? {
                let entry = entry?;
                let n = entry.file_name().to_string_lossy().to_lowercase();
                let logical = loaded_name(&n).0;
                for f in &p.files {
                    ensure!(
                        logical != f.name.to_lowercase(),
                        "{} already exists in {}. No files replaced.",
                        f.name,
                        sub.display()
                    );
                }
            }
        }
    }
    for f in &p.files {
        let file = park(&folder, target, f);
        ensure!(
            file.file_name().and_then(|n| n.to_str()).is_some_and(valid),
            "Shorten {} so its disabled name fits in 160 characters.",
            f.name
        );
        check_dir(file.parent().unwrap())?;
        ensure!(
            metadata(&file)?.is_none() && metadata(&folder.join(&f.name))?.is_none(),
            "{} is already present.",
            f.name
        );
    }
    Ok(Destination {
        folder,
        notice: notices.join(" "),
    })
}

fn park(dir: &Path, t: Target, f: &FileData) -> PathBuf {
    if f.config {
        dir.join(&f.name)
    } else if matches!(t, Target::Plugin | Target::Script) {
        dir.join(".disabled").join(&f.name)
    } else {
        dir.join(format!("{}.disabled", f.name))
    }
}

pub struct Plan {
    package: Package,
    dest: Destination,
    target: Target,
}
pub struct Receipt {
    pub loader: Target,
    pub names: Vec<String>,
    root: PathBuf,
    files: Vec<(PathBuf, [u8; 32])>,
}
fn verify_hash(path: &Path, hash: &[u8; 32]) -> Result<()> {
    ensure!(
        check_dir(path.parent().context("Missing folder")?)?,
        "Folder no longer exists."
    );
    let mut f = input(path)
        .with_context(|| format!("Disable {} and refresh before undoing.", path.display()))?;
    let mut h = Sha256::new();
    io::copy(&mut f, &mut h)?;
    ensure!(
        &<[u8; 32]>::from(h.finalize()) == hash,
        "{} has changed. Undo stopped to preserve your edits.",
        path.display()
    );
    Ok(())
}
fn relocate(moves: &[(PathBuf, PathBuf)]) -> Result<()> {
    for (i, (from, to)) in moves.iter().enumerate() {
        if let Err(err) = move_file(from, to) {
            let mut failed = vec![];
            for (a, b) in moves[..i].iter().rev() {
                if move_file(b, a).is_err() {
                    failed.push(b.display().to_string())
                }
            }
            ensure!(
                failed.is_empty(),
                "Check these files after the interrupted operation: {}",
                failed.join(", ")
            );
            return Err(err);
        }
    }
    Ok(())
}
impl Plan {
    pub fn prepare(cfg: &Config, package: Package, target: Target) -> Result<Self> {
        ensure!(
            package
                .target
                .map_or(package.has_asi && target != Target::Script, |v| v == target),
            "Loader choice does not match the files."
        );
        let dest = destination(cfg, target, &package)?;
        Ok(Self {
            package,
            dest,
            target,
        })
    }
    pub fn review(&self) -> String {
        let mut lines = vec![
            format!(
                "{}   ·   {} file{}",
                self.target.name(),
                self.package.files.len(),
                if self.package.files.len() == 1 {
                    ""
                } else {
                    "s"
                }
            ),
            self.dest.folder.display().to_string(),
            String::new(),
        ];
        for f in &self.package.files {
            let path = park(&self.dest.folder, self.target, f);
            let relative = path.strip_prefix(&self.dest.folder).unwrap_or(&path);
            let size = if f.bytes.len() < 1024 {
                format!("{} bytes", f.bytes.len())
            } else {
                format!("{} KiB", f.bytes.len().div_ceil(1024))
            };
            lines.push(format!(
                "{}   ·   {}   ·   {}",
                relative.display(),
                size,
                if f.config {
                    "Settings file"
                } else {
                    "Disabled"
                }
            ));
        }
        if self.package.docs > 0 {
            lines.push(format!(
                "\n{} documentation file(s) skipped. Read the author's setup notes.",
                self.package.docs
            ));
        }
        if !self.dest.notice.is_empty() {
            lines.push(format!("\n{}", self.dest.notice));
        }
        lines.join("\n")
    }
    pub fn apply(self, cfg: &Config) -> Result<Receipt> {
        ensure!(
            destination(cfg, self.target, &self.package)? == self.dest,
            "The destination or loader changed. Review the files again."
        );
        let root = runner(cfg)?.to_path_buf();
        let staging = tempfile::Builder::new()
            .prefix(".fox-stage-")
            .tempdir_in(&root)?;
        let mut moves = vec![];
        let mut files = vec![];
        for (i, f) in self.package.files.iter().enumerate() {
            let src = staging.path().join(i.to_string());
            let mut out = fs::File::create_new(&src)?;
            out.write_all(&f.bytes)?;
            out.sync_all()?;
            drop(out);
            let hash = Sha256::digest(&f.bytes).into();
            verify_hash(&src, &hash)?;
            let path = park(&self.dest.folder, self.target, f);
            create_dir(path.parent().unwrap())?;
            files.push((path.clone(), hash));
            moves.push((src, path));
        }
        relocate(&moves)?;
        Ok(Receipt {
            root,
            files,
            loader: self.target,
            names: self
                .package
                .files
                .into_iter()
                .filter(|f| !f.config)
                .map(|f| f.name)
                .collect(),
        })
    }
}
impl Receipt {
    pub fn matches_engine(&self, c: &Config) -> bool {
        c.paths.larp_exe.parent() == Some(self.root.as_path())
    }
    pub fn review(&self) -> String {
        self.files
            .iter()
            .map(|(p, _)| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn undo(&self, cfg: &Config) -> Result<PathBuf> {
        ensure!(
            runner(cfg)? == self.root,
            "Return to the original engine to undo this import."
        );
        for (p, hash) in &self.files {
            verify_hash(p, hash)?;
        }
        let backups = self.root.join("Fox Mod Backups");
        create_dir(&backups)?;
        let dir = tempfile::Builder::new()
            .prefix("Removed-")
            .tempdir_in(&backups)?
            .keep();
        let moves: Vec<_> = self
            .files
            .iter()
            .map(|(p, _)| (p.clone(), dir.join(p.file_name().unwrap())))
            .collect();
        relocate(&moves)?;
        Ok(dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Lab {
        _temp: tempfile::TempDir,
        root: PathBuf,
        c: Config,
    }
    impl Lab {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("engine");
            fs::create_dir(&root).unwrap();
            let mut c = Config::default();
            c.paths.larp_exe = root.join("test.exe");
            c.paths.mods_dir = temp.path().join("extras");
            fs::create_dir(&c.paths.mods_dir).unwrap();
            fs::write(&c.paths.larp_exe, []).unwrap();
            Self {
                _temp: temp,
                root,
                c,
            }
        }
        fn vise(&self) {
            fs::write(self.root.join("vise_core.dll"), []).unwrap();
            let mut proxy = b"MZ...vise_core_bootstrap\0".to_vec();
            proxy.extend(
                "VISE_XINPUT_NO_BOOTSTRAP\0"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            );
            fs::write(self.root.join(PROXY), proxy).unwrap();
            fs::write(
                self.root.join("vise.ini"),
                "plugins_dir=addins\nscripts_dir=custom/lua",
            )
            .unwrap();
            fs::create_dir(self.root.join("addins")).unwrap();
            fs::write(self.root.join("addins/vise-luau.asi"), []).unwrap();
        }
        fn zip(&self, entries: &[(&str, &[u8])]) -> Result<Package> {
            let path = self.root.join("download.zip");
            let mut z = zip::ZipWriter::new(fs::File::create(&path)?);
            for (name, bytes) in entries {
                z.start_file(*name, zip::write::SimpleFileOptions::default())?;
                z.write_all(bytes)?;
            }
            drop(z.finish()?);
            Package::read(&[path])
        }
    }
    // Header only. No executable instructions are generated or loaded.
    fn header() -> Vec<u8> {
        let mut b = vec![0u8; 90];
        b[..2].copy_from_slice(b"MZ");
        b[60] = 64;
        b[64..70].copy_from_slice(b"PE\0\0\x64\x86");
        b[87..90].copy_from_slice(&[32, 11, 2]);
        b
    }
    #[test]
    fn zip_preview_and_rollback_preserve_every_existing_file() -> Result<()> {
        let lab = Lab::new();
        let p = lab.zip(&[
            ("Lighting/mods/New Mod.dll", &header()),
            ("Lighting/mods/New Mod.ini", b"custom"),
            ("Lighting/README.txt", b"docs"),
        ])?;
        let plan = Plan::prepare(&lab.c, p, Target::Native)?;
        assert!(plan.review().contains("New Mod.ini"));
        let dest = lab.root.join("mods");
        assert!(!dest.exists());
        let receipt = plan.apply(&lab.c)?;
        assert!(dest.join("New Mod.dll.disabled").is_file());
        let m = list(&lab.c).mods.pop().unwrap();
        assert!(!m.enabled);
        let active = set_enabled(&lab.c, &m.path, true)?;
        assert!(receipt.undo(&lab.c).is_err());
        set_enabled(&lab.c, &active, false)?;
        fs::write(dest.join("New Mod.ini"), "mine")?;
        assert!(receipt.undo(&lab.c).is_err());
        assert!(m.path.exists());
        fs::write(dest.join("New Mod.ini"), "custom")?;
        let removed = receipt.undo(&lab.c)?;
        assert!(removed.join("New Mod.dll.disabled").exists());
        assert_eq!(fs::read(removed.join("New Mod.ini"))?, b"custom");
        assert!(list(&lab.c).mods.is_empty());
        Ok(())
    }
    #[test]
    fn loose_asi_needs_loader_and_respects_custom_paths() -> Result<()> {
        let lab = Lab::new();
        let path = lab.root.join("One.asi");
        fs::write(&path, header())?;
        let get = || Package::read(std::slice::from_ref(&path));
        assert!(get()?.target.is_none());
        assert!(Plan::prepare(&lab.c, get()?, Target::Hook).is_err());
        assert!(Plan::prepare(&lab.c, get()?, Target::Plugin).is_err());
        lab.vise();
        let receipt = Plan::prepare(&lab.c, get()?, Target::Plugin)?.apply(&lab.c)?;
        assert!(lab.root.join("addins/.disabled/One.asi").exists());
        assert!(Plan::prepare(&lab.c, get()?, Target::Native).is_err());
        set_vise_item_enabled(&lab.c, "plugin", "One.asi", true)?;
        set_vise_item_enabled(&lab.c, "plugin", "One.asi", false)?;
        receipt.undo(&lab.c)?;
        let p = lab.zip(&[("scripts/Night.luau", b"-- demo")])?;
        let plan = Plan::prepare(&lab.c, p, Target::Script)?;
        assert!(plan.review().contains("custom"));
        plan.apply(&lab.c)?;
        assert!(lab.root.join("custom/lua/.disabled/Night.luau").is_file());
        Ok(())
    }
    #[test]
    fn shvi_is_not_native_or_vise() -> Result<()> {
        let lab = Lab::new();
        fs::create_dir(lab.root.join("mods"))?;
        fs::write(lab.root.join("mods/ScriptHookVI.dll"), [])?;
        let p = lab.zip(&[("mod/mods/shvi/plugins/sample.asi", &header())])?;
        assert_eq!(p.target, Some(Target::Hook));
        Plan::prepare(&lab.c, p, Target::Hook)?.apply(&lab.c)?;
        let m = list(&lab.c);
        assert_eq!(m.hooks.len(), 1);
        assert!(!m.hooks[0].enabled);
        set_vise_item_enabled(&lab.c, "hook", "sample.asi", true)?;
        assert!(lab.root.join("mods/shvi/plugins/sample.asi").is_file());
        Ok(())
    }
    #[test]
    fn rejects_unsafe_partial_and_ambiguous_packages() {
        let lab = Lab::new();
        for name in [
            "../outside.luau",
            "/abs.luau",
            "sub/CON.luau",
            "setup.exe",
            "mods/kernel32.dll",
            "stream/item.asi",
            "sub/hidden.dll:evil",
            "foo.luau.disabled",
            "mods/scripthookvi.dll",
        ] {
            assert!(lab.zip(&[(name, &header())]).is_err(), "{name}");
        }
        assert!(lab.zip(&[("bad.dll", b"text")]).is_err());
        assert!(
            lab.zip(&[("one.dll", &header()), ("two.json", b"{}")])
                .is_err()
        );
        assert!(
            lab.zip(&[("one.dll", &header()), ("ONE.dll", &header())])
                .is_err()
        );
        assert!(
            lab.zip(&[("mods/one.dll", &header()), ("plugins/two.asi", &header())])
                .is_err()
        );
        assert!(
            lab.zip(&[("a.luau", b"-- test"), ("readme.exe", b"junk")])
                .is_err()
        );
        assert!(!lab.root.join("mods").exists());
    }
    #[test]
    fn long_parked_names_remain_reversible() -> Result<()> {
        let lab = Lab::new();
        let make = |size| lab.zip(&[(&format!("{}.dll", "a".repeat(size)), &header())]);
        let plan = Plan::prepare(&lab.c, make(147)?, Target::Native)?;
        plan.apply(&lab.c)?.undo(&lab.c)?;
        assert!(Plan::prepare(&lab.c, make(148)?, Target::Native).is_err());
        Ok(())
    }
    #[test]
    fn zip_view_must_not_hide_entries() -> Result<()> {
        let lab = Lab::new();
        lab.zip(&[("a.luau", b"one"), ("b.luau", b"two")])?;
        let file = lab.root.join("download.zip");
        let mut data = fs::read(&file)?;
        for i in 0..data.len() - 6 {
            if data[i..].starts_with(b"b.luau") {
                data[i] = b'a';
            }
        }
        fs::write(&file, data)?;
        assert!(Package::read(&[file]).is_err());
        Ok(())
    }
    #[test]
    fn stale_preview_never_overwrites_or_shadows() -> Result<()> {
        let lab = Lab::new();
        let p = lab.zip(&[("other.dll", &header())])?;
        let plan = Plan::prepare(&lab.c, p, Target::Native)?;
        let park = lab.c.paths.mods_dir.join("OTHER.DLL.off");
        fs::write(&park, b"keep")?;
        assert!(plan.apply(&lab.c).is_err());
        assert_eq!(fs::read(&park)?, b"keep");
        assert!(!lab.root.join("mods").exists());
        Ok(())
    }
    #[test]
    fn second_move_failure_reverses_first_move() -> Result<()> {
        let lab = Lab::new();
        let paths = ["first", "second", "dest", "taken"].map(|s| lab.root.join(s));
        let [a, b, c, d] = &paths;
        fs::write(a, "1")?;
        fs::write(b, "2")?;
        fs::write(d, "keep")?;
        assert!(relocate(&[(a.clone(), c.clone()), (b.clone(), d.clone())]).is_err());
        assert_eq!(fs::read(a)?, b"1");
        assert!(!c.exists());
        assert_eq!(fs::read(d)?, b"keep");
        Ok(())
    }
}
