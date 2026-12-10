use reqwest::{Url, blocking::Client};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::Command,
    time::Duration,
};
use tempfile::TempPath;

const SETUP: &str = "PSFlow-Setup.exe";
const REGULAR_VERSIONS: &str = include_str!("../docs/releases/regular-versions.txt");
const RELEASES: &str = "https://api.github.com/repos/lippdev/PSFlow/releases";
const REPO: &str = "https://github.com/lippdev/PSFlow";
const MAX_INSTALLER: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Error {
    Network,
    Integrity,
    Disk,
    Launch,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    state: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GithubAsset>,
}

#[derive(Clone, Debug)]
pub(super) struct Release {
    pub version: Version,
    size: u64,
    digest: String,
}

fn newest(
    current: &Version,
    releases: impl IntoIterator<Item = GithubRelease>,
) -> Option<(Version, GithubRelease)> {
    let current_version = current.to_string();
    let regular = current.pre.is_empty() || REGULAR_VERSIONS.lines().any(|v| v == current_version);
    releases
        .into_iter()
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
            if release.draft
                || version.cmp_precedence(current) != Ordering::Greater
                || (regular && release.prerelease)
            {
                return None;
            }
            Some((version, release))
        })
        .max_by(|a, b| a.0.cmp_precedence(&b.0))
}

fn verified_release(version: Version, release: GithubRelease) -> Result<Release, Error> {
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == SETUP && a.state == "uploaded")
        .ok_or(Error::Integrity)?;
    let digest = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or(Error::Integrity)?;
    if !(1..=MAX_INSTALLER).contains(&asset.size) {
        return Err(Error::Integrity);
    }
    Ok(Release {
        version,
        size: asset.size,
        digest: digest.to_ascii_lowercase(),
    })
}

fn client(timeout: Duration) -> Result<Client, Error> {
    Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(8))
        .timeout(timeout)
        .user_agent(concat!("PSFlow/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| Error::Network)
}

pub(super) fn check() -> Result<Option<Release>, Error> {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo version");
    check_from(&current)
}

fn check_from(current: &Version) -> Result<Option<Release>, Error> {
    let http = client(Duration::from_secs(20))?;
    let mut candidate: Option<(Version, GithubRelease)> = None;
    for page in 1.. {
        let response = http
            .get(RELEASES)
            .query(&[("per_page", 100), ("page", page)])
            .header("Accept", "application/vnd.github+json")
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| Error::Network)?;
        let has_next = response
            .headers()
            .get("link")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|s| s.contains("rel=\"next\""));
        let releases: Vec<GithubRelease> =
            serde_json::from_reader(response.take(12 * 1024 * 1024)).map_err(|_| Error::Network)?;
        if let Some(found) = newest(current, releases)
            && candidate
                .as_ref()
                .is_none_or(|old| found.0.cmp_precedence(&old.0).is_gt())
        {
            candidate = Some(found);
        }
        if !has_next {
            break;
        }
    }
    candidate.map(|(v, r)| verified_release(v, r)).transpose()
}

pub(super) struct Installer {
    pub release: Release,
    path: TempPath,
}

fn receive(
    mut source: impl Read,
    mut target: impl Write,
    release: &Release,
    mut progress: impl FnMut(u8),
) -> Result<(), Error> {
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    let mut count = 0u64;
    let mut last = 0;
    loop {
        let len = source.read(&mut buf).map_err(|_| Error::Network)?;
        if len == 0 {
            break;
        }
        count += len as u64;
        if count > release.size {
            return Err(Error::Integrity);
        }
        target.write_all(&buf[..len]).map_err(|_| Error::Disk)?;
        hash.update(&buf[..len]);
        let percent = (count * 100 / release.size) as u8;
        if percent != last {
            progress(percent);
            last = percent;
        }
    }
    if count != release.size || format!("{:x}", hash.finalize()) != release.digest {
        return Err(Error::Integrity);
    }
    Ok(())
}

pub(super) fn download(
    release: Release,
    cache: &Path,
    progress: impl FnMut(u8),
) -> Result<Installer, Error> {
    fs::create_dir_all(cache).map_err(|_| Error::Disk)?;
    // A successful installer must outlive the old launcher. Reclaim old handoffs on the next download.
    if let Ok(entries) = fs::read_dir(cache) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("PSFlow-Setup-")
                && name.ends_with(".exe")
                && entry.metadata().ok().is_some_and(|m| {
                    m.is_file()
                        && m.modified()
                            .ok()
                            .and_then(|t| t.elapsed().ok())
                            .is_some_and(|age| age > Duration::from_secs(86400))
                })
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let mut temp = tempfile::Builder::new()
        .prefix("PSFlow-Setup-")
        .suffix(".exe")
        .tempfile_in(cache)
        .map_err(|_| Error::Disk)?;
    let url = format!("{REPO}/releases/download/v{}/{SETUP}", release.version);
    let data = client(Duration::from_secs(600))?
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| Error::Network)?;
    receive(data, temp.as_file_mut(), &release, progress)?;
    temp.as_file().sync_all().map_err(|_| Error::Disk)?;
    Ok(Installer {
        release,
        path: temp.into_temp_path(),
    })
}

impl Installer {
    pub fn run(mut self) -> Result<(), Error> {
        // Deny writes and renames between this verification and Windows opening the executable.
        let file: File = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&self.path)
            .map_err(|_| Error::Disk)?;
        receive(&file, io::sink(), &self.release, |_| {})?;
        Command::new(self.path.as_os_str())
            .args([
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/SP-",
                "/NORESTART",
                "/PSFlowRelaunch=1",
            ])
            .spawn()
            .map_err(|_| Error::Launch)?;
        self.path.disable_cleanup(true);
        Ok(())
    }
}

pub(super) fn feedback_url(version: &str, language: &str, title: &str, prompt: &str) -> Url {
    let body = format!("{prompt}\n\n\n---\nPSFlow {version} | Windows x64 | {language}");
    Url::parse_with_params(
        "https://github.com/lippdev/PSFlow/issues/new",
        [("title", title), ("body", &body)],
    )
    .expect("fixed issue URL")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn metadata(tag: &str, draft: bool, prerelease: bool) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            draft,
            prerelease,
            assets: vec![GithubAsset {
                name: SETUP.into(),
                state: "uploaded".into(),
                size: 3,
                digest: Some(format!("sha256:{:x}", Sha256::digest(b"abc"))),
            }],
        }
    }

    #[test]
    fn release_channel_and_numeric_prerelease_order() {
        let current = Version::parse("0.1.0-beta.2").unwrap();
        let tags = [
            metadata("v0.1.0-beta.10", false, true),
            metadata("v0.2.0", true, false),
            metadata("v0.1.0-beta.9", false, true),
        ];
        assert_eq!(
            newest(&current, tags).unwrap().0.to_string(),
            "0.1.0-beta.10"
        );
        assert!(
            newest(
                &Version::new(0, 1, 0),
                [
                    metadata("v0.2.0-beta.1", false, true),
                    metadata("v0.1.0+build.2", false, false)
                ]
            )
            .is_none()
        );
        assert_eq!(
            newest(&current, [metadata("v0.1.0", false, false)])
                .unwrap()
                .0,
            Version::new(0, 1, 0)
        );
    }

    #[test]
    fn a_promoted_beta_is_offered_on_the_regular_channel_and_stays_on_it() {
        let promoted = Version::parse("0.1.0-beta.3").unwrap();
        let releases = || {
            [
                metadata("v0.1.0-beta.6", false, true),
                metadata("v0.1.0-beta.3", false, false),
            ]
        };
        assert_eq!(
            newest(&Version::new(0, 0, 9), releases()).unwrap().0,
            promoted
        );
        assert!(newest(&promoted, releases()).is_none());
        let hotfix = Version::parse("0.1.0-beta.4").unwrap();
        assert_eq!(
            newest(&promoted, [metadata("v0.1.0-beta.4", false, false)])
                .unwrap()
                .0,
            hotfix
        );
        assert!(newest(&hotfix, releases()).is_none());
        let current = Version::parse("0.1.0-beta.5").unwrap();
        assert_eq!(
            newest(&hotfix, [metadata("v0.1.0-beta.5", false, false)])
                .unwrap()
                .0,
            current
        );
        assert!(newest(&current, releases()).is_none());
        assert_eq!(
            newest(&promoted, [metadata("v0.1.0", false, false)])
                .unwrap()
                .0,
            Version::new(0, 1, 0)
        );
    }

    #[test]
    fn incomplete_or_tampered_downloads_cannot_be_installed() {
        let v = Version::new(1, 0, 0);
        let valid = verified_release(v.clone(), metadata("v1.0.0", false, false)).unwrap();
        let mut percentages = vec![];
        receive(&b"abc"[..], io::sink(), &valid, |p| percentages.push(p)).unwrap();
        assert_eq!(percentages, vec![100]);
        for data in [b"ab".as_slice(), b"abd", b"abcd"] {
            assert_eq!(
                receive(data, io::sink(), &valid, |_| {}),
                Err(Error::Integrity)
            );
        }
        let mut incomplete = metadata("v1.0.0", false, false);
        incomplete.assets[0].digest = None;
        assert!(matches!(
            verified_release(v, incomplete),
            Err(Error::Integrity)
        ));
    }

    #[test]
    fn feedback_opens_only_the_project_issue_form_and_encodes_text() {
        let url = feedback_url("0.1.0-beta.2", "es", "Vídeo & áudio #1", "¿Qué ocurrió?");
        assert_eq!(
            url.as_str().split('?').next(),
            Some("https://github.com/lippdev/PSFlow/issues/new")
        );
        let values: std::collections::HashMap<_, _> = url.query_pairs().collect();
        assert_eq!(values["title"], "Vídeo & áudio #1");
        assert_eq!(
            values["body"],
            "¿Qué ocurrió?\n\n\n---\nPSFlow 0.1.0-beta.2 | Windows x64 | es"
        );
    }

    #[test]
    fn verifies_the_file_again_before_launch_and_cleans_failed_handoffs() {
        let release =
            verified_release(Version::new(1, 0, 0), metadata("v1.0.0", false, false)).unwrap();
        for (payload, expected) in [(b"bad", Error::Integrity), (b"abc", Error::Launch)] {
            let mut temp = tempfile::Builder::new().suffix(".exe").tempfile().unwrap();
            temp.write_all(payload).unwrap();
            let path = temp.into_temp_path();
            let original = path.to_path_buf();
            assert_eq!(
                Installer {
                    release: release.clone(),
                    path
                }
                .run(),
                Err(expected)
            );
            assert!(!original.exists());
        }
    }

    #[test]
    #[ignore = "uses the live public release feed and downloads its installer"]
    fn public_beta_update_downloads_into_a_disposable_cache() {
        let release = check_from(&Version::parse("0.1.0-beta.1").unwrap())
            .unwrap()
            .expect("published beta");
        let cache = tempfile::tempdir().unwrap();
        let mut progress = Vec::new();
        let installer = download(release, cache.path(), |percent| progress.push(percent)).unwrap();
        assert_eq!(progress.last(), Some(&100));
        assert!(progress.windows(2).all(|p| p[0] < p[1]));
        let mut header = [0; 2];
        File::open(&installer.path)
            .unwrap()
            .read_exact(&mut header)
            .unwrap();
        assert_eq!(&header, b"MZ");
        drop(installer);
        assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 0);
    }
}
