// The properties that every event of one launcher run carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonProperties {
    pub app_version: String,
    pub built_on: String,
    pub install_kind: String,
    pub os_version: Option<String>,
    pub is_debug: bool,
}
