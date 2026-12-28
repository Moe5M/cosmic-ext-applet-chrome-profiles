// SPDX-License-Identifier: GPL-3.0-only

//! Locating Google Chrome (or Chromium), reading its profile list and
//! launching windows in new or existing profiles.

use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A detected Chrome/Chromium installation.
#[derive(Debug, Clone)]
pub struct Chrome {
    pub kind: Kind,
    /// Chrome's `User Data` directory (holds `Local State` and `Profile N`).
    pub data_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Installed as a Flatpak app, started with `flatpak run <app_id>`.
    Flatpak { app_id: String },
    /// Distribution package or snap, started by executable name/path.
    Native { bin: String },
}

/// One entry of Chrome's profile list (`Local State` → `profile.info_cache`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Chrome's directory key, e.g. `Default` or `Profile 4`.
    pub dir: String,
    /// Display name shown in the menu.
    pub name: String,
    /// ARGB fill colour Chrome picked for the default avatar.
    pub color: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct LocalState {
    profile: Option<LocalStateProfile>,
}

#[derive(Debug, Deserialize)]
struct LocalStateProfile {
    #[serde(default)]
    info_cache: HashMap<String, ProfileInfo>,
    profiles_order: Option<Vec<String>>,
    last_used: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProfileInfo {
    name: Option<String>,
    gaia_name: Option<String>,
    default_avatar_fill_color: Option<i64>,
    is_ephemeral: Option<bool>,
}

impl Chrome {
    /// Reads the `Local State` file and returns the profiles Chrome knows
    /// about, ordered like Chrome's own profile picker.
    pub fn profiles(&self) -> Vec<Profile> {
        let Some(profile_section) = self.local_state().and_then(|s| s.profile) else {
            return Vec::new();
        };

        let mut ordered: Vec<String> = Vec::new();
        if let Some(order) = &profile_section.profiles_order {
            for dir in order {
                if profile_section.info_cache.contains_key(dir) && !ordered.contains(dir) {
                    ordered.push(dir.clone());
                }
            }
        }
        let mut rest: Vec<&String> = profile_section
            .info_cache
            .keys()
            .filter(|dir| !ordered.contains(dir))
            .collect();
        rest.sort();
        ordered.extend(rest.into_iter().cloned());

        ordered
            .into_iter()
            .filter_map(|dir| {
                let info = profile_section.info_cache.get(&dir)?;
                // Skip guest and temporary profiles, and stale cache entries
                // whose folder no longer exists on disk.
                if dir == "Guest Profile" || info.is_ephemeral == Some(true) {
                    return None;
                }
                if !self.data_dir.join(&dir).is_dir() {
                    return None;
                }
                let name = info
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .or_else(|| {
                        info.gaia_name
                            .as_deref()
                            .map(str::trim)
                            .filter(|n| !n.is_empty())
                    })
                    .unwrap_or(&dir)
                    .to_owned();
                Some(Profile {
                    dir,
                    name,
                    color: info.default_avatar_fill_color.map(|c| c as u32),
                })
            })
            .collect()
    }

    /// The directory key of the profile Chrome used most recently.
    pub fn last_used(&self) -> Option<String> {
        self.local_state()?.profile?.last_used
    }

    /// The directory key for the next profile Chrome should create
    /// (`Profile 1`, `Profile 2`, … — the first one not in use).
    pub fn next_profile_dir(&self) -> String {
        let mut used: HashSet<String> = HashSet::new();
        if let Some(profile_section) = self.local_state().and_then(|s| s.profile) {
            used.extend(profile_section.info_cache.into_keys());
        }
        if let Ok(entries) = std::fs::read_dir(&self.data_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    used.insert(name.to_owned());
                }
            }
        }
        (1u32..)
            .map(|n| format!("Profile {n}"))
            .find(|dir| !used.contains(dir))
            .expect("an unused profile directory exists")
    }

    /// Launches a Chrome window with the given extra command line arguments.
    pub fn launch(&self, extra_args: &[&str]) -> Result<(), String> {
        match &self.kind {
            Kind::Flatpak { app_id } => {
                let mut args = vec!["run".to_owned(), app_id.clone()];
                args.extend(extra_args.iter().map(|a| (*a).to_owned()));
                spawn_host("flatpak", &args)
            }
            Kind::Native { bin } => {
                let args: Vec<String> = extra_args.iter().map(|a| (*a).to_owned()).collect();
                spawn_host(bin, &args)
            }
        }
    }

    /// Opens a window in the profile with directory key `dir`.
    pub fn open_profile(&self, dir: &str) -> Result<(), String> {
        self.launch(&[&format!("--profile-directory={dir}")])
    }

    /// Opens a window in a brand new profile; Chrome creates the profile
    /// directory on first use.
    pub fn open_new_profile(&self) -> Result<(), String> {
        let dir = self.next_profile_dir();
        self.open_profile(&dir)
    }

    /// Asks Chrome to close all of its windows.
    pub fn quit(&self) -> Result<(), String> {
        match &self.kind {
            Kind::Flatpak { app_id } => spawn_host("flatpak", &["kill".to_owned(), app_id.clone()]),
            Kind::Native { bin } => {
                let name = Path::new(bin)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(bin.as_str())
                    .to_owned();
                spawn_host("pkill", &["-x".to_owned(), name])
            }
        }
    }

    fn local_state(&self) -> Option<LocalState> {
        let text = std::fs::read_to_string(self.data_dir.join("Local State")).ok()?;
        serde_json::from_str(&text).ok()
    }
}

/// Finds the Chrome installation to talk to. Flatpak Google Chrome wins
/// because that is what COSMIC's own dock lists as "Google Chrome".
pub fn detect() -> Option<Chrome> {
    let home = PathBuf::from(std::env::var_os("HOME")?);

    let mut candidates: Vec<Chrome> = Vec::new();

    let flatpak_chrome = home.join(".var/app/com.google.Chrome/config/google-chrome");
    if flatpak_chrome.join("Local State").is_file() {
        candidates.push(Chrome {
            kind: Kind::Flatpak {
                app_id: "com.google.Chrome".to_owned(),
            },
            data_dir: flatpak_chrome,
        });
    }

    let native_chrome = home.join(".config/google-chrome");
    if native_chrome.join("Local State").is_file() {
        let bin = ["google-chrome-stable", "google-chrome"]
            .into_iter()
            .find(|b| executable_exists(b))
            .unwrap_or("google-chrome");
        candidates.push(Chrome {
            kind: Kind::Native { bin: bin.to_owned() },
            data_dir: native_chrome,
        });
    }

    let flatpak_chromium = home.join(".var/app/org.chromium.Chromium/config/chromium");
    if flatpak_chromium.join("Local State").is_file() {
        candidates.push(Chrome {
            kind: Kind::Flatpak {
                app_id: "org.chromium.Chromium".to_owned(),
            },
            data_dir: flatpak_chromium,
        });
    }

    let snap_chromium = home.join("snap/chromium/common/chromium");
    if snap_chromium.join("Local State").is_file() {
        candidates.push(Chrome {
            kind: Kind::Native {
                bin: "/snap/bin/chromium".to_owned(),
            },
            data_dir: snap_chromium,
        });
    }

    let native_chromium = home.join(".config/chromium");
    if native_chromium.join("Local State").is_file() {
        let bin = ["chromium", "chromium-browser"]
            .into_iter()
            .find(|b| executable_exists(b))
            .unwrap_or("chromium");
        candidates.push(Chrome {
            kind: Kind::Native { bin: bin.to_owned() },
            data_dir: native_chromium,
        });
    }

    candidates.into_iter().next()
}

fn executable_exists(name: &str) -> bool {
    if name.contains('/') {
        return Path::new(name).is_file();
    }
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| dir.join(name).is_file())
}

/// Whether this process runs inside a Flatpak sandbox.
fn inside_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

/// Runs a program on the host. Inside a Flatpak sandbox the applet has to
/// ask `flatpak-spawn --host` to start host programs such as `flatpak`.
fn spawn_host(program: &str, args: &[String]) -> Result<(), String> {
    let mut command = if inside_flatpak() {
        let mut c = Command::new("flatpak-spawn");
        c.arg("--host").arg(program);
        c
    } else {
        Command::new(program)
    };
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|err| format!("Could not run {program}: {err}"))?;
    // Reap the child so the long-lived applet does not collect zombies.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_profiles_in_chrome_order() {
        let dir = std::env::temp_dir().join(format!("chrome-profiles-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Profile 4")).unwrap();
        std::fs::create_dir_all(dir.join("Profile 5")).unwrap();
        std::fs::write(
            dir.join("Local State"),
            r#"{
                "profile": {
                    "profiles_order": ["Profile 5", "Profile 4"],
                    "last_used": "Profile 4",
                    "info_cache": {
                        "Profile 4": {"name": "Moe", "default_avatar_fill_color": -15391981},
                        "Profile 5": {"name": "Komeil"},
                        "Profile 6": {"name": "Deleted"}
                    }
                }
            }"#,
        )
        .unwrap();
        let chrome = Chrome {
            kind: Kind::Native {
                bin: "google-chrome".into(),
            },
            data_dir: dir.clone(),
        };
        let profiles = chrome.profiles();
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].dir, "Profile 5");
        assert_eq!(profiles[0].name, "Komeil");
        assert_eq!(profiles[1].dir, "Profile 4");
        assert_eq!(profiles[1].name, "Moe");
        assert_eq!(profiles[1].color, Some(-15391981i64 as u32));

        // Next free profile number is 1 because Chrome skipped it.
        assert_eq!(chrome.next_profile_dir(), "Profile 1");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
