//! Which of the cycles that lie side by side on a disk is in force.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::editions::unix_time;
use crate::error::NavDataError;
use crate::parts::{MANIFESTS, correction_in, first, published_in, read};

/// What the manifest of a cycle says of its time.
#[derive(Deserialize)]
struct Manifest {
    effective_from_utc: String,
    effective_until_utc: String,
}

/// The folders in `cycles` with the cycle in force at `utc_s`, in seconds from 1970, the one that
/// counts most first; and without one in force those with the cycle that ended last. A cycle
/// that has not begun is never among them: the next one is published weeks ahead, and its
/// procedures cannot be flown yet.
///
/// A cycle that was corrected lies in several folders. The later correction comes first, and
/// the others follow for what is missing or damaged in it. Authorities follow one another by
/// their names, whatever each has corrected.
///
/// The manifest in a folder says from when until when its cycle is in force. A folder without a
/// readable one is no cycle, which the log says.
#[must_use]
pub fn cycles_in_force_blocking(cycles: &Path, utc_s: i64) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(cycles).into_iter().flatten();
    let folders = entries.filter_map(|entry| Some(entry.ok()?.path()));
    let dated = folders
        .filter(|folder| folder.is_dir())
        .filter_map(|folder| {
            let window = window_of(&folder).inspect_err(|error| {
                let error = error as &dyn std::error::Error;
                tracing::warn!(folder = %folder.display(), error, "no cycle of navigation data");
            });
            let [from, until] = window.ok()?;
            (from <= utc_s).then_some((utc_s < until, from, folder))
        });
    let mut begun: Vec<(bool, i64, PathBuf)> = dated.collect();
    let Some(last) = begun.iter().map(|(is, from, _)| (*is, *from)).max() else {
        return Vec::new();
    };
    begun.retain(|(is_in_force, from, _)| *is_in_force || (false, *from) == last);
    begun.sort_by_cached_key(|(_, from, folder)| {
        let authority = published_in(folder).and_then(|published| published.authority);
        let correction = correction_in(folder);
        let name = Reverse(folder.clone());
        (Reverse(*from), authority, Reverse(correction), name)
    });
    for (is_in_force, _, folder) in &begun {
        tracing::info!(folder = %folder.display(), is_in_force, "cycle of navigation data");
    }
    begun.into_iter().map(|(_, _, folder)| folder).collect()
}

/// From when until when the cycle in `folder` is in force, seconds from 1970.
fn window_of(folder: &Path) -> Result<[i64; 2], NavDataError> {
    let here = [folder.to_owned()];
    let path = MANIFESTS.iter().find_map(|name| first(&here, name));
    let path = path.ok_or(NavDataError::NoManifest)?;
    let read: Result<Manifest, _> = serde_json::from_slice(&read(&path)?);
    let manifest = match read {
        Ok(manifest) => manifest,
        Err(source) => return Err(NavDataError::Manifest { path, source }),
    };
    let [from, until] = [manifest.effective_from_utc, manifest.effective_until_utc];
    match (unix_time(&from), unix_time(&until)) {
        (Some(begins), Some(ends)) if begins < ends => Ok([begins, ends]),
        _ => Err(NavDataError::Window { path, from, until }),
    }
}
