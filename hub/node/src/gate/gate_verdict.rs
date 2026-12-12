/// The gate's answer for one agent request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateVerdict {
    /// Agent access is on and the bearer is right.
    Pass,
    /// Agent access is off, or the entry cannot be used.
    Off,
    /// Agent access is on, but the bearer is missing or wrong.
    NotPaired,
}
