//! Reads one level of a PMTiles archive, from memory or out of a file.

use std::borrow::Cow;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use flightdeck_map::airspace::pmtiles::{PmTilesHeader, parse_pmtiles_header};

const GZIP: u8 = 2;
/// Leaf directories are one level deep in practice. A damaged archive could point back at
/// itself.
const DEEPEST_DIRECTORY: u8 = 4;
/// No directory or tile of an archive read here is near this large, bytes.
const MOST_UNPACKED: u64 = 64 << 20;
/// Length of the header an archive starts with, bytes.
const HEADER_BYTES: u64 = 127;

/// What is wrong with an archive, and where.
pub(crate) type Damage = String;

/// Where the bytes of an archive are.
pub(crate) trait Store {
    /// The `length` bytes at `offset`.
    fn range_blocking(&self, offset: u64, length: u64) -> Result<Cow<'_, [u8]>, Damage>;

    /// How many bytes there are.
    fn size_blocking(&self) -> Result<u64, Damage>;
}

impl Store for &[u8] {
    fn range_blocking(&self, offset: u64, length: u64) -> Result<Cow<'_, [u8]>, Damage> {
        let slice = || {
            let start = usize::try_from(offset).ok()?;
            let end = start.checked_add(usize::try_from(length).ok()?)?;
            self.get(start..end)
        };
        slice()
            .map(Cow::Borrowed)
            .ok_or_else(|| past_the_end(offset, length, self.len() as u64))
    }

    fn size_blocking(&self) -> Result<u64, Damage> {
        Ok(self.len() as u64)
    }
}

/// An archive too large to hold in memory. The file is opened for each reading, so that
/// readers do not wait for one another.
#[derive(Debug, Clone)]
pub(crate) struct OnDisk(pub(crate) PathBuf);

impl Store for OnDisk {
    fn range_blocking(&self, offset: u64, length: u64) -> Result<Cow<'_, [u8]>, Damage> {
        let failed = |error: std::io::Error| format!("{}: {error}", self.0.display());
        let mut file = File::open(&self.0).map_err(failed)?;
        let size = file.metadata().map_err(failed)?.len();
        if offset.checked_add(length).is_none_or(|end| end > size) {
            return Err(past_the_end(offset, length, size));
        }
        file.seek(SeekFrom::Start(offset)).map_err(failed)?;
        let mut bytes = Vec::new();
        file.take(length).read_to_end(&mut bytes).map_err(failed)?;
        Ok(Cow::Owned(bytes))
    }

    fn size_blocking(&self) -> Result<u64, Damage> {
        let size = std::fs::metadata(&self.0).map(|file| file.len());
        size.map_err(|error| format!("{}: {error}", self.0.display()))
    }
}

impl OnDisk {
    pub(crate) fn at(path: &Path) -> Self {
        Self(path.to_owned())
    }
}

fn past_the_end(offset: u64, length: u64, size: u64) -> Damage {
    format!("{length} bytes at {offset} run past its {size} bytes")
}

/// Where in the archive the payload of a tile is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Payload {
    offset: u64,
    length: u64,
}

/// An entry of a directory: a run of tiles that share a payload, or another directory.
#[derive(Clone, Copy)]
struct Entry {
    first_tile: u64,
    run: u64,
    offset: u64,
    length: u64,
}

/// An archive whose header has been read.
#[derive(Clone)]
pub(crate) struct Archive<S> {
    store: S,
    header: PmTilesHeader,
}

impl<S: Store> Archive<S> {
    pub(crate) fn open_blocking(store: S) -> Result<Self, Damage> {
        let bytes = store.range_blocking(0, HEADER_BYTES)?;
        let header = parse_pmtiles_header(&bytes).map_err(|error| format!("header: {error}"))?;
        drop(bytes);
        Ok(Self { store, header })
    }

    /// Refuses an archive that is cut short, or whose directories lead to nothing. The tiles
    /// themselves are not unpacked: there can be a gigabyte of them.
    pub(crate) fn check_blocking(&self) -> Result<(), Damage> {
        let header = &self.header;
        let size = self.store.size_blocking()?;
        let within = |(offset, length): (u64, u64), end: u64| {
            let inside = offset.checked_add(length).is_some_and(|last| last <= end);
            inside
                .then_some(())
                .ok_or_else(|| past_the_end(offset, length, end))
        };
        for part in [
            (header.root_dir_offset, header.root_dir_bytes),
            (header.metadata_offset, header.metadata_bytes),
            (header.leaf_dirs_offset, header.leaf_dirs_bytes),
            (header.tile_data_offset, header.tile_data_bytes),
        ] {
            within(part, size)?;
        }
        for zoom in header.min_zoom..=header.max_zoom {
            for (_, payload) in self.places_blocking(zoom)? {
                within((payload.offset, payload.length), header.tile_data_bytes)?;
            }
        }
        Ok(())
    }

    /// The payload of a tile, unpacked.
    pub(crate) fn unpacked_blocking(&self, payload: Payload) -> Result<Vec<u8>, Damage> {
        let offset = self.header.tile_data_offset.saturating_add(payload.offset);
        let packed = self.store.range_blocking(offset, payload.length)?;
        unpack(&packed, self.header.tile_compression)
    }

    /// Where the tiles of the level `zoom` are, on the map and in the archive.
    pub(crate) fn places_blocking(&self, zoom: u8) -> Result<Vec<([u32; 2], Payload)>, Damage> {
        if !(self.header.min_zoom..=self.header.max_zoom).contains(&zoom) {
            return Err(format!(
                "no level {zoom}, only {} to {}",
                self.header.min_zoom, self.header.max_zoom
            ));
        }
        let first = ((1_u64 << (2 * u32::from(zoom))) - 1) / 3;
        let end = ((1_u64 << (2 * (u32::from(zoom) + 1))) - 1) / 3;
        let mut entries = Vec::new();
        let (offset, length) = (self.header.root_dir_offset, self.header.root_dir_bytes);
        self.walk_blocking(offset, length, first..end, 0, &mut entries)?;
        let mut places = Vec::new();
        for entry in entries {
            let payload = Payload {
                offset: entry.offset,
                length: entry.length,
            };
            let last = entry.first_tile.saturating_add(entry.run).min(end);
            let numbers = entry.first_tile.max(first)..last;
            places.extend(numbers.map(|number| (place(zoom, number - first), payload)));
        }
        Ok(places)
    }

    /// The archive's description of itself, null when it has none.
    pub(crate) fn metadata_blocking(&self) -> Result<serde_json::Value, Damage> {
        let header = &self.header;
        let packed = self
            .store
            .range_blocking(header.metadata_offset, header.metadata_bytes)?;
        if packed.is_empty() {
            return Ok(serde_json::Value::Null);
        }
        let metadata = unpack(&packed, self.header.internal_compression)?;
        serde_json::from_slice(&metadata).map_err(|error| format!("metadata: {error}"))
    }

    /// The cycle the archive's description names, `AIRAC 2612`, or nothing.
    pub(crate) fn cycle_blocking(&self) -> Result<String, Damage> {
        let metadata = self.metadata_blocking()?;
        let name = metadata.get("name").and_then(serde_json::Value::as_str);
        let code = name
            .and_then(|name| name.split_once("AIRAC "))
            .and_then(|(_, code)| code.get(..4));
        Ok(code.unwrap_or_default().to_owned())
    }

    /// Collects the entries of a directory, and of those under it, that have tiles in
    /// `wanted`.
    fn walk_blocking(
        &self,
        offset: u64,
        length: u64,
        wanted: std::ops::Range<u64>,
        depth: u8,
        found: &mut Vec<Entry>,
    ) -> Result<(), Damage> {
        if depth > DEEPEST_DIRECTORY {
            return Err("directories nested too deep".to_owned());
        }
        let packed = self.store.range_blocking(offset, length)?;
        let directory = unpack(&packed, self.header.internal_compression)?;
        let entries = entries(&directory)
            .ok_or_else(|| format!("the directory at byte {offset} is cut short"))?;
        for (at, entry) in entries.iter().enumerate() {
            let next = entries.get(at.wrapping_add(1));
            let end = match entry.run {
                0 => next.map_or(u64::MAX, |next| next.first_tile),
                run => entry.first_tile.saturating_add(run),
            };
            if entry.first_tile >= wanted.end || end <= wanted.start {
                continue;
            }
            if entry.run > 0 {
                found.push(*entry);
            } else {
                let leaf = self.header.leaf_dirs_offset.saturating_add(entry.offset);
                self.walk_blocking(leaf, entry.length, wanted.clone(), depth + 1, found)?;
            }
        }
        Ok(())
    }
}

fn unpack(packed: &[u8], compression: u8) -> Result<Vec<u8>, Damage> {
    if compression != GZIP {
        return Ok(packed.to_vec());
    }
    let mut unpacked = Vec::new();
    GzDecoder::new(packed)
        .take(MOST_UNPACKED)
        .read_to_end(&mut unpacked)
        .map_err(|error| format!("unpacking {} bytes: {error}", packed.len()))?;
    Ok(unpacked)
}

/// A directory is four columns of variable-length numbers: the step to each entry's first
/// tile, its run, its length and its offset.
fn entries(directory: &[u8]) -> Option<Vec<Entry>> {
    let mut rest = directory;
    let count = usize::try_from(number(&mut rest)?).ok()?;
    // Every entry takes four bytes or more, so a longer count is damage.
    if count > directory.len() / 4 {
        return None;
    }
    let mut column = || {
        (0..count)
            .map(|_| number(&mut rest))
            .collect::<Option<Vec<u64>>>()
    };
    let (steps, runs, lengths, offsets) = (column()?, column()?, column()?, column()?);
    let mut entries = Vec::with_capacity(count);
    let (mut tile, mut follows) = (0_u64, 0_u64);
    for (((step, run), length), offset) in steps.iter().zip(runs).zip(lengths).zip(offsets) {
        tile = tile.checked_add(*step)?;
        // Zero means right after the entry before; anything else is one too many.
        let offset = offset.checked_sub(1).unwrap_or(follows);
        follows = offset.checked_add(length)?;
        entries.push(Entry {
            first_tile: tile,
            run,
            offset,
            length,
        });
    }
    Some(entries)
}

/// Reads a number of seven bits to the byte, the lowest first.
fn number(rest: &mut &[u8]) -> Option<u64> {
    let mut value = 0_u64;
    for shift in (0..64).step_by(7) {
        let (byte, after) = rest.split_first()?;
        *rest = after;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

/// Where the tile at `step` along the Hilbert curve of the level `zoom` lies.
fn place(zoom: u8, step: u64) -> [u32; 2] {
    let (mut x, mut y, mut rest) = (0_u32, 0_u32, step);
    for level in 0..u32::from(zoom) {
        let side = 1_u32 << level;
        let across = u32::from(rest & 2 != 0);
        let down = u32::from(rest & 1 != 0) ^ across;
        if down == 0 {
            if across == 1 {
                x = side - 1 - x;
                y = side - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += side * across;
        y += side * down;
        rest >>= 2;
    }
    [x, y]
}
