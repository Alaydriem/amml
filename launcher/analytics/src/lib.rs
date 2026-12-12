#![forbid(unsafe_code)]

pub mod errors;
pub mod services;
pub mod structs;

pub use errors::AnalyticsError;
pub use services::*;
pub use structs::*;
