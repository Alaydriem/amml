/// How a wait for the GPU ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuWait {
    Done,
    TimedOut,
}
