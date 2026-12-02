use amml_ui::state::InteractionState;
use amml_ui::tokens::{ColorToken, color};
use amml_ui::widget::{ColourField, ColourValue, FieldLook};
use egui::{Event, Key, Rect, Shape, pos2};

use crate::support::{ClickProbe, PaintCapture, ShapeText};

#[test]
fn parse_accepts_six_and_eight_digits() {
    assert_eq!(
        ColourValue::parse("#4fd1a5", false),
        Some(ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: false })
    );
    assert_eq!(
        ColourValue::parse("#FFFFFF40", true),
        Some(ColourValue { rgba: [0xFF, 0xFF, 0xFF, 0x40], alpha: true })
    );
}

#[test]
fn parse_without_hash_is_accepted() {
    assert_eq!(ColourValue::parse("4FD1A5", false), Some(ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: false }));
}

#[test]
fn parse_keeps_field_alpha_mode() {
    assert_eq!(ColourValue::parse("#4FD1A5", true), Some(ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: true }));
    assert_eq!(ColourValue::parse("#4FD1A540", false), None);
}

#[test]
fn parse_short_form_expands() {
    assert_eq!(ColourValue::parse("#4fa", false), Some(ColourValue { rgba: [0x44, 0xFF, 0xAA, 0xFF], alpha: false }));
    assert_eq!(ColourValue::parse("4fa", true), Some(ColourValue { rgba: [0x44, 0xFF, 0xAA, 0xFF], alpha: true }));
}

#[test]
fn parse_trims_spaces() {
    assert_eq!(
        ColourValue::parse("  #4fd1a5 ", false),
        Some(ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: false })
    );
}

#[test]
fn parse_rejects_bad_digits_and_lengths() {
    for bad in ["#FFG", "#12345", "#1234567", "", "#", "#GGGGGG", "##FFFFFF", "# FFF", "#FFFF"] {
        assert_eq!(ColourValue::parse(bad, false), None, "{bad}");
        assert_eq!(ColourValue::parse(bad, true), None, "{bad}");
    }
}

#[test]
fn filter_typing_keeps_hex_and_caps_length() {
    assert_eq!(ColourValue::filter_typing("#12g4z56789", false), "#124567");
    assert_eq!(ColourValue::filter_typing("#12g4z56789", true), "#12456789");
    assert_eq!(ColourValue::filter_typing("a#b#", false), "ab");
}

#[test]
fn preview_swatch_follows_typed_colour() {
    let mut harness = ClickProbe::harness_with(ColourValue { rgba: [0, 0, 0, 0xFF], alpha: false }, |ui, value| {
        ColourField::new(egui::Id::unique(1), value).show(ui)
    });
    ClickProbe::click(&mut harness);
    harness.event(Event::Text("#4FD1A5".into()));
    harness.run();
    harness.run();
    let shapes: Vec<Shape> = harness.output().shapes.iter().map(|c| c.shape.clone()).collect();
    let rects = PaintCapture::rects(&shapes);
    assert!(rects.iter().any(|r| r.fill == egui::Color32::from_rgb(0x4F, 0xD1, 0xA5)));
    assert_eq!(harness.state().value.rgba, [0, 0, 0, 0xFF]);
}

#[test]
fn hex_is_upper_case() {
    assert_eq!(ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: false }.hex(), "#4FD1A5");
    assert_eq!(ColourValue { rgba: [0xFF, 0xFF, 0xFF, 0x40], alpha: true }.hex(), "#FFFFFF40");
}

#[test]
fn alpha_swatch_is_split() {
    let rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(200.0, 56.0));
    let mut value = ColourValue { rgba: [0xFF, 0xFF, 0xFF, 0x40], alpha: true };
    let shapes = PaintCapture::shapes(|painter| {
        ColourField::new(egui::Id::NULL, &mut value).paint(
            painter,
            rect,
            InteractionState::Rest,
            &FieldLook::default(),
        );
    });
    let rects = PaintCapture::rects(&shapes);
    assert!(rects.iter().any(|r| r.fill == color::CheckerLight::VALUE));
    assert!(rects.iter().any(|r| r.fill == color::CheckerDark::VALUE));
    assert!(rects.iter().any(|r| r.fill == egui::Color32::WHITE), "no solid half");
}

#[test]
fn invalid_keeps_last_colour_and_shows_message() {
    let mut harness =
        ClickProbe::harness_with(ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: false }, |ui, value| {
            ColourField::new(egui::Id::unique(1), value).show(ui)
        });
    ClickProbe::click(&mut harness);
    harness.event(Event::Text("#FFG".into()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().value.rgba, [0x4F, 0xD1, 0xA5, 0xFF]);
    let shapes: Vec<Shape> = harness.output().shapes.iter().map(|c| c.shape.clone()).collect();
    assert!(ShapeText::contains(&shapes, "Use #RRGGBB or #RRGGBBAA."), "{:?}", ShapeText::all(&shapes));
}

#[test]
fn valid_hex_updates_the_value() {
    let mut harness = ClickProbe::harness_with(ColourValue { rgba: [0, 0, 0, 0xFF], alpha: false }, |ui, value| {
        ColourField::new(egui::Id::unique(1), value).show(ui)
    });
    ClickProbe::click(&mut harness);
    harness.event(Event::Text("#4FD1A5".into()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().value.rgba, [0x4F, 0xD1, 0xA5, 0xFF]);
}

#[test]
fn hover_shows_field_and_border() {
    let rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(200.0, 56.0));
    let mut value = ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: false };
    let shapes = PaintCapture::shapes(|painter| {
        ColourField::new(egui::Id::NULL, &mut value).paint(
            painter,
            rect,
            InteractionState::Hover,
            &FieldLook::default(),
        );
    });
    let rects = PaintCapture::rects(&shapes);
    assert!(rects.iter().any(|r| r.rect == rect && r.fill == color::BgField::VALUE));
    assert!(rects.iter().any(|r| r.rect == rect && r.stroke.color == color::LineStrong::VALUE));
}

#[test]
fn escape_restores_stored_swatch() {
    let mut harness = ClickProbe::harness_with(ColourValue { rgba: [0, 0, 0, 0xFF], alpha: false }, |ui, value| {
        ColourField::new(egui::Id::unique(1), value).show(ui)
    });
    ClickProbe::click(&mut harness);
    harness.event(Event::Text("#4FD1A5".into()));
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    let shapes: Vec<Shape> = harness.output().shapes.iter().map(|c| c.shape.clone()).collect();
    let rects = PaintCapture::rects(&shapes);
    assert!(!rects.iter().any(|r| r.fill == egui::Color32::from_rgb(0x4F, 0xD1, 0xA5)));
    assert!(rects.iter().any(|r| r.fill == egui::Color32::BLACK));
}

#[test]
fn filter_and_parse_accept_0x_prefix() {
    assert_eq!(ColourValue::filter_typing("0x4FD1A5", false), "#4FD1A5");
    assert_eq!(ColourValue::filter_typing("0X4FD1A5", false), "#4FD1A5");
    assert_eq!(
        ColourValue::parse("0x4FD1A5", false),
        Some(ColourValue { rgba: [0x4F, 0xD1, 0xA5, 0xFF], alpha: false })
    );
    assert_eq!(ColourValue::parse("0X4fa", false), Some(ColourValue { rgba: [0x44, 0xFF, 0xAA, 0xFF], alpha: false }));
}
