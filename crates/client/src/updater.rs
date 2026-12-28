//! Only packaged desktop builds opt in. Keep network and filesystem work off the render thread.
use rift_update_signature::{MAX_SIGNATURE_BYTES, verify};
use self_update::{Checksum, Download, Error, Release, ReleaseAsset, Result, backends::github::Update};
use std::{
    thread::{self, JoinHandle},
    time::Duration,
};

const CURRENT: Option<&str> = option_env!("RIFTWARD_UPDATE_VERSION");

#[cfg(target_os = "macos")]
const ASSET: &str = "Riftward-macos-universal.app.zip";
#[cfg(target_os = "windows")]
const ASSET: &str = "Riftward-windows-x86_64.exe";
const SUMS: &str = "SHA256SUMS";
const SIGNATURE: &str = "SHA256SUMS.sig";
const PUBLIC_KEY: &str = include_str!("../update-rfc10073.pub");

fn select(assets: &[ReleaseAsset]) -> Option<ReleaseAsset> {
    assets.iter().find(|asset| asset.name() == ASSET).cloned()
}

fn available(current: &str, release: &Release) -> Result<bool> {
    Ok(self_update::version::bump_is_greater(current, release.version())?
        && select(release.assets()).is_some()
        && [SUMS, SIGNATURE].iter().all(|name| release.assets().iter().any(|a| a.name() == *name)))
}

fn github(current: &str) -> self_update::backends::github::UpdateBuilder {
    let mut builder = Update::configure();
    builder
        .repo_owner("johannesbremer")
        .repo_name("riftward")
        .current_version(current)
        .bin_name("riftward")
        .asset_matcher(select)
        .check_install_path_writable(true)
        .unattended();
    #[cfg(target_os = "macos")]
    builder.bundle_path_in_archive("Riftward.app").verify_binary(|app| {
        let status = std::process::Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "--all-architectures"])
            .arg(app)
            .status()?;
        if !status.success() {
            return Err(self_update::Error::verification_rejected("Invalid Riftward app signature"));
        }
        Ok(())
    });
    builder
}

// Authenticate the exact bytes used for selection. Never re-fetch a mutable sums file
// between signature verification and the updater's pre-extraction checksum check.
fn signed_checksum(key: &str, tag: &str, sums: &[u8], signature: &[u8]) -> Result<Checksum> {
    verify(key, sums, signature).map_err(|_| Error::verification_rejected("Invalid RFC 10073 signature"))?;
    let text =
        std::str::from_utf8(sums).map_err(|_| Error::verification_rejected("Invalid update manifest"))?;
    if !text.starts_with(&format!("# Riftward {tag}\n")) {
        return Err(Error::verification_rejected("Release tag does not match signed manifest"));
    }
    Checksum::from_sums_file(text, ASSET)
}

fn install(current: &str, tag: &str) -> Result<()> {
    let download = |name: &str, limit| -> Result<Vec<u8>> {
        let url = format!("https://github.com/johannesbremer/riftward/releases/download/{tag}/{name}");
        let mut bytes = Vec::new();
        Download::from_url(url)
            .timeout(Duration::from_secs(30))
            .max_download_size(limit)
            .download_to(&mut bytes)?;
        Ok(bytes)
    };
    let checksum = signed_checksum(
        PUBLIC_KEY,
        tag,
        &download(SUMS, 16384)?,
        &download(SIGNATURE, MAX_SIGNATURE_BYTES)?,
    )?;
    github(current)
        .release_tag(tag)
        .verify_checksum(checksum)
        .timeout(Duration::from_secs(300))
        .build()?
        .update()?;
    Ok(())
}

fn check(current: &str) -> Result<Option<String>> {
    let releases = github(current).timeout(Duration::from_secs(10)).build()?.get_latest_release()?;
    if let Some(release) = releases.latest()
        && available(current, release)?
    {
        return Ok(Some(format!("v{}", release.version())));
    }
    Ok(None)
}

#[derive(Default)]
pub enum Updater {
    #[default]
    Idle,
    Checking(JoinHandle<Result<Option<String>>>),
    UpToDate,
    CheckFailed,
    Available(String),
    Installing(String, JoinHandle<Result<()>>),
    Failed(String),
    RestartRequired,
}

impl Updater {
    pub fn start() -> Self {
        match CURRENT {
            Some(current) => Self::Checking(thread::spawn(move || check(current))),
            None => Self::Idle,
        }
    }

    pub fn check_again(&mut self) {
        if matches!(self, Self::UpToDate | Self::CheckFailed) {
            *self = Self::start();
        }
    }

    pub fn install(&mut self) {
        if let Self::Available(tag) | Self::Failed(tag) = self {
            let tag = tag.clone();
            let Some(current) = CURRENT else { return };
            *self = Self::Installing(tag.clone(), thread::spawn(move || install(current, &tag)));
        }
    }

    pub fn poll(&mut self) {
        match self {
            Self::Checking(job) if job.is_finished() => {
                let Self::Checking(job) = std::mem::take(self) else { unreachable!() };
                match job.join() {
                    Ok(Ok(Some(tag))) => *self = Self::Available(tag),
                    Ok(Ok(None)) => *self = Self::UpToDate,
                    error => {
                        bevy::log::warn!("Update check failed: {error:?}");
                        *self = Self::CheckFailed;
                    }
                }
            }
            Self::Installing(_, job) if job.is_finished() => {
                let Self::Installing(tag, job) = std::mem::take(self) else { unreachable!() };
                match job.join() {
                    Ok(Ok(())) => {
                        *self = Self::RestartRequired;
                        let error = self_update::restart::restart().unwrap_err();
                        bevy::log::warn!("Restart manually: {error}");
                    }
                    error => {
                        bevy::log::warn!("Update failed: {error:?}");
                        *self = Self::Failed(tag);
                    }
                }
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use self_update::ReleaseBuilder;

    #[test]
    fn only_offer_newer_complete_platform_releases() {
        let release = |names: &[&str]| {
            ReleaseBuilder::new()
                .version("0.1.10")
                .assets(names.iter().map(|name| ReleaseAsset::new(*name, "https://example.com")))
                .build()
                .unwrap()
        };
        let complete = release(&[ASSET, SUMS, SIGNATURE]);
        assert!(available("0.1.9", &complete).unwrap());
        assert!(!available("0.1.10", &complete).unwrap());
        assert!(!available("0.1.11", &complete).unwrap());
        assert!(!available("0.1.9", &release(&[ASSET, SUMS])).unwrap());
        assert!(!available("0.1.9", &release(&[ASSET, SIGNATURE])).unwrap());
        assert!(
            !available("0.1.9", &release(&[SUMS, SIGNATURE, "Riftward-web.zip", &format!("{ASSET}.bak")]))
                .unwrap()
        );
    }

    #[test]
    fn signatures_bind_the_version_and_platform_digest() {
        use rift_update_signature::{SUITE, encode_public_key};
        let (public, secret) = SUITE.keygen().unwrap();
        let key = encode_public_key(&public);
        let sign = |bytes: &[u8]| SUITE.rfc10073_sign(&secret, bytes, b"").unwrap();
        let tag = "v0.1.10";
        let digest = "a".repeat(64);
        let mut sums = format!("# Riftward {tag}\n{digest}  {ASSET}\n").into_bytes();
        let signature = sign(&sums);
        assert!(
            matches!(signed_checksum(&key, tag, &sums, &signature), Ok(Checksum::Sha256(hash)) if hash == digest)
        );
        assert!(signed_checksum(PUBLIC_KEY, tag, &sums, &signature).is_err());
        assert!(signed_checksum(&key, "v0.1.11", &sums, &signature).is_err());
        assert!(signed_checksum(&key, tag, &sums, &signature[..signature.len() - 1]).is_err());
        let other = format!("# Riftward {tag}\n{digest}  Riftward-web.zip\n");
        assert!(signed_checksum(&key, tag, other.as_bytes(), &sign(other.as_bytes())).is_err());
        sums.push(b' ');
        assert!(signed_checksum(&key, tag, &sums, &signature).is_err());
    }

    #[test]
    fn check_results_distinguish_offline_from_current_and_install_errors_allow_retry() {
        let mut updater = Updater::Checking(thread::spawn(|| Err(std::io::Error::other("offline").into())));
        while matches!(updater, Updater::Checking(_)) {
            updater.poll();
            thread::yield_now();
        }
        assert!(matches!(updater, Updater::CheckFailed));
        updater = Updater::Checking(thread::spawn(|| Ok(None)));
        while matches!(updater, Updater::Checking(_)) {
            updater.poll();
            thread::yield_now();
        }
        assert!(matches!(updater, Updater::UpToDate));
        updater = Updater::Installing(
            "v0.1.10".into(),
            thread::spawn(|| Err(std::io::Error::other("read-only").into())),
        );
        while matches!(updater, Updater::Installing(..)) {
            updater.poll();
            thread::yield_now();
        }
        assert!(matches!(updater, Updater::Failed(tag) if tag == "v0.1.10"));
    }
}
