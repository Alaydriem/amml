use amml_i18n::text::Text;

use crate::widget::{PillTone, StatusPill};

/// The badge an entry shows at its right: a status pill with a dot, a word and the tone that colours both, such as
/// a red "Recording".
#[derive(Debug, Clone)]
pub struct EntryBadge {
    pub(super) pill: StatusPill,
}

impl EntryBadge {
    pub fn new(tone: PillTone, text: Text) -> Self {
        Self { pill: StatusPill::new(tone, text) }
    }
}
