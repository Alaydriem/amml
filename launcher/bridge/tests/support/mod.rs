// helpers are shared by many test modules; each module uses a part
#![allow(dead_code)]

pub mod fake_http;
pub mod fakes;
pub mod junction;
pub mod recording_host;
pub mod recording_sink;
pub mod registry_fixture;
pub mod running_processes;
pub mod samples;
pub mod stalling_host;

pub use fake_http::FakeHttp;
pub use fakes::{AlwaysWindow, FakeInventory, NoProcesses, PingStarter};
pub use junction::Junction;
pub use recording_host::RecordingHost;
pub use recording_sink::RecordingSink;
pub use registry_fixture::RegistryFixture;
pub use running_processes::RunningProcesses;
pub use samples::Samples;
pub use stalling_host::StallingHost;
