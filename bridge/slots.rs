//! Read-only, one entry per live story container. Never repair or prune files.
use super::*;
use chrono::{DateTime, Local, Utc};
use std::io::Read;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub title: String,
    pub kind: String,
    pub id: String,
    pub seconds: u64,
    pub modified: bool,
    version: PathBuf,
}

pub fn date(t: u64, seconds: bool) -> String {
    if t > 0
        && let Ok(n) = i64::try_from(t)
        && let Some(dt) = DateTime::<Utc>::from_timestamp(n, 0)
    {
        return dt
            .with_timezone(&Local)
            .format(if seconds {
                "%b %-d, %Y  ·  %-I:%M:%S %p"
            } else {
                "%b %-d, %Y  ·  %-I:%M %p"
            })
            .to_string();
    }
    "Date unavailable".into()
}
impl Slot {
    pub fn when(&self) -> String {
        let stamp = date(self.seconds, false);
        if self.modified && self.seconds > 0 {
            format!("Modified {stamp}")
        } else {
            stamp
        }
    }
}

// Format 6 stores the data size, original Unix time and a UTF-16LE title.
// Reject unfamiliar headers instead of deriving progress from file sizes.
fn parse(buf: &[u8; 296], size: u64) -> Option<(String, u64)> {
    if buf[..4] != 6u32.to_le_bytes()
        || size == 0
        || size != u32::from_le_bytes(buf[4..8].try_into().ok()?) as u64
    {
        return None;
    }
    let stamp = u64::from_le_bytes(buf[16..24].try_into().ok()?);
    let text: Vec<_> = buf[36..]
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .take_while(|w| *w != 0)
        .collect();
    let title = String::from_utf16(&text).ok()?;
    if title.trim().is_empty() || title.chars().any(char::is_control) || text.len() >= 130 {
        return None;
    }
    let valid = (946684800..=4102444800).contains(&stamp);
    Some((title.trim().into(), if valid { stamp } else { 0 }))
}

fn header(blobs: &[(String, PathBuf, u64)]) -> Option<(String, u64)> {
    let (_, p, _) = blobs
        .iter()
        .find(|(k, _, n)| k == "Save Game Header" && *n == 296)?;
    let size = blobs.iter().find(|(k, _, _)| k == "Save Game Data")?.2;
    if !data_file(p) {
        return None;
    }
    let mut bytes = [0; 296];
    fs::File::open(p).ok()?.read_exact(&mut bytes).ok()?;
    parse(&bytes, size)
}

fn inspect(entry: fs::DirEntry) -> Option<Slot> {
    let path = entry.path();
    let raw = entry.file_name().into_string().ok()?;
    if !raw.starts_with("SARC") || raw.contains('.') || !plain_dir(&path) {
        return None;
    }
    let (id, version, stamp, blobs) = if raw.contains('~') {
        let (v, m) = current_version(&path).ok()??;
        if !m.name.starts_with("SARC") || m.blobs.is_empty() || !data_file(&v.join("0")) {
            return None;
        }
        let blobs = m
            .blobs
            .into_iter()
            .zip(m.blob_sizes)
            .enumerate()
            .map(|(i, (n, len))| (n, v.join(i.to_string()), len))
            .collect::<Vec<_>>();
        let stamp = modified_seconds(&v.join(save_layout::MANIFEST));
        (m.name, v, stamp, blobs)
    } else {
        let stamp = story_date(&entry)?;
        let blobs = save_layout::legacy_contents(&path).ok()?.blobs;
        (raw, path, stamp, blobs)
    };
    let (name, original) = header(&blobs).unwrap_or_default();
    let auto = name.strip_prefix("(Autosave) ");
    let title = if name.is_empty() {
        "Unnamed save".into()
    } else {
        auto.unwrap_or(&name).into()
    };
    let kind = if auto.is_some() {
        "Autosave"
    } else if !name.is_empty()
        && id
            .strip_prefix("SARC")
            .and_then(|s| s.parse::<u8>().ok())
            .is_some_and(|n| n < 15)
    {
        "Manual"
    } else {
        "Story save"
    };
    Some(Slot {
        title,
        kind: kind.into(),
        id,
        seconds: if original > 0 { original } else { stamp },
        modified: original == 0,
        version,
    })
}
pub fn list(tree: &Path) -> Vec<Slot> {
    let mut slots = Vec::new();
    if plain_dir(tree) {
        for user in entries(tree).filter(|e| plain_dir(&e.path())) {
            for game in entries(&user.path()).filter(|e| plain_dir(&e.path())) {
                slots.extend(entries(&game.path()).filter_map(inspect));
            }
        }
    }
    slots.sort_by(|a, b| b.seconds.cmp(&a.seconds).then(a.version.cmp(&b.version)));
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(root: &Path, id: &str, name: &str, time: u64) -> PathBuf {
        let v = save_layout::container_dir(&root.join("user/game"), id).join("v1");
        fs::create_dir_all(&v).unwrap();
        fs::write(
            v.join("manifest"),
            save_layout::manifest(id, id, &["Save Game Header", "Save Game Data"]),
        )
        .unwrap();
        let mut buf = [0; 296];
        buf[0] = 6;
        buf[4] = 3;
        buf[16..24].copy_from_slice(&time.to_le_bytes());
        for (word, chunk) in name.encode_utf16().zip(buf[36..].chunks_exact_mut(2)) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        fs::write(v.join("0"), buf).unwrap();
        fs::write(v.join("1"), b"ABC").unwrap();
        v
    }
    #[test]
    fn newest_story_uses_header_time_and_labels_not_copy_order_or_blob_index() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let newest = fixture(tmp.path(), "SARC0015", "(Autosave) Côte", 1800000200);
        fixture(tmp.path(), "SARC0001", "Harbour", 1800000000);
        fs::create_dir(newest.with_file_name("v2"))?;
        fs::create_dir(newest.with_file_name("v3.new"))?;
        let rows = list(tmp.path());
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (&*rows[0].title, &*rows[0].kind, rows[0].seconds),
            ("Côte", "Autosave", 1800000200)
        );
        assert_eq!(rows[1].kind, "Manual");
        assert!(!rows[1].modified);
        Ok(())
    }
    #[test]
    fn bad_header_keeps_slot_but_does_not_invent_info() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = fixture(tmp.path(), "SARC0015", "Should not appear", 1800000200);
        let mut data = fs::read(path.join("0"))?;
        for offset in [0, 4, 37] {
            let old = data[offset];
            data[offset] = 0xd8;
            fs::write(path.join("0"), &data)?;
            let s = &list(tmp.path())[0];
            assert_eq!(
                (&*s.title, &*s.kind, s.modified),
                ("Unnamed save", "Story save", true)
            );
            data[offset] = old;
        }
        Ok(())
    }
}
