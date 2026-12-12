use crate::errors::NameError;
use crate::rules::Limits;

pub struct ToolName;

impl ToolName {
    pub fn full(module: &str, tool: &str) -> Result<String, NameError> {
        if module.is_empty() || tool.is_empty() {
            return Err(NameError::Empty);
        }
        let name = format!("{module}_{tool}");
        if let Some(bad) = name.chars().find(|c| !(c.is_ascii_alphanumeric() || *c == '_' || *c == '-')) {
            return Err(NameError::BadChar(bad));
        }
        if name.len() > Limits::MAX_NAME_LEN {
            return Err(NameError::TooLong(name.len(), Limits::MAX_NAME_LEN));
        }
        Ok(name)
    }
}
