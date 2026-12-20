use amml_i18n::text::UserText;
use egui::{Sense, Ui, vec2};

use crate::gallery::{GalleryState, Sample, SheetGrid};
use crate::state::InteractionState;
use crate::widget::{EntryBadge, EntryButton, PillTone};

/// Paper: Entry Point, `Components · capture rail & corner buttons`, the entry beside the Mods button. A mod's entry
/// with its detail line and its badge, in each look.
pub struct EntryButtonSheet;

impl EntryButtonSheet {
    /// Sheet chrome: a column's width.
    const COLUMN: f32 = 280.0;

    pub fn show(ui: &mut Ui, _state: &mut GalleryState) {
        SheetGrid::page(ui, "Entry button", |ui| {
            SheetGrid::panel(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(SheetGrid::COLUMN_GAP + SheetGrid::COLUMN_GAP, 0.0);
                    let looks = [
                        ("DEFAULT", InteractionState::Rest, false),
                        ("HOVER", InteractionState::Hover, false),
                        ("FOCUS", InteractionState::Focused, false),
                        ("RECORDING", InteractionState::Rest, true),
                    ];
                    for (head, state, recording) in looks {
                        SheetGrid::column(ui, head, Self::COLUMN, |ui| Self::entry(ui, state, recording));
                    }
                });
            });
        });
    }

    fn entry(ui: &mut Ui, state: InteractionState, recording: bool) {
        let badge = recording.then(|| EntryBadge::new(PillTone::Danger, Sample::text("Recording")));
        let entry = EntryButton::new(
            UserText::from_model("DV".to_owned()),
            Sample::text("Dejavu"),
            Some(Sample::text("6 replays")),
            badge,
        );
        let size = vec2(entry.width(ui.ctx()), EntryButton::HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        entry.paint(ui.painter(), rect, state);
    }
}
