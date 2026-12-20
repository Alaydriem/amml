mod entry_badge;

pub use entry_badge::EntryBadge;

use amml_i18n::text::{Text, UserText};
use egui::{Align2, Context, CursorIcon, Painter, Rect, Response, Sense, Ui, pos2, vec2};

use crate::draw::{Corner, Draw, TextFit, TextStyle, TypeSize};
use crate::font::FontFace;
use crate::state::{InteractionState, StateStyle};
use crate::text::UiText;
use crate::tokens::rule::FocusRing;
use crate::tokens::{ColorToken, color};
use crate::widget::CornerButton;

/// Paper: Entry Point, `Components · capture rail & corner buttons`, the entry beside the Mods button. A mod's entry
/// button on the start and pause screens: its mark on an accent tile, its name, an optional detail line under the
/// name (a count such as "6 replays") and an optional badge at the right (a dot and a word such as "Recording").
/// It is as tall as the corner row.
#[derive(Debug, Clone)]
pub struct EntryButton {
    pub mark: UserText,
    pub label: Text,
    pub detail: Option<Text>,
    pub badge: Option<EntryBadge>,
    pub enabled: bool,
}

impl EntryButton {
    /// Paper: the entry's height, the corner row's height.
    pub const HEIGHT: f32 = CornerButton::HEIGHT;
    const MARK_TEXT: TextStyle = TextStyle::new(TypeSize::Caption, FontFace::Semibold);
    const LABEL: TextStyle = TextStyle::new(TypeSize::Title, FontFace::Semibold);
    const DETAIL: TextStyle = TextStyle::new(TypeSize::Caption, FontFace::Regular);

    pub fn new(mark: UserText, label: Text, detail: Option<Text>, badge: Option<EntryBadge>) -> Self {
        Self { mark, label, detail, badge, enabled: true }
    }

    /// The width `show` takes: the padding, the mark tile, the gap, the wider of the label and the detail, and the
    /// gap and the badge when there is one.
    pub fn width(&self, ctx: &Context) -> f32 {
        let label = Draw::measure(ctx, &UiText::resolve(ctx, &self.label), Self::LABEL).x;
        let detail = self
            .detail
            .as_ref()
            .map_or(0.0, |detail| Draw::measure(ctx, &UiText::resolve(ctx, detail), Self::DETAIL).x);
        let badge = self.badge.as_ref().map_or(0.0, |badge| CornerButton::GAP + badge.pill.desired_width(ctx));
        (CornerButton::PAD_LEFT
            + CornerButton::MARK
            + CornerButton::GAP
            + label.max(detail)
            + badge
            + CornerButton::PAD_RIGHT)
            .ceil()
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(vec2(self.width(ui.ctx()), Self::HEIGHT), sense);
        self.paint(ui.painter(), rect, InteractionState::of(&response, self.enabled));
        if self.enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
    }

    pub fn paint(&self, painter: &Painter, rect: Rect, state: InteractionState) {
        let painter = state.painter(painter);
        if state == InteractionState::Focused {
            FocusRing::paint(&painter, rect, Corner::Full.radius(rect));
        }
        Draw::fill(&painter, rect, Corner::Full, StateStyle::Field.fill(state));
        Draw::stroke(&painter, rect, Corner::Full, <color::LineStrong as ColorToken>::VALUE);
        self.paint_mark(&painter, rect);
        let left = rect.left() + CornerButton::PAD_LEFT + CornerButton::MARK + CornerButton::GAP;
        let mut right = rect.right() - CornerButton::PAD_RIGHT;
        if let Some(badge) = &self.badge {
            let placed = badge.pill.paint(&painter, pos2(right, rect.center().y), Align2::RIGHT_CENTER);
            right = placed.left() - CornerButton::GAP;
        }
        self.paint_words(&painter, rect, left, (right - left).max(0.0));
    }

    fn paint_mark(&self, painter: &Painter, rect: Rect) {
        let centre = pos2(rect.left() + CornerButton::PAD_LEFT + CornerButton::MARK / 2.0, rect.center().y);
        let tile = Rect::from_center_size(centre, vec2(CornerButton::MARK, CornerButton::MARK));
        Draw::fill(painter, tile, Corner::Control, <color::Accent as ColorToken>::VALUE);
        let mark = Text::user(self.mark.clone());
        let on_accent = <color::OnAccent as ColorToken>::VALUE;
        Draw::text(painter, tile.center(), Align2::CENTER_CENTER, &mark, Self::MARK_TEXT, on_accent, TextFit::Line);
    }

    // the label, and the detail under it when there is one, centred as a block at `left`
    fn paint_words(&self, painter: &Painter, rect: Rect, left: f32, room: f32) {
        let fit = TextFit::Truncate(room);
        let text = <color::Text as ColorToken>::VALUE;
        let Some(detail) = &self.detail else {
            Draw::text(painter, pos2(left, rect.center().y), Align2::LEFT_CENTER, &self.label, Self::LABEL, text, fit);
            return;
        };
        let label_height = TypeSize::Title.line_height();
        let block = label_height + TypeSize::Caption.line_height();
        let top = rect.center().y - block / 2.0;
        Draw::text(painter, pos2(left, top), Align2::LEFT_TOP, &self.label, Self::LABEL, text, fit);
        let dim = <color::TextDim as ColorToken>::VALUE;
        Draw::text(painter, pos2(left, top + label_height), Align2::LEFT_TOP, detail, Self::DETAIL, dim, fit);
    }
}
