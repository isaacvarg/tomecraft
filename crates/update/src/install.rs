//! How this copy was installed, and the steps that update it.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::{RELEASES_PAGE, Release};

/// How this copy of Tomecraft was installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Install {
    /// An AppImage, at `path`. It can replace itself with a newer one.
    AppImage { path: PathBuf },
    /// From the Nix flake.
    Nix { via: NixVia },
    /// A system package (the .deb), under /usr.
    Deb,
    /// Built from a checkout, or something else this doesn't recognise.
    Source { exe: PathBuf },
}

/// Where a Nix install lives, which decides how it's upgraded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NixVia {
    /// `nix profile add`: in the user's own profile.
    Profile,
    /// A NixOS or Home Manager configuration.
    Configuration,
    /// `nix run`, `nix shell` or a `result` link.
    Other,
}

impl Install {
    /// A short description, e.g. "AppImage" or "Nix profile".
    pub fn label(&self) -> &'static str {
        match self {
            Install::AppImage { .. } => "AppImage",
            Install::Nix { via: NixVia::Profile } => "Nix profile",
            Install::Nix { via: NixVia::Configuration } => "NixOS or Home Manager configuration",
            Install::Nix { via: NixVia::Other } => "Nix (nix run)",
            Install::Deb => "Debian package",
            Install::Source { .. } => "built from source",
        }
    }
}

/// Which Tomecraft program is asking: they're packaged separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    /// The desktop app.
    App,
    /// The `tomecraft` command-line tool.
    Cli,
}

impl Program {
    /// The flake package, which is also its name in a Nix profile.
    fn nix_package(self) -> &'static str {
        match self {
            Program::App => "tomecraft",
            Program::Cli => "tomecraft-cli",
        }
    }

    /// `nix run` target.
    fn nix_run(self) -> &'static str {
        match self {
            Program::App => "nix run github:isaacvarg/tomecraft --refresh",
            Program::Cli => "nix run github:isaacvarg/tomecraft#cli --refresh -- --help",
        }
    }
}

/// The places that say how Tomecraft was installed. [`Places::from_env`]
/// reads them from the running system; tests make their own.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// `$APPIMAGE`: the AppImage file, set by the AppImage runtime.
    pub appimage: Option<PathBuf>,
    /// `$APPDIR`: where the running AppImage is mounted.
    pub appdir: Option<PathBuf>,
    /// Nix profiles to look for Tomecraft in, and what finding it there means.
    pub nix_profiles: Vec<(NixVia, PathBuf)>,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let mut nix_profiles = Vec::new();
        if let Some(home) = var("HOME") {
            nix_profiles.push((NixVia::Profile, home.join(".nix-profile")));
            nix_profiles.push((NixVia::Profile, home.join(".local/state/nix/profile")));
            // Home Manager without useUserPackages.
            nix_profiles.push((NixVia::Configuration, home.join(".local/state/home-manager/home-path")));
        }
        if let Some(state) = var("XDG_STATE_HOME") {
            nix_profiles.push((NixVia::Profile, state.join("nix/profile")));
        }
        nix_profiles.push((NixVia::Configuration, PathBuf::from("/run/current-system/sw")));
        if let Some(user) = var("USER") {
            // users.users.<name>.packages, and Home Manager with useUserPackages.
            nix_profiles.push((NixVia::Configuration, Path::new("/etc/profiles/per-user").join(user)));
        }
        Places { appimage: var("APPIMAGE"), appdir: var("APPDIR"), nix_profiles }
    }
}

/// How the program at `exe` (usually `std::env::current_exe()`) was installed.
pub fn detect(exe: &Path, places: &Places) -> Install {
    if let Some(appimage) = &places.appimage {
        // $APPIMAGE can leak into programs an AppImage starts, so also check
        // that this program is the one inside it.
        let inside = places.appdir.as_ref().is_none_or(|dir| exe.starts_with(dir));
        if inside && appimage.is_file() {
            return Install::AppImage { path: appimage.clone() };
        }
    }
    if let Some(root) = nix_store_root(exe) {
        let via = places
            .nix_profiles
            .iter()
            .find(|(_, profile)| profile_contains(profile, &root))
            .map_or(NixVia::Other, |(via, _)| *via);
        return Install::Nix { via };
    }
    if exe.starts_with("/usr") {
        return Install::Deb;
    }
    Install::Source { exe: exe.to_path_buf() }
}

/// `/nix/store/<hash>-<name>` for a path inside the Nix store.
fn nix_store_root(path: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    let root: PathBuf = parts.by_ref().take(4).collect();
    let mut expected = root.components();
    let is_store = matches!(
        (expected.next(), expected.next(), expected.next(), expected.next()),
        (Some(Component::RootDir), Some(Component::Normal(n)), Some(Component::Normal(s)), Some(Component::Normal(_)))
            if n == "nix" && s == "store"
    );
    is_store.then_some(root)
}

/// Whether the Nix profile at `profile` links to the store path `root`, by
/// following its `bin/` links to the programs `root` provides.
fn profile_contains(profile: &Path, root: &Path) -> bool {
    let Ok(programs) = std::fs::read_dir(root.join("bin")) else { return false };
    programs.flatten().any(|program| {
        std::fs::canonicalize(profile.join("bin").join(program.file_name()))
            .is_ok_and(|target| target.starts_with(root))
    })
}

/// What to do to update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Steps {
    /// Tomecraft can download and install the update itself.
    pub automatic: bool,
    /// One or two sentences on what to do.
    pub summary: String,
    /// A file to download first, if any.
    pub download: Option<String>,
    /// Commands to run, in order.
    pub commands: Vec<String>,
}

/// How `program`, installed as `install`, is updated. With `release`, the
/// steps point at its files; without, at the releases page.
pub fn steps(install: &Install, program: Program, release: Option<&Release>) -> Steps {
    let manual = |summary: &str, download: Option<String>, commands: &[&str]| Steps {
        automatic: false,
        summary: summary.to_string(),
        download,
        commands: commands.iter().map(|c| c.to_string()).collect(),
    };
    match install {
        Install::AppImage { path } => Steps {
            automatic: true,
            summary: format!(
                "Tomecraft downloads the new AppImage, checks it, and puts it in place of {}.",
                path.display()
            ),
            download: release.and_then(|r| r.asset_for_this_machine(".AppImage")).map(|a| a.url.clone()),
            commands: Vec::new(),
        },
        Install::Deb => {
            let deb = release.and_then(|r| r.asset_for_this_machine(".deb"));
            let install = deb.map_or_else(|| "sudo apt install ./Tomecraft_<version>_<arch>.deb".to_string(), |d| {
                format!("sudo apt install ./{}", d.name)
            });
            Steps {
                automatic: false,
                summary: "Download the new .deb, then install it over this one.".to_string(),
                download: Some(deb.map_or_else(|| RELEASES_PAGE.to_string(), |d| d.url.clone())),
                commands: vec![install],
            }
        }
        Install::Nix { via: NixVia::Profile } => manual(
            "Upgrade it in your Nix profile.",
            None,
            &[&format!("nix profile upgrade {}", program.nix_package())],
        ),
        Install::Nix { via: NixVia::Configuration } => manual(
            "In the folder of the flake your system is built from, update the tomecraft input, then rebuild. \
             (With standalone Home Manager, run home-manager switch --flake . instead.)",
            None,
            &["nix flake update tomecraft", "sudo nixos-rebuild switch --flake ."],
        ),
        Install::Nix { via: NixVia::Other } => {
            manual("Run the latest version straight from the flake.", None, &[program.nix_run()])
        }
        Install::Source { .. } => manual(
            "Pull the latest code in your checkout and build again.",
            None,
            match program {
                Program::App => &["git pull", "cargo tauri build"],
                Program::Cli => &["git pull", "cargo build --release -p tomecraft-cli"],
            },
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::Asset;

    fn places() -> Places {
        Places::default()
    }

    #[test]
    fn finds_an_appimage() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Tomecraft.AppImage");
        std::fs::write(&file, b"").unwrap();
        let p = Places { appimage: Some(file.clone()), appdir: Some("/tmp/.mount_TomecrXYZ".into()), ..places() };
        assert_eq!(
            detect(Path::new("/tmp/.mount_TomecrXYZ/usr/bin/tomecraft-app"), &p),
            Install::AppImage { path: file }
        );
        // A program started from inside an AppImage inherits $APPIMAGE.
        assert_eq!(detect(Path::new("/usr/bin/tomecraft-app"), &p), Install::Deb);
    }

    #[test]
    fn finds_system_packages_and_checkouts() {
        assert_eq!(detect(Path::new("/usr/bin/tomecraft-app"), &places()), Install::Deb);
        let exe = Path::new("/home/me/tomecraft/target/release/tomecraft");
        assert_eq!(detect(exe, &places()), Install::Source { exe: exe.into() });
    }

    #[test]
    fn tells_nix_installs_apart_by_profile() {
        // A fake store path with a program, and profiles linking to it.
        let dir = tempfile::tempdir().unwrap();
        let fake_root = dir.path().join("store/abc-tomecraft-0.1.0");
        std::fs::create_dir_all(fake_root.join("bin")).unwrap();
        std::fs::write(fake_root.join("bin/tomecraft-app"), b"").unwrap();
        let profile = dir.path().join("profile");
        std::fs::create_dir_all(profile.join("bin")).unwrap();
        symlink(fake_root.join("bin/tomecraft-app"), profile.join("bin/tomecraft-app")).unwrap();
        let elsewhere = dir.path().join("other-profile");
        std::fs::create_dir_all(elsewhere.join("bin")).unwrap();

        let root = std::fs::canonicalize(&fake_root).unwrap();
        assert!(profile_contains(&profile, &root));
        assert!(!profile_contains(&elsewhere, &root));

        let exe = Path::new("/nix/store/abc-tomecraft-0.1.0/bin/.tomecraft-app-wrapped");
        assert_eq!(nix_store_root(exe), Some(PathBuf::from("/nix/store/abc-tomecraft-0.1.0")));
        assert_eq!(nix_store_root(Path::new("/nix/store")), None);
        assert_eq!(nix_store_root(Path::new("/usr/bin/tomecraft")), None);
        assert_eq!(detect(exe, &places()), Install::Nix { via: NixVia::Other });
    }

    #[test]
    fn steps_point_at_this_machines_files() {
        let arch = match std::env::consts::ARCH {
            "x86_64" => "amd64",
            "aarch64" => "arm64",
            _ => return,
        };
        let deb = format!("Tomecraft_0.2.0_{arch}.deb");
        let release = Release {
            version: "0.2.0".into(),
            url: "https://github.com/isaacvarg/tomecraft/releases/tag/v0.2.0".into(),
            notes: String::new(),
            published: None,
            assets: vec![Asset { name: deb.clone(), url: format!("https://example.invalid/{deb}"), size: 1 }],
        };
        let s = steps(&Install::Deb, Program::App, Some(&release));
        assert!(!s.automatic);
        assert_eq!(s.download.as_deref(), Some(format!("https://example.invalid/{deb}").as_str()));
        assert_eq!(s.commands, vec![format!("sudo apt install ./{deb}")]);
        assert_eq!(steps(&Install::Deb, Program::App, None).download.as_deref(), Some(RELEASES_PAGE));

        let s = steps(&Install::Nix { via: NixVia::Profile }, Program::Cli, None);
        assert_eq!(s.commands, vec!["nix profile upgrade tomecraft-cli"]);
        let s = steps(&Install::AppImage { path: "/apps/Tomecraft.AppImage".into() }, Program::App, None);
        assert!(s.automatic && s.summary.contains("/apps/Tomecraft.AppImage"));
    }
}
