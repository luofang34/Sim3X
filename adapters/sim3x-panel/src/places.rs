//! Where a host finds the unit's navigation data on its computer, and keeps what is the
//! unit's own.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sim3x_navdata::cycles_in_force_blocking;

/// The directories with navigation data and charts this computer has, the most trusted
/// first: the user's own, the one this workspace prepares for the tablet, and of the cycles
/// built beside it the one in force `now` with its corrections, or the last one that was.
#[must_use]
pub fn navigation_data(now: SystemTime) -> Vec<PathBuf> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut directories: Vec<PathBuf> = unit_folder("navdata").into_iter().collect();
    directories.push(workspace.join("target/ipad-bundle-resources"));
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let since = now.duration_since(UNIX_EPOCH);
    let utc_s = since.map_or(0, |since| since.as_secs().cast_signed());
    let cycles = home.map(|home| home.join("Flightbag/dist/cycles"));
    directories.extend(
        cycles
            .into_iter()
            .flat_map(|cycles| cycles_in_force_blocking(&cycles, utc_s)),
    );
    directories.retain(|directory| directory.is_dir());
    directories
}

/// The folder `name` among what programs keep for this user, such as that for the memory
/// and the card of a unit. None when the user has no such place.
#[must_use]
pub fn unit_folder(name: &str) -> Option<PathBuf> {
    let variable = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let data = if cfg!(target_os = "macos") {
        PathBuf::from(variable("HOME")?).join("Library/Application Support")
    } else if cfg!(target_os = "windows") {
        PathBuf::from(variable("LOCALAPPDATA")?)
    } else {
        variable("XDG_DATA_HOME").map(PathBuf::from).or_else(|| {
            let home = PathBuf::from(variable("HOME")?);
            Some(home.join(".local/share"))
        })?
    };
    Some(data.join("Simulate").join(name))
}
