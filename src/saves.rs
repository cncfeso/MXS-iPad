use std::{fs, io, path::Path};

/// Create writable storage on the device. The read-only application never
/// provides progress, even if an unrelated Save folder is present there.
pub fn initialize(bundle: &Path, docs: &Path) -> io::Result<()> {
    let saves = docs.join("Save");
    let previous = docs.join(".mxs-previous");
    // Restore only an interrupted import in this same app container.
    if !saves.try_exists()? && previous.is_dir() {
        fs::rename(previous, &saves)?;
    }
    fs::create_dir_all(&saves)?;
    let dlc = docs.join("dlc.dat");
    if !dlc.try_exists()? && bundle.join("dlc.dat").is_file() {
        fs::copy(bundle.join("dlc.dat"), dlc)?;
    }
    Ok(())
}

use std::{
    collections::BTreeMap,
    io::Read,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use wolf_host::{
    EngineHost, game_source::GameSource, zip_source::ZipSource, zip_writer::ZipWriter,
};
fn fail(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_owned())
}
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn canonical(leaf: &str) -> Option<String> {
    let n = leaf.to_ascii_lowercase();
    let num = |v: &str| {
        if v.is_empty() || v.len() > 6 || !v.bytes().all(|c| c.is_ascii_digit()) {
            None
        } else {
            v.parse::<u32>().ok()
        }
    };
    if let Some(base) = n.strip_suffix(".pictures") {
        if !base.ends_with(".sav") {
            return None;
        }
        return Some(format!("{}.pictures", canonical(base)?));
    }
    if n == "system.sav" {
        return Some("System.sav".into());
    }
    if n == "autosave.sav" {
        return Some("AutoSave.sav".into());
    }
    if let Some(slot) = n
        .strip_prefix("savedata")
        .and_then(|s| s.strip_suffix(".sav"))
        .and_then(num)
    {
        return Some(format!("SaveData{slot:02}.sav"));
    }
    if let Some(slot) = n
        .strip_prefix("save")
        .and_then(|s| s.strip_suffix(".jpg"))
        .and_then(num)
    {
        return Some(format!("save{slot}.jpg"));
    }
    None
}

pub fn export_zip(docs: &Path, tag: &str) -> io::Result<PathBuf> {
    backup_zip(docs, tag)?.ok_or_else(|| fail("没有可导出的存档。"))
}

// Empty storage is valid before the first save. Do not create a placeholder
// archive or block a user's first manual import.
fn backup_zip(docs: &Path, tag: &str) -> io::Result<Option<PathBuf>> {
    let mut files = Vec::new();
    for item in fs::read_dir(docs.join("Save"))? {
        let item = item?;
        if item.file_type()?.is_file()
            && let Some(name) = canonical(&item.file_name().to_string_lossy())
        {
            files.push((name, item.path()));
        }
    }
    if files.is_empty() {
        return Ok(None);
    }
    let bak = docs.join("Backups");
    fs::create_dir_all(&bak)?;
    let ts = stamp();
    let output = bak.join(format!("MXS-{tag}-{ts}.zip"));
    let tmp = bak.join(format!(".{ts}.tmp"));
    let mut zip = ZipWriter::new(fs::File::create_new(&tmp)?);
    for (name, path) in files {
        let mut f = fs::File::open(path)?;
        let m = f
            .metadata()?
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        zip.add_file(&format!("Save/{name}"), m as i64, &mut f)?;
    }
    let file = zip.finish()?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, &output)?;
    Ok(Some(output))
}

fn read_zip(file: &Path, host: &EngineHost) -> io::Result<BTreeMap<String, Vec<u8>>> {
    const LIMIT: u64 = 128 << 20;
    let reader = fs::File::open(file)?;
    if reader.metadata()?.len() > LIMIT {
        return Err(fail("请选择存档 ZIP，游戏数据已经内置。"));
    }
    let zip = ZipSource::from_file(reader).map_err(|_| fail("无法读取此 ZIP。"))?;
    let mut incoming = BTreeMap::new();
    let mut bytes = 0;
    let mut has_slot = false;
    let entries = zip.list().map_err(|_| fail("存档目录无法读取。"))?;
    if entries.len() > 1024 {
        return Err(fail("压缩包里的文件太多。"));
    }
    for (i, f) in entries.iter().enumerate() {
        let path: Vec<_> = f.path.split('/').collect();
        let leaf = match path.as_slice() {
            [a, b] if a.eq_ignore_ascii_case("Save") => *b,
            [b] => *b,
            _ => return Err(fail("请选择只包含存档的 ZIP。")),
        };
        if leaf == ".DS_Store" {
            continue;
        }
        let key = canonical(leaf).ok_or_else(|| fail("ZIP 包含无法识别的文件。"))?;
        if f.size > 16 << 20 || f.size == 0 || bytes + f.size > LIMIT {
            return Err(fail("存档文件大小异常。"));
        }
        let mut raw = Vec::new();
        zip.open(i)?.take(f.size + 1).read_to_end(&mut raw)?;
        if raw.len() as u64 != f.size {
            return Err(fail("存档大小不一致。"));
        }
        if key.ends_with(".sav") {
            if wolf_core::save::SaveData::from_bytes(&raw, host.events.world.saves.encoding())
                .is_none()
            {
                return Err(fail("存档无法读取，已保留当前进度。"));
            }
            has_slot |= key != "System.sav";
        }
        if key.ends_with(".jpg") && !raw.starts_with(&[255, 216, 255]) {
            return Err(fail("缩略图文件异常。"));
        }
        if incoming.insert(key, raw).is_some() {
            return Err(fail("存档栏位重复。"));
        }
        bytes += f.size;
    }
    if !has_slot {
        return Err(fail("未找到游戏存档。"));
    }
    Ok(incoming)
}

/// Keep the current saves until the new set passes all checks. Directory
/// swaps run only while the host is paused, on the game's own thread.
pub fn import_zip(docs: &Path, file: &Path, host: &EngineHost) -> io::Result<usize> {
    let incoming = read_zip(file, host)?;
    install_set(docs, incoming)
}

fn install_set(
    docs: &Path,
    incoming: BTreeMap<String, Vec<u8>>,
) -> io::Result<usize> {
    let slots = incoming
        .keys()
        .filter(|s| s.ends_with(".sav") && *s != "System.sav")
        .count();
    backup_zip(docs, "before")?;
    let current = docs.join("Save");
    let work = docs.join(format!(".mxs-stage-{}", stamp()));
    let prev = docs.join(".mxs-previous");
    fs::create_dir(&work)?;
    for f in fs::read_dir(&current)? {
        let f = f?;
        if !f.file_type()?.is_file() {
            return Err(fail("存档目录中含特殊文件。"));
        }
        let name = f.file_name();
        let same = canonical(&name.to_string_lossy());
        if let Some(n) = same {
            if incoming.contains_key(&n) {
                continue;
            }
            if let Some(base) = n.strip_suffix(".pictures")
                && incoming.contains_key(base)
            {
                continue;
            }
            if let Some(sn) = n
                .strip_prefix("save")
                .and_then(|v| v.strip_suffix(".jpg"))
                .and_then(|v| v.parse::<u32>().ok())
                && incoming.contains_key(&format!("SaveData{sn:02}.sav"))
            {
                continue;
            }
        }
        fs::copy(f.path(), work.join(name))?;
    }
    for (name, raw) in incoming {
        fs::write(work.join(name), raw)?;
    }
    if prev.exists() {
        fs::rename(&prev, docs.join(format!(".mxs-recovered-{}", stamp())))?;
    }
    fs::rename(&current, &prev)?;
    if let Err(e) = fs::rename(&work, &current) {
        fs::rename(&prev, &current)?;
        return Err(e);
    }
    let _ = fs::remove_dir_all(prev);
    Ok(slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_start_and_local_recovery() -> io::Result<()> {
        let base = std::env::temp_dir().join(format!("mxs-test-{}-{}", std::process::id(), stamp()));
        fs::create_dir(&base)?;
        let bundle = base.join("Game");
        let docs = base.join("Documents");
        fs::create_dir_all(bundle.join("Save"))?;
        fs::write(bundle.join("Save/System.sav"), b"ignored")?;
        fs::write(bundle.join("Save/SaveData01.sav"), b"ignored")?;
        fs::write(bundle.join("dlc.dat"), b"static")?;
        initialize(&bundle, &docs)?;
        let dir = docs.join("Save");
        assert!(fs::read_dir(&dir)?.next().is_none());
        assert_eq!(fs::read(docs.join("dlc.dat"))?, b"static");
        assert!(export_zip(&docs, "empty").is_err());
        assert!(!docs.join("Backups").exists());
        let incoming = BTreeMap::from([("SaveData01.sav".to_owned(), b"local".to_vec())]);
        assert_eq!(install_set(&docs, incoming)?, 1);
        assert!(!docs.join("Backups").exists());
        initialize(&bundle, &docs)?;
        assert_eq!(fs::read(dir.join("SaveData01.sav"))?, b"local");
        fs::rename(&dir, docs.join(".mxs-previous"))?;
        initialize(&bundle, &docs)?;
        assert_eq!(fs::read(dir.join("SaveData01.sav"))?, b"local");
        fs::remove_dir_all(&base)?;
        Ok(())
    }

    #[test]
    fn names() {
        assert_eq!(
            canonical("SAVEDATA2.SAV").as_deref(),
            Some("SaveData02.sav")
        );
        assert_eq!(canonical("save4.jpg").as_deref(), Some("save4.jpg"));
        for bad in [
            "../System.sav",
            "../Save/SaveData01.sav",
            "test.txt",
            "data/1.wolf",
            "SaveData-1.sav",
            "a.sav",
            "save1.jpg.pictures",
        ] {
            assert!(canonical(bad).is_none())
        }
    }
}
