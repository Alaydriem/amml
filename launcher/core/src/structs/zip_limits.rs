// How much one archive may hold. Mod and AMML archives are small; an import may hold a world of several GB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZipLimits {
    pub max_entries: usize,
    pub max_unpacked: u64,
}

impl ZipLimits {
    pub const MOD: ZipLimits = ZipLimits { max_entries: 20_000, max_unpacked: 512 * 1024 * 1024 };
    pub const IMPORT_ENTRIES: usize = 500_000;
    // a `.mcpack` or `.mcworld` inside an `.mcaddon` is read into memory, so it has the mod-archive size limit
    pub const NESTED: u64 = 512 * 1024 * 1024;
    // kept free on the target drive after an import
    pub const IMPORT_RESERVE: u64 = 2 * 1024 * 1024 * 1024;

    pub fn import(free_bytes: u64) -> ZipLimits {
        ZipLimits { max_entries: Self::IMPORT_ENTRIES, max_unpacked: free_bytes.saturating_sub(Self::IMPORT_RESERVE) }
    }
}
