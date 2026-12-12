use crate::errors::NameError;
use crate::rules::Limits;

pub struct RoutePath;

impl RoutePath {
    pub fn check(path: &str) -> Result<(), NameError> {
        if !path.starts_with('/') {
            return Err(NameError::PathNoSlash);
        }
        if path.len() > Limits::MAX_PATH_LEN {
            return Err(NameError::TooLong(path.len(), Limits::MAX_PATH_LEN));
        }
        if path.split('/').any(|segment| segment == "..") {
            return Err(NameError::PathDotDot);
        }
        Ok(())
    }
}
