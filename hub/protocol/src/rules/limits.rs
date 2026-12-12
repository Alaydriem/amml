pub struct Limits;

impl Limits {
    pub const MAX_BODY_BYTES: usize = 48 * 1024 * 1024;
    pub const HARD_MAX_TIMEOUT_MS: u64 = 900_000;
    pub const MAX_NAME_LEN: usize = 64;
    pub const MAX_PATH_LEN: usize = 512;
}
