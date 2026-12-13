//! Replacing a running AppImage with a newer release.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

use sha2::{Digest, Sha256};

use crate::{
    Error, Release,
    release::{CHECKSUMS, agent, network_error},
};

/// Download `release`'s AppImage for this machine, check it against the
/// release's SHA256SUMS, and put it in place of the AppImage at `target`.
/// `progress` hears the bytes downloaded so far and the total, if known.
///
/// The running program keeps working: it was started from the old file, which
/// stays readable until it exits. Start the new one with [`relaunch_command`].
pub fn install_appimage(release: &Release, target: &Path, progress: impl FnMut(u64, Option<u64>)) -> Result<(), Error> {
    let asset = release
        .asset_for_this_machine(".AppImage")
        .ok_or_else(|| Error::new(format!("Release {} has no AppImage for this computer.", release.version)))?;
    let sums = release
        .asset(CHECKSUMS)
        .ok_or_else(|| Error::new(format!("Release {} has no checksums, so its AppImage can't be checked.", release.version)))?;

    let sums = agent(Some(std::time::Duration::from_secs(30)))
        .get(&sums.url)
        .call()
        .map_err(network_error)?
        .body_mut()
        .read_to_string()
        .map_err(network_error)?;
    let expected = checksum_for(&sums, &asset.name)
        .ok_or_else(|| Error::new(format!("The checksums don't list {}.", asset.name)))?;

    let mut response = agent(None).get(&asset.url).call().map_err(network_error)?;
    let total = response.body().content_length().or(Some(asset.size).filter(|&s| s > 0));
    let mut body = response.body_mut().as_reader();
    replace_verified(&mut body, total, &expected, target, progress)
}

/// The checksum `sha256sum` listed for `name`, in lowercase hex.
fn checksum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        // sha256sum marks binary-mode files with a '*'.
        let file = file.trim_start().trim_start_matches('*');
        (file == name && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

/// Write `body` next to `target`, and if its SHA-256 is `expected`, make it
/// executable and move it over `target`. Nothing changes if anything fails.
fn replace_verified(
    body: &mut impl Read,
    total: Option<u64>,
    expected: &str,
    target: &Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<(), Error> {
    let dir = target.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = target.file_name().ok_or_else(|| Error::new(format!("{} isn't a file.", target.display())))?;
    let partial = dir.join(format!(".{}.download", name.to_string_lossy()));

    let result = (|| {
        let mut file = File::create(&partial).map_err(|e| cant_write(dir, e))?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0; 64 * 1024];
        let mut done = 0u64;
        progress(0, total);
        loop {
            let n = match body.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(Error::new(format!("The download stopped: {e}"))),
            };
            hasher.update(&buf[..n]);
            file.write_all(&buf[..n]).map_err(|e| cant_write(dir, e))?;
            done += n as u64;
            progress(done, total);
        }
        let actual = hex(&hasher.finalize());
        if actual != expected {
            return Err(Error::new("The download doesn't match its checksum, so it wasn't installed. Try again."));
        }
        file.sync_all()?;
        // Keep the old file's permissions, and make sure it can run.
        let mode = fs::metadata(target).map(|m| m.permissions().mode()).unwrap_or(0o755) | 0o111;
        fs::set_permissions(&partial, fs::Permissions::from_mode(mode))?;
        fs::rename(&partial, target).map_err(|e| cant_write(dir, e))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

fn cant_write(dir: &Path, e: io::Error) -> Error {
    if e.kind() == io::ErrorKind::PermissionDenied {
        Error::new(format!("Tomecraft can't write to {}, so it can't update itself there.", dir.display()))
    } else {
        Error::new(format!("Couldn't save the update in {}: {e}", dir.display()))
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A command that starts the AppImage at `appimage` afresh. It leaves out the
/// settings the running AppImage made for itself, which point inside its own
/// mount and would be gone once it exits.
pub fn relaunch_command(appimage: &Path) -> Command {
    let mut cmd = Command::new(appimage);
    let appdir: Option<PathBuf> = std::env::var_os("APPDIR").map(PathBuf::from);
    for (key, value) in std::env::vars_os() {
        let points_inside = appdir
            .as_ref()
            .is_some_and(|dir| !dir.as_os_str().is_empty() && value.to_string_lossy().contains(&*dir.to_string_lossy()));
        let runtime = ["APPIMAGE", "APPDIR", "ARGV0", "OWD"].iter().any(|k| key == *k);
        if points_inside || runtime {
            cmd.env_remove(key);
        }
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO_SHA256: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    #[test]
    fn reads_sha256sums() {
        let sums = format!(
            "{HELLO_SHA256}  Tomecraft_0.2.0_amd64.AppImage\n{}  *Tomecraft_0.2.0_amd64.deb\n",
            "A".repeat(64)
        );
        assert_eq!(checksum_for(&sums, "Tomecraft_0.2.0_amd64.AppImage").as_deref(), Some(HELLO_SHA256));
        assert_eq!(checksum_for(&sums, "Tomecraft_0.2.0_amd64.deb"), Some("a".repeat(64)));
        assert_eq!(checksum_for(&sums, "Tomecraft_0.2.0_arm64.deb"), None);
    }

    #[test]
    fn replaces_the_file_when_the_checksum_matches() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Tomecraft.AppImage");
        fs::write(&target, b"old").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o750)).unwrap();

        let mut seen = Vec::new();
        replace_verified(&mut &b"hello"[..], Some(5), HELLO_SHA256, &target, |d, t| seen.push((d, t))).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"hello");
        assert_eq!(fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o751);
        assert_eq!(seen.first(), Some(&(0, Some(5))));
        assert_eq!(seen.last(), Some(&(5, Some(5))));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "no download left behind");
    }

    #[test]
    fn keeps_the_old_file_when_the_checksum_differs() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Tomecraft.AppImage");
        fs::write(&target, b"old").unwrap();
        let err = replace_verified(&mut &b"tampered"[..], None, HELLO_SHA256, &target, |_, _| {}).unwrap_err();
        assert!(err.to_string().contains("checksum"));
        assert_eq!(fs::read(&target).unwrap(), b"old");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "no download left behind");
    }
}
