mod dropdown_filter;
mod dropdown_keys;
mod dropdown_option;
mod dropdown_reveal;
mod dropdown_state;

pub use dropdown_option::DropdownOption;

use dropdown_filter::DropdownFilter;
use dropdown_keys::DropdownKeys;
use dropdown_reveal::DropdownReveal;
use dropdown_state::DropdownState;

use amml_i18n::text::Text;
use egui::{
    Color32, CursorIcon, Frame, Id, Painter, Popup, PopupAnchor, PopupCloseBehavior, Pos2, Rect, RectAlign, Response,
    ScrollArea, Sense, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::field::FieldLook;
use crate::AmmlUiMessage;
use crate::draw::{Corner, Draw, TextFit, TextStyle, TypeSize};
use crate::font::FontFace;
use crate::icon::{Icon, IconSize};
use crate::id::AmmlUiId;
use crate::state::{ArrowKeys, DisabledReason, InteractionState, StateStyle};
use crate::text::UiText;
use crate::tokens::rule::{Elevation, FocusRing};
use crate::tokens::{ColorToken, SpacingToken, color, spacing};
use crate::widget::{ScrollBar, TextField, TextFieldKind};

/// Paper: Widgets, `Widget / Dropdown`. A field that opens a list of options below it (or above,
/// when there is no room). Up and Down move, Enter picks, Escape closes.
///
/// The list shows at most ten rows, fewer where the screen is short, and scrolls past that. A list
/// of more than ten options has a filter field above it, which takes the keyboard as it opens.
pub struct Dropdown<'a> {
    id: Id,
    selected: &'a mut Option<usize>,
    options: Vec<DropdownOption>,
    placeholder: Option<Text>,
    disabled: Option<DisabledReason>,
}

impl<'a> Dropdown<'a> {
    const VALUE: TextStyle = TextStyle::new(TypeSize::Note, FontFace::Regular);
    const SELECTED: TextStyle = TextStyle::new(TypeSize::Note, FontFace::Semibold);
    /// The most rows the list shows at once; a list of more options than this has a filter field.
    const ROWS: usize = 10;

    pub fn new(id: Id, selected: &'a mut Option<usize>, options: Vec<DropdownOption>) -> Self {
        Self { id, selected, options, placeholder: None, disabled: None }
    }

    /// Shown in `--color-text-faint` while nothing is selected.
    pub fn placeholder(mut self, text: Text) -> Self {
        self.placeholder = Some(text);
        self
    }

    pub fn enabled(mut self, enabled: bool, reason: DisabledReason) -> Self {
        self.disabled = if enabled { None } else { Some(reason) };
        self
    }

    /// Shows the field `width` wide. The response is changed only when an option is picked.
    pub fn show(self, ui: &mut Ui, width: f32) -> Response {
        let enabled = self.disabled.is_none();
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let (rect, _) = ui.allocate_exact_size(vec2(width, <spacing::Field as SpacingToken>::VALUE), Sense::hover());
        let mut response = ui.interact(rect, self.id, sense);
        let popup_id = Popup::default_response_id(&response);
        let open = enabled && Popup::is_id_open(ui.ctx(), popup_id);
        let state = InteractionState::of(&response, enabled);
        self.paint(ui.painter(), rect, state, open);
        let state_id = self.id.with(AmmlUiId::DropdownState);
        let mut state = ui.data(|data| data.get_temp::<DropdownState>(state_id)).filter(|_| open);
        let mut picked = None;
        let long = self.options.len() > Self::ROWS;
        // a long list acts on the keys after its field has taken the text of the same pass
        let mut pending = None;
        if open {
            ArrowKeys::keep(ui, response.id);
            if let Some(state) = &mut state {
                let keys = DropdownKeys::take(ui);
                if long && !keys.escape {
                    pending = Some(keys);
                } else {
                    picked = self.act(ui, state, keys, response.id, popup_id);
                }
            }
        } else {
            ui.data_mut(|data| data.remove::<DropdownState>(state_id));
        }
        if enabled && picked.is_none() {
            let (align, rows) = self.placement(ui, &response, popup_id);
            Popup::from_toggle_button_response(&response)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .frame(Self::list_frame())
                .gap(<spacing::Xs as SpacingToken>::VALUE)
                .width(rect.width() - Self::list_padding() * 2.0)
                .align(align)
                .align_alternatives(&[])
                .show(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let mut state = state.take().unwrap_or_else(|| {
                        let from_keyboard = ui.memory(|memory| memory.has_focus(response.id));
                        let selected = self.selected.filter(|index| *index < self.options.len());
                        DropdownState::new(selected.unwrap_or(0), from_keyboard)
                    });
                    if long {
                        self.filter_field(ui, &mut state, response.id);
                    }
                    if let Some(keys) = pending {
                        picked = self.act(ui, &mut state, keys, response.id, popup_id);
                    }
                    if picked.is_none() {
                        picked = self.rows(ui, &mut state, rows);
                    } else {
                        ui.close();
                    }
                    ui.data_mut(|data| data.insert_temp(state_id, state));
                });
        }
        if let Some(index) = picked
            && *self.selected != Some(index)
        {
            *self.selected = Some(index);
            response.mark_changed();
        }
        match &self.disabled {
            None => response.on_hover_cursor(CursorIcon::PointingHand),
            Some(reason) => reason.tooltip().attach(response),
        }
    }

    /// Paints the field in `state`, open or closed, for the gallery.
    pub fn paint(&self, painter: &Painter, rect: Rect, state: InteractionState, open: bool) {
        let painter = state.painter(painter);
        if state == InteractionState::Focused {
            FocusRing::paint(&painter, rect, Corner::Control.radius(rect));
        }
        let fill_state = if open { InteractionState::Pressed } else { state.inner() };
        Draw::fill(&painter, rect, Corner::Control, StateStyle::Field.fill(fill_state));
        Draw::stroke(&painter, rect, Corner::Control, <color::LineStrong as ColorToken>::VALUE);
        let active = open || matches!(state, InteractionState::Hover | InteractionState::Pressed);
        let padding = <spacing::M as SpacingToken>::VALUE;
        let small = IconSize::Small.points();
        let chevron =
            Rect::from_center_size(pos2(rect.right() - padding - small / 2.0, rect.center().y), vec2(small, small));
        let chevron_colour =
            if active { <color::Text as ColorToken>::VALUE } else { <color::TextDim as ColorToken>::VALUE };
        let icon = if open { Icon::ChevronUp } else { Icon::ChevronDown };
        icon.paint(&painter, chevron, IconSize::Small, chevron_colour);
        let (text, colour) = match self.selected.and_then(|index| self.options.get(index)) {
            Some(option) => (UiText::resolve(painter.ctx(), &option.text), <color::Text as ColorToken>::VALUE),
            None => {
                let placeholder = self.placeholder.as_ref().map(|text| UiText::resolve(painter.ctx(), text));
                let colour = if active {
                    <color::TextDim as ColorToken>::VALUE
                } else {
                    <color::TextFaint as ColorToken>::VALUE
                };
                (placeholder.unwrap_or_default(), colour)
            }
        };
        let room = (chevron.left() - padding - rect.left() - padding).max(0.0);
        let galley = Draw::galley(&painter, &text, Self::VALUE, colour, TextFit::Truncate(room));
        painter.galley(pos2(rect.left() + padding, rect.center().y - galley.size().y / 2.0), galley, colour);
    }

    /// Paints the open list with its top-left at `top_left`, `width` wide, `hovered` row hovered, for
    /// the gallery. A long list shows its empty filter field and the rows round the selected one.
    /// Returns its rect.
    pub fn paint_list(&self, painter: &Painter, top_left: Pos2, width: f32, hovered: Option<usize>) -> Rect {
        let padding = Self::list_padding();
        let row = <spacing::Row as SpacingToken>::VALUE;
        let field = <spacing::Field as SpacingToken>::VALUE;
        let count = self.options.len();
        let long = count > Self::ROWS;
        let header = if long { field + <spacing::Xs as SpacingToken>::VALUE } else { 0.0 };
        let shown = count.min(Self::ROWS);
        let rect = Rect::from_min_size(top_left, vec2(width, header + row * shown as f32 + padding * 2.0));
        let raised = <color::BgRaised as ColorToken>::VALUE;
        let strong = <color::LineStrong as ColorToken>::VALUE;
        Draw::surface(painter, rect, Corner::Control, raised, Some(strong), Elevation::Floating);
        let inner = width - padding * 2.0;
        let first = self.selected.unwrap_or(0).saturating_sub((shown.saturating_sub(1)) / 2).min(count - shown);
        let mut bar = 0.0;
        if long {
            let mut empty = String::new();
            let hint = Text::message(AmmlUiMessage::FilterOptions);
            let at = Rect::from_min_size(rect.min + vec2(padding, padding), vec2(inner, field));
            TextField::new(self.id, &mut empty, TextFieldKind::Search, hint).paint(
                painter,
                at,
                InteractionState::Focused,
                &FieldLook::default(),
            );
            let thumb = <spacing::Scrollbar as SpacingToken>::VALUE;
            bar = thumb + padding;
            let track = row * shown as f32;
            let top = rect.top() + padding + header + track * first as f32 / count as f32;
            let right = rect.right() - padding;
            let size = vec2(thumb, track * shown as f32 / count as f32);
            let at = Rect::from_min_size(pos2(right - thumb, top), size);
            Draw::fill(painter, at, Corner::Small, strong);
        }
        for (slot, index) in (first..first + shown).enumerate() {
            let top = rect.top() + padding + header + row * slot as f32;
            let row_rect = Rect::from_min_size(pos2(rect.left() + padding, top), vec2(inner - bar, row));
            self.paint_option(painter, row_rect, index, hovered == Some(index));
        }
        rect
    }

    fn paint_option(&self, painter: &Painter, rect: Rect, index: usize, hovered: bool) {
        let Some(option) = self.options.get(index) else { return };
        let painter = if option.enabled { painter.clone() } else { InteractionState::Disabled.painter(painter) };
        let selected = *self.selected == Some(index);
        let fill = if selected {
            <color::AccentSoft as ColorToken>::VALUE
        } else if hovered && option.enabled {
            <color::BgHover as ColorToken>::VALUE
        } else {
            Color32::TRANSPARENT
        };
        Draw::fill(&painter, rect, Corner::Small, fill);
        let padding = <spacing::S as SpacingToken>::VALUE;
        let (style, colour) = if selected {
            (Self::SELECTED, <color::AccentHover as ColorToken>::VALUE)
        } else {
            (Self::VALUE, <color::Text as ColorToken>::VALUE)
        };
        let small = IconSize::Small.points();
        if selected {
            let check =
                Rect::from_center_size(pos2(rect.right() - padding - small / 2.0, rect.center().y), vec2(small, small));
            Icon::Check.paint(&painter, check, IconSize::Small, colour);
        }
        let text = UiText::resolve(painter.ctx(), &option.text);
        let room = (rect.width() - padding * 3.0 - small).max(0.0);
        let galley = Draw::galley(&painter, &text, style, colour, TextFit::Truncate(room));
        painter.galley(pos2(rect.left() + padding, rect.center().y - galley.size().y / 2.0), galley, colour);
    }

    // acts on the keys of an open list, and returns the option Enter picked
    fn act(&self, ui: &Ui, state: &mut DropdownState, keys: DropdownKeys, trigger: Id, popup: Id) -> Option<usize> {
        if !keys.any() {
            return None;
        }
        let DropdownKeys { down, up, enter, escape } = keys;
        let matches = self.matches(ui, &state.filter);
        // the options can get fewer while the list is open
        state.highlight = state.highlight.min(matches.len().saturating_sub(1));
        if down {
            state.highlight = self.next_enabled(&matches, state.highlight, 1);
        }
        if up {
            state.highlight = self.next_enabled(&matches, state.highlight, -1);
        }
        if down || up {
            state.reveal = Some(DropdownReveal::Nearest);
        }
        let reached = matches.get(state.highlight).copied();
        let picked = reached.filter(|index| enter && self.options.get(*index).is_some_and(|option| option.enabled));
        if escape || picked.is_some() {
            Popup::close_id(ui.ctx(), popup);
            if state.from_keyboard && self.options.len() > Self::ROWS {
                ui.memory_mut(|memory| memory.request_focus(trigger));
            }
        }
        picked
    }

    // the options the filter leaves, as indexes into all of them
    fn matches(&self, ui: &Ui, typed: &str) -> Vec<usize> {
        let filter = DropdownFilter::new(typed);
        let all = 0..self.options.len();
        if filter.is_empty() {
            return all.collect();
        }
        all.filter(|index| filter.matches(&UiText::resolve(ui.ctx(), &self.options[*index].text))).collect()
    }

    // the next enabled row from `from` in `direction`, or `from` when there is none
    fn next_enabled(&self, matches: &[usize], from: usize, direction: isize) -> usize {
        let mut row = from as isize;
        loop {
            row += direction;
            match usize::try_from(row).ok().and_then(|at| matches.get(at).map(|index| (at, *index))) {
                Some((at, index)) if self.options.get(index).is_some_and(|option| option.enabled) => return at,
                Some(_) => {}
                None => return from,
            }
        }
    }

    // the filter field over a long list; it takes the keyboard when nothing else has it
    fn filter_field(&self, ui: &mut Ui, state: &mut DropdownState, trigger: Id) {
        let id = self.id.with(AmmlUiId::DropdownFilter);
        let width = ui.available_width();
        let before = state.filter.clone();
        let hint = Text::message(AmmlUiMessage::FilterOptions);
        // the field places its parts by hand, so it gets its own child and the rows start below the whole box
        let (slot, _) = ui.allocate_exact_size(vec2(width, <spacing::Field as SpacingToken>::VALUE), Sense::hover());
        let mut child = ui.new_child(UiBuilder::new().max_rect(slot));
        TextField::new(id, &mut state.filter, TextFieldKind::Search, hint).show(&mut child, width);
        // asked after the field is added, so the key that opened the list is not typed into it
        if ui.memory(|memory| memory.focused().is_none_or(|focused| focused == trigger)) {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        let typed = DropdownFilter::new(&state.filter);
        // spaces at the ends and the case of a letter change no match, so the highlight stays
        if typed != DropdownFilter::new(&before) {
            let matches = self.matches(ui, &state.filter);
            let enabled = |index: &usize| self.options.get(*index).is_some_and(|option| option.enabled);
            // with nothing to filter by, the highlight goes back to the selected option
            let selected = self.selected.filter(|_| typed.is_empty());
            let reached = selected.and_then(|selected| matches.iter().position(|index| *index == selected));
            state.highlight = reached.or_else(|| matches.iter().position(enabled)).unwrap_or(0);
            state.offset = 0.0;
            state.reveal = Some(DropdownReveal::Centre);
        }
        ui.add_space(<spacing::Xs as SpacingToken>::VALUE);
    }

    // the scrolled rows, at most `most` high; only the rows in view are laid out
    fn rows(&self, ui: &mut Ui, state: &mut DropdownState, most: usize) -> Option<usize> {
        let row = <spacing::Row as SpacingToken>::VALUE;
        let width = ui.available_width();
        let matches = self.matches(ui, &state.filter);
        if matches.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(width, row), Sense::hover());
            Self::paint_no_match(ui.painter(), rect);
            return None;
        }
        state.highlight = state.highlight.min(matches.len() - 1);
        let view = matches.len().min(most) as f32 * row;
        let mut area = ScrollArea::vertical()
            .id_salt(self.id)
            .max_height(view)
            .min_scrolled_height(view)
            .auto_shrink([false, true]);
        if let Some(reveal) = state.reveal {
            state.scroll_to_highlight(reveal, row, view, matches.len());
            area = area.vertical_scroll_offset(state.offset);
        }
        let mut picked = None;
        let shown = ScrollBar::show(ui, area, false, |ui| {
            let size = vec2(ui.available_width(), row * matches.len() as f32);
            let (all, _) = ui.allocate_exact_size(size, Sense::hover());
            let first = ((ui.clip_rect().top() - all.top()) / row).floor().max(0.0) as usize;
            let end = ((ui.clip_rect().bottom() - all.top()) / row).ceil().max(0.0) as usize;
            for (at, &index) in matches.iter().enumerate().take(end).skip(first) {
                let Some(option) = self.options.get(index) else { continue };
                let top = pos2(all.left(), all.top() + row * at as f32);
                let row_rect = Rect::from_min_size(top, vec2(all.width(), row));
                let sense = if option.enabled { Sense::click() } else { Sense::hover() };
                let response = ui.interact(row_rect, self.id.with((AmmlUiId::DropdownRow, index)), sense);
                let hovered = response.hovered() || state.highlight == at;
                self.paint_option(ui.painter(), row_rect, index, hovered);
                if response.clicked() {
                    picked = Some(index);
                    ui.close();
                }
            }
        });
        // the first pass of a popup only measures it, so the scroll is asked for again after it
        if !ui.is_sizing_pass() {
            state.offset = shown.state.clamped_offset().y;
            state.reveal = None;
        }
        picked
    }

    // where the list goes, and how many rows fit there: below the field when the whole list fits or
    // there is more room than above it
    fn placement(&self, ui: &Ui, response: &Response, popup: Id) -> (RectAlign, usize) {
        let row = <spacing::Row as SpacingToken>::VALUE;
        let gap = <spacing::Xs as SpacingToken>::VALUE;
        let anchor = PopupAnchor::from(response).rect(popup, ui.ctx()).unwrap_or(response.rect);
        let screen = ui.ctx().content_rect();
        let below = screen.bottom() - anchor.bottom() - gap;
        let above = anchor.top() - screen.top() - gap;
        let mut chrome = (Self::list_padding() + <spacing::Border as SpacingToken>::VALUE) * 2.0;
        if self.options.len() > Self::ROWS {
            chrome += <spacing::Field as SpacingToken>::VALUE + <spacing::Xs as SpacingToken>::VALUE;
        }
        let wanted = chrome + row * self.options.len().min(Self::ROWS) as f32;
        let downward = below >= wanted || (above < wanted && below >= above);
        let (align, room) = if downward { (RectAlign::BOTTOM_START, below) } else { (RectAlign::TOP_START, above) };
        let rows = ((room - chrome) / row).floor().max(1.0) as usize;
        (align, rows.min(Self::ROWS))
    }

    fn paint_no_match(painter: &Painter, rect: Rect) {
        let text = UiText::resolve(painter.ctx(), &Text::message(AmmlUiMessage::NoMatch));
        let colour = <color::TextFaint as ColorToken>::VALUE;
        let room = (rect.width() - <spacing::S as SpacingToken>::VALUE * 2.0).max(0.0);
        let galley = Draw::galley(painter, &text, Self::VALUE, colour, TextFit::Truncate(room));
        let left = rect.left() + <spacing::S as SpacingToken>::VALUE;
        painter.galley(pos2(left, rect.center().y - galley.size().y / 2.0), galley, colour);
    }

    // the list panel: `--color-bg-raised`, 1 px `--color-line-strong`, `--radius-control`, Floating
    fn list_frame() -> Frame {
        let padding = Self::list_padding();
        Frame::new()
            .fill(<color::BgRaised as ColorToken>::VALUE)
            .stroke(Draw::border(<color::LineStrong as ColorToken>::VALUE))
            .corner_radius(Corner::Control.radius(Rect::NOTHING))
            .inner_margin(Draw::margin(padding, padding))
            .shadow(Elevation::Floating.shadow())
    }

    fn list_padding() -> f32 {
        <spacing::Xs as SpacingToken>::VALUE
    }
}
