use amml_i18n::text::UserText;
use amml_ui::state::InteractionState;
use amml_ui::tokens::{ColorToken, color};
use amml_ui::widget::{CornerButton, EntryBadge, EntryButton, PillTone};
use egui::{Rect, Shape, pos2};

use crate::support::{ClickProbe, PaintCapture, Sample, ShapeText};

struct EntryPaint;

impl EntryPaint {
    const RECT: Rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(260.0, 65.0));

    fn mark() -> UserText {
        UserText::from_model("DV".to_owned())
    }

    fn recording() -> EntryBadge {
        EntryBadge::new(PillTone::Danger, Sample::text("Recording"))
    }

    fn button(detail: Option<&str>, badge: Option<EntryBadge>) -> EntryButton {
        EntryButton::new(Self::mark(), Sample::text("Dejavu"), detail.map(Sample::text), badge)
    }

    fn shapes(button: &EntryButton, state: InteractionState) -> Vec<Shape> {
        PaintCapture::shapes(|painter| button.paint(painter, Self::RECT, state))
    }

    fn width(button: EntryButton) -> f32 {
        let harness = ClickProbe::harness(move |ui| {
            let probe =
                EntryButton::new(Self::mark(), Sample::text("Dejavu"), button.detail.clone(), button.badge.clone());
            probe.show(ui)
        });
        harness.state().rect.width()
    }
}

#[test]
fn entry_is_as_tall_as_the_corner_row() {
    let harness = ClickProbe::harness(|ui| EntryPaint::button(Some("6 replays"), None).show(ui));

    assert_eq!(harness.state().rect.height(), CornerButton::HEIGHT);
}

#[test]
fn width_grows_with_the_detail_and_the_badge() {
    let plain = EntryPaint::width(EntryPaint::button(None, None));
    let counted = EntryPaint::width(EntryPaint::button(Some("6 replays and more"), None));
    let badged = EntryPaint::width(EntryPaint::button(None, Some(EntryPaint::recording())));

    assert!(counted > plain, "{counted} is not wider than {plain}");
    assert!(badged > plain, "{badged} is not wider than {plain}");
}

#[test]
fn label_detail_and_badge_are_painted_only_when_given() {
    let full = EntryPaint::shapes(
        &EntryPaint::button(Some("6 replays"), Some(EntryPaint::recording())),
        InteractionState::Rest,
    );
    let bare = EntryPaint::shapes(&EntryPaint::button(None, None), InteractionState::Rest);

    for text in ["DV", "Dejavu", "6 replays", "Recording"] {
        assert!(ShapeText::contains(&full, text), "full entry misses {text}");
    }
    assert!(ShapeText::contains(&bare, "Dejavu"));
    assert!(!ShapeText::contains(&bare, "6 replays"));
    assert!(!ShapeText::contains(&bare, "Recording"));
}

#[test]
fn badge_pill_takes_the_colours_of_its_tone() {
    let shapes = EntryPaint::shapes(&EntryPaint::button(None, Some(EntryPaint::recording())), InteractionState::Rest);

    let fills: Vec<_> = PaintCapture::rects(&shapes).into_iter().map(|rect| rect.fill).collect();
    let dot = shapes.iter().find_map(|shape| if let Shape::Circle(circle) = shape { Some(circle.fill) } else { None });

    assert!(fills.contains(&color::DangerSoft::VALUE), "no danger pill fill in {fills:?}");
    assert_eq!(dot, Some(color::Danger::VALUE));
}

#[test]
fn fill_follows_the_field_ladder() {
    let looks = [
        (InteractionState::Rest, color::BgField::VALUE),
        (InteractionState::Hover, color::BgHover::VALUE),
        (InteractionState::Pressed, color::BgActive::VALUE),
        (InteractionState::Focused, color::BgField::VALUE),
    ];
    for (state, fill) in looks {
        let shapes = EntryPaint::shapes(&EntryPaint::button(Some("6 replays"), None), state);
        let rects = PaintCapture::rects(&shapes);

        assert!(rects.iter().any(|r| r.rect == EntryPaint::RECT && r.fill == fill), "{state:?}: body fill");
    }
}

#[test]
fn only_a_focused_entry_paints_the_focus_ring() {
    let button = EntryPaint::button(Some("6 replays"), None);
    let shadows =
        |state| EntryPaint::shapes(&button, state).iter().filter(|shape| matches!(shape, Shape::Rect(_))).count();

    let rest = shadows(InteractionState::Rest);
    let focused = shadows(InteractionState::Focused);

    assert!(focused > rest, "focused {focused} rect shapes, rest {rest}");
}

#[test]
fn a_click_is_reported() {
    let mut harness = ClickProbe::harness(|ui| EntryPaint::button(Some("6 replays"), None).show(ui));

    ClickProbe::click(&mut harness);

    assert_eq!(harness.state().clicks, 1);
}

#[test]
fn a_disabled_entry_reports_no_click() {
    let mut harness = ClickProbe::harness(|ui| {
        let mut button = EntryPaint::button(Some("6 replays"), None);
        button.enabled = false;
        button.show(ui)
    });

    ClickProbe::click(&mut harness);

    assert_eq!(harness.state().clicks, 0);
}
