/// The pixels of a picture as rows of 4 bytes per pixel, each row `pitch` bytes after the one before it.
pub trait PixelRows {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    /// A `DXGI_FORMAT` value.
    fn format(&self) -> u32;
    /// The bytes from the start of one row to the start of the next.
    fn pitch(&self) -> usize;
    /// The rows from the first one on. The last row may end without its padding.
    fn bytes(&self) -> &[u8];
}
