use std::path::Path;

// Reads the game mode of a world from its `level.dat`: an 8-byte header, then little-endian NBT. The `GameType` int
// tag is found by its bytes (tag id 3, name length 8, name), so the rest of the tree is never parsed.
pub struct LevelDatReader;

impl LevelDatReader {
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    const TAG: &'static [u8] = b"\x03\x08\x00GameType";

    pub fn game_mode(path: &Path) -> Option<String> {
        let meta = std::fs::metadata(path).ok()?;
        if meta.len() > Self::MAX_BYTES {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        Self::game_mode_bytes(&bytes)
    }

    pub fn game_mode_bytes(bytes: &[u8]) -> Option<String> {
        let body = bytes.get(8..)?;
        let at = body.windows(Self::TAG.len()).position(|window| window == Self::TAG)?;
        let start = at + Self::TAG.len();
        let raw: [u8; 4] = body.get(start..start + 4)?.try_into().ok()?;
        match i32::from_le_bytes(raw) {
            0 => Some("survival".to_string()),
            1 => Some("creative".to_string()),
            2 => Some("adventure".to_string()),
            6 => Some("spectator".to_string()),
            _ => None,
        }
    }
}
