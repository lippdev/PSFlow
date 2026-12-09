use crate::i18n::tr;
use serde_json::{Map, Value};
use std::{
    fs,
    io::{self, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub fn read_quality(path: &Path) -> io::Result<Map<String, Value>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::from),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(err) => Err(err),
    }
}

pub fn quality_json(
    path: &Path,
    values: impl Iterator<Item = (&'static str, f32)>,
) -> io::Result<Vec<u8>> {
    let mut document = read_quality(path)?;
    for (key, value) in values {
        document.insert(key.into(), Value::from(value));
    }
    serde_json::to_vec_pretty(&document).map_err(io::Error::from)
}

struct StagedFile {
    target: PathBuf,
    temp: PathBuf,
}

impl StagedFile {
    fn prepare(target: &Path, bytes: &[u8]) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let seq = NEXT.fetch_add(1, Ordering::Relaxed);
            let temp = target.with_file_name(format!(".psflow-{}-{seq}.tmp", std::process::id()));
            let mut file = match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)
            {
                Ok(file) => file,
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err),
            };
            let staged = Self {
                target: target.into(),
                temp,
            };
            let result = file.write_all(bytes).and_then(|_| file.sync_all());
            drop(file);
            result?;
            return Ok(staged);
        }
    }

    fn commit(&self) -> io::Result<()> {
        fs::rename(&self.temp, &self.target)
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temp);
    }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    StagedFile::prepare(path, bytes)?.commit()
}

#[derive(Debug)]
pub enum ResetError {
    Refused,
    Save(io::Error),
    Rollback {
        engine_restored: bool,
        bitrate_restored: bool,
        cause: io::Error,
    },
}

impl From<io::Error> for ResetError {
    fn from(err: io::Error) -> Self {
        Self::Save(err)
    }
}

pub fn reset_video(
    quality: (&Path, &[u8]),
    bitrate: Option<(&Path, u32)>,
    previous: &[f32],
    next: &[f32],
    mut apply: impl FnMut(&[f32]) -> bool,
) -> Result<(), ResetError> {
    let quality = StagedFile::prepare(quality.0, quality.1)?;
    let bandwidth = bitrate
        .map(|(path, value)| -> io::Result<_> {
            let restore = match fs::read(path) {
                Ok(bytes) => Some(StagedFile::prepare(path, &bytes)?),
                Err(err) if err.kind() == io::ErrorKind::NotFound => None,
                Err(err) => return Err(err),
            };
            Ok((
                StagedFile::prepare(path, value.to_string().as_bytes())?,
                restore,
            ))
        })
        .transpose()?;
    if !apply(next) {
        return Err(ResetError::Refused);
    }
    let mut bitrate_written = false;
    let save = (|| -> io::Result<()> {
        if let Some((file, _)) = &bandwidth {
            file.commit()?;
            bitrate_written = true;
        }
        quality.commit()
    })();
    if let Err(cause) = save {
        let engine_restored = apply(previous);
        let bitrate_restored = match (&bandwidth, bitrate_written) {
            (Some((_, Some(restore))), true) => restore.commit().is_ok(),
            (Some((file, None)), true) => fs::remove_file(&file.target).is_ok(),
            _ => true,
        };
        return Err(ResetError::Rollback {
            engine_restored,
            bitrate_restored,
            cause,
        });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedProfile {
    created: u64,
    last_write: u64,
    size: u64,
}

impl SavedProfile {
    pub fn inspect(path: &Path) -> io::Result<Self> {
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() || meta.file_attributes() & 0x400 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                tr("The profile is not a regular local file."),
            ));
        }
        Ok(Self {
            created: meta.creation_time(),
            last_write: meta.last_write_time(),
            size: meta.file_size(),
        })
    }

    pub fn unlink(self, path: &Path) -> io::Result<()> {
        if Self::inspect(path)? != self {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                tr("The profile has changed. Confirm again."),
            ));
        }
        fs::remove_file(path)
    }
}

pub fn can_unlink(pairing: bool, transport: i32) -> bool {
    !pairing && matches!(transport, 0 | 4 | 6)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!(
            "psflow-unit-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn scoped_reset_keeps_presets_unknown_keys_and_outside_scope() {
        let root = fixture();
        let path = root.join("quality.json");
        fs::write(&path, br#"{"nr":1,"aa":2,"presets":{"named":{"aa":37}}}"#).unwrap();
        let next = quality_json(&path, [("nr", 0.)].into_iter()).unwrap();
        reset_video((&path, &next), None, &[1.], &[0.], |_| true).unwrap();
        let doc = read_quality(&path).unwrap();
        assert_eq!(doc["nr"].as_f64(), Some(0.));
        assert_eq!(doc["aa"], 2);
        assert_eq!(doc["presets"]["named"]["aa"], 37);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn malformed_quality_document_is_not_replaced() {
        let root = fixture();
        let path = root.join("quality.json");
        let invalid = b"{";
        fs::write(&path, invalid).unwrap();
        assert!(quality_json(&path, [("srTarget", 0.)].into_iter()).is_err());
        assert_eq!(fs::read(path).unwrap(), invalid);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn engine_rejection_leaves_both_files_unchanged() {
        let root = fixture();
        let quality = root.join("quality.json");
        let bitrate = root.join("bitrate.txt");
        fs::write(&quality, b"{}").unwrap();
        fs::write(&bitrate, b"30").unwrap();
        let mut calls = 0;
        let result = reset_video(
            (&quality, b"{\"nr\":0}"),
            Some((&bitrate, 15)),
            &[1.],
            &[0.],
            |values| {
                calls += 1;
                assert_eq!(values, [0.]);
                false
            },
        );
        assert!(matches!(result, Err(ResetError::Refused)));
        assert_eq!(calls, 1);
        assert_eq!(fs::read(quality).unwrap(), b"{}");
        assert_eq!(fs::read(bitrate).unwrap(), b"30");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_second_replace_restores_bandwidth_and_resubmits_original() {
        let root = fixture();
        let quality = root.join("quality.json");
        let bitrate = root.join("bitrate.txt");
        fs::create_dir(&quality).unwrap();
        fs::write(&bitrate, b"50\n").unwrap();
        let mut requests = Vec::new();
        let result = reset_video((&quality, b"{}"), Some((&bitrate, 15)), &[2.], &[1.], |v| {
            requests.push(v[0]);
            true
        });
        assert!(matches!(
            result,
            Err(ResetError::Rollback {
                engine_restored: true,
                bitrate_restored: true,
                ..
            })
        ));
        assert_eq!(requests, [1., 2.]);
        assert_eq!(fs::read(bitrate).unwrap(), b"50\n");
        assert!(quality.is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unlink_rejects_replacement_and_touches_only_the_confirmed_slot() {
        let root = fixture();
        let selected = root.join("console.dat");
        let neighbor = root.join("other-console.dat");
        fs::write(&selected, b"fixture").unwrap();
        fs::write(&neighbor, b"another fixture").unwrap();
        let confirmation = SavedProfile::inspect(&selected).unwrap();
        assert!(selected.is_file());
        fs::write(&selected, b"replacement fixture").unwrap();
        assert!(confirmation.unlink(&selected).is_err());
        SavedProfile::inspect(&selected)
            .unwrap()
            .unlink(&selected)
            .unwrap();
        assert!(!selected.exists());
        assert_eq!(fs::read(neighbor).unwrap(), b"another fixture");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unlink_requires_no_pairing_and_no_active_or_transitional_session() {
        assert!(!can_unlink(true, 0));
        for state in [1, 2, 3, 5, 7] {
            assert!(!can_unlink(false, state));
        }
        assert!(can_unlink(false, 0));
    }
}
