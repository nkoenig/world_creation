//! Writes a world to disk so that a crash at any moment loses at most the newest save (TDD-01 section 6).
//!
//! A folder holds `world.sav` and two older copies. Each file has a header with a version and a checksum.

use ruzstd::{
    decoding::StreamingDecoder,
    encoding::{CompressionLevel, compress_to_vec},
};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

/// Raise this when saved worlds change shape.
pub const VERSION: u32 = 1;
const MAGIC: &[u8; 4] = b"WRLD";
const HEADER: usize = 12;
/// Newest first.
const FILES: [&str; 3] = ["world.sav", "world.bak1", "world.bak2"];
const UNFINISHED: &str = "world.tmp";

#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    /// No world has been saved here.
    Nothing,
    /// The newest save.
    World(Vec<u8>),
    /// The newest save was missing or damaged, so this is an older one. Tell the player.
    Backup(Vec<u8>),
    /// There are saves, but none can be read. Tell the player.
    Damaged,
}

/// Saves a world. The old save stays in place until the new one is safely written and checked.
pub fn save(folder: &Path, world: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let bytes = pack(world);
    let unfinished = folder.join(UNFINISHED);
    let mut file = File::create(&unfinished)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    if unpack(&fs::read(&unfinished)?).as_deref() != Some(world) {
        return Err(io::Error::other("the save could not be read back"));
    }
    // A damaged newest save must not push out a good backup.
    if fs::read(folder.join(FILES[0])).is_ok_and(|old| unpack(&old).is_some()) {
        for pair in [[1, 2], [0, 1]] {
            let [from, to] = pair.map(|k| folder.join(FILES[k]));
            if from.exists() {
                fs::rename(from, to)?;
            }
        }
    }
    fs::rename(unfinished, folder.join(FILES[0]))
}

/// Reads the newest good save.
pub fn load(folder: &Path) -> Loaded {
    let mut found = false;
    for (k, name) in FILES.iter().enumerate() {
        let Ok(bytes) = fs::read(folder.join(name)) else { continue };
        found = true;
        if let Some(world) = unpack(&bytes) {
            return if k == 0 { Loaded::World(world) } else { Loaded::Backup(world) };
        }
    }
    if found { Loaded::Damaged } else { Loaded::Nothing }
}

fn pack(world: &[u8]) -> Vec<u8> {
    let packed = compress_to_vec(world, CompressionLevel::Fastest);
    let mut bytes = Vec::with_capacity(HEADER + packed.len());
    bytes.extend(MAGIC);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(crc32fast::hash(&packed).to_le_bytes());
    bytes.extend(packed);
    bytes
}

fn unpack(bytes: &[u8]) -> Option<Vec<u8>> {
    let (header, packed) = bytes.split_at_checked(HEADER)?;
    let good = header[..4] == *MAGIC && header[4..8] == VERSION.to_le_bytes() && header[8..] == crc32fast::hash(packed).to_le_bytes();
    if !good {
        return None;
    }
    let mut world = Vec::new();
    StreamingDecoder::new(packed).ok()?.read_to_end(&mut world).ok()?;
    Some(world)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("world-save-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn keeps_the_newest_and_two_backups() {
        let folder = folder("backups");
        assert_eq!(load(&folder), Loaded::Nothing);
        for k in 1..=4u8 {
            save(&folder, &[k; 5000]).unwrap();
        }
        assert_eq!(load(&folder), Loaded::World(vec![4; 5000]));
        fs::write(folder.join(FILES[0]), "rubbish").unwrap();
        assert_eq!(load(&folder), Loaded::Backup(vec![3; 5000]));
        fs::remove_file(folder.join(FILES[1])).unwrap();
        assert_eq!(load(&folder), Loaded::Backup(vec![2; 5000]));
        fs::write(folder.join(FILES[2]), "").unwrap();
        assert_eq!(load(&folder), Loaded::Damaged);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_save_never_replaces_a_good_backup() {
        let folder = folder("damage");
        save(&folder, b"one").unwrap();
        save(&folder, b"two").unwrap();
        fs::write(folder.join(FILES[0]), "rubbish").unwrap();
        save(&folder, b"three").unwrap();
        fs::remove_file(folder.join(FILES[0])).unwrap();
        assert_eq!(load(&folder), Loaded::Backup(b"one".to_vec()));
        fs::remove_dir_all(folder).unwrap();
    }

    /// Stopping at any moment of a save leaves either the old world or the new one.
    #[test]
    fn an_interrupted_save_is_harmless() {
        let folder = folder("interrupted");
        save(&folder, b"old").unwrap();
        fs::write(folder.join(UNFINISHED), &pack(b"new")[..9]).unwrap();
        assert_eq!(load(&folder), Loaded::World(b"old".to_vec()));
        // Stopped after the old save became a backup, but before the new one took its place.
        fs::rename(folder.join(FILES[0]), folder.join(FILES[1])).unwrap();
        assert_eq!(load(&folder), Loaded::Backup(b"old".to_vec()));
        save(&folder, b"new").unwrap();
        assert_eq!(load(&folder), Loaded::World(b"new".to_vec()));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_changed_byte_is_noticed() {
        let good = pack(b"a small world with a river");
        assert!(unpack(&good).is_some());
        for k in 0..good.len() {
            let mut bad = good.clone();
            bad[k] ^= 1;
            assert_eq!(unpack(&bad), None, "byte {k}");
        }
    }
}
