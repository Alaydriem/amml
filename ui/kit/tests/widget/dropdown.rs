use amml_ui::state::InteractionState;
use amml_ui::tokens::{ColorToken, color};
use amml_ui::widget::{Dropdown, DropdownOption};
use egui::{Event, Key, Modifiers, MouseWheelUnit, Rect, ScrollArea, Shape, TouchPhase, pos2, vec2};
use egui_kittest::Harness;

use crate::support::{ClickLog, ClickProbe, PaintCapture, Sample, ShapeText};

struct Weather;

impl Weather {
    fn options() -> Vec<DropdownOption> {
        let mut options: Vec<DropdownOption> = ["Recorded", "Clear", "Rain", "Thunder"]
            .iter()
            .map(|word| DropdownOption::new(Sample::text(word)))
            .collect();
        options.push(DropdownOption::new(Sample::text("Snow")).enabled(false));
        options
    }
}

#[test]
fn click_opens_and_pick_marks_changed() {
    let mut harness = ClickProbe::harness_with(Some(2), |ui, selected| {
        Dropdown::new(egui::Id::unique(1), selected, Weather::options()).show(ui, 220.0)
    });
    ClickProbe::click(&mut harness);
    let Some(thunder) = ClickProbe::text_rect(&harness, "Thunder") else { panic!("the list did not open") };
    ClickProbe::click_at(&mut harness, thunder.center());
    assert_eq!(harness.state().value, Some(3));
    assert_eq!(harness.state().changes, 1);
    assert!(!ClickProbe::texts(&harness).contains(&"Recorded".to_owned()), "the list did not close");
}

#[test]
fn disabled_option_cannot_be_picked() {
    let mut harness = ClickProbe::harness_with(Some(2), |ui, selected| {
        Dropdown::new(egui::Id::unique(1), selected, Weather::options()).show(ui, 220.0)
    });
    ClickProbe::click(&mut harness);
    let Some(snow) = ClickProbe::text_rect(&harness, "Snow") else { panic!("the list did not open") };
    ClickProbe::click_at(&mut harness, snow.center());
    assert_eq!(harness.state().value, Some(2));
    assert_eq!(harness.state().changes, 0);
}

#[test]
fn escape_closes_without_change() {
    let mut harness = ClickProbe::harness_with(Some(2), |ui, selected| {
        Dropdown::new(egui::Id::unique(1), selected, Weather::options()).show(ui, 220.0)
    });
    ClickProbe::click(&mut harness);
    assert!(ClickProbe::texts(&harness).contains(&"Thunder".to_owned()));
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!ClickProbe::texts(&harness).contains(&"Thunder".to_owned()));
    assert_eq!(harness.state().value, Some(2));
}

#[test]
fn keys_move_and_pick() {
    let mut harness = ClickProbe::harness_with(Some(0), |ui, selected| {
        Dropdown::new(egui::Id::unique(1), selected, Weather::options()).show(ui, 220.0)
    });
    ClickProbe::click(&mut harness);
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        harness.key_press(key);
        harness.run();
    }
    assert_eq!(harness.state().value, Some(2));
}

#[test]
fn placeholder_when_none() {
    let rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(200.0, 54.0));
    let mut selected = None;
    let shapes = PaintCapture::shapes(|painter| {
        Dropdown::new(egui::Id::NULL, &mut selected, Weather::options())
            .placeholder(Sample::text("Choose a scene"))
            .paint(painter, rect, InteractionState::Rest, false);
    });
    let text = shapes.iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == "Choose a scene" => Some(t.galley.job.sections[0].format.color),
        _ => None,
    });
    assert_eq!(text, Some(color::TextFaint::VALUE));
}

#[test]
fn trigger_keeps_its_border_and_open_is_active() {
    let rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(200.0, 54.0));
    let mut selected = Some(2);
    let shapes = PaintCapture::shapes(|painter| {
        Dropdown::new(egui::Id::NULL, &mut selected, Weather::options()).paint(
            painter,
            rect,
            InteractionState::Rest,
            true,
        );
    });
    let rects = PaintCapture::rects(&shapes);
    assert!(rects.iter().any(|r| r.rect == rect && r.fill == color::BgActive::VALUE), "open is not active");
    assert!(rects.iter().any(|r| r.rect == rect && r.stroke.color == color::LineStrong::VALUE));
    assert!(ShapeText::contains(&shapes, "\u{E70E}"), "open shows the up chevron");
}

#[test]
fn two_dropdowns_open_independently() {
    let mut harness = ClickProbe::harness_with((Some(0), Some(1)), |ui, (a, b)| {
        let first = Dropdown::new(egui::Id::unique(1), a, Weather::options()).show(ui, 220.0);
        Dropdown::new(egui::Id::unique(2), b, Weather::options()).show(ui, 220.0);
        first
    });
    ClickProbe::click(&mut harness);
    let texts = ClickProbe::texts(&harness);
    assert_eq!(texts.iter().filter(|t| *t == "Thunder").count(), 1, "{texts:?}");
}

#[test]
fn keys_in_an_open_list_do_not_reach_the_next_widget() {
    // the value is the pick and the clicks of a button under the dropdown
    let mut harness = ClickProbe::harness_with((Some(0), 0_usize), |ui, (selected, clicks)| {
        let dropdown = Dropdown::new(egui::Id::unique(1), selected, Weather::options()).show(ui, 220.0);
        *clicks += usize::from(ui.button("Delete").clicked());
        dropdown
    });
    ClickProbe::tab_and_press(&mut harness, Key::Space);
    for key in [Key::ArrowDown, Key::Enter] {
        harness.key_press(key);
        harness.run();
    }
    assert_eq!(harness.state().value, (Some(1), 0));
}

// 89 options; the ones at 3, 42 and 77 hold "Cave"
struct LongList;

impl LongList {
    const CAVES: [(usize, &'static str); 3] = [(3, "Lush Caves"), (42, "Dripstone Caves"), (77, "Cave Lake")];

    fn options() -> Vec<DropdownOption> {
        (0..89)
            .map(|index| match Self::CAVES.iter().find(|(at, _)| *at == index) {
                Some((_, name)) => DropdownOption::new(Sample::text(name)),
                None => DropdownOption::new(Sample::text(&format!("Option {index:02}"))),
            })
            .collect()
    }

    fn harness(selected: Option<usize>) -> Harness<'static, ClickLog<Option<usize>>> {
        ClickProbe::harness_with(selected, |ui, selected| {
            Dropdown::new(egui::Id::unique(1), selected, Self::options()).show(ui, 220.0)
        })
    }

    fn open(selected: Option<usize>) -> Harness<'static, ClickLog<Option<usize>>> {
        let mut harness = Self::harness(selected);
        ClickProbe::click(&mut harness);
        harness
    }

    // the option rows that can be seen: inside their clip rect and on the screen, not the field that opens them
    fn visible<T>(harness: &Harness<'static, ClickLog<T>>) -> Vec<(String, Rect)> {
        let screen = harness.ctx.content_rect();
        let trigger = harness.state().rect;
        harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(shape) => {
                    let text = shape.galley.text().to_owned();
                    let rect = shape.galley.rect.translate(shape.pos.to_vec2());
                    let row = text.starts_with("Option ") || text.contains("Cave");
                    let seen =
                        clipped.clip_rect.intersect(screen).contains(rect.center()) && !trigger.contains(rect.center());
                    (row && seen).then_some((text, rect))
                }
                _ => None,
            })
            .collect()
    }

    fn names<T>(harness: &Harness<'static, ClickLog<T>>) -> Vec<String> {
        Self::visible(harness).into_iter().map(|(text, _)| text).collect()
    }

    fn type_text<T>(harness: &mut Harness<'static, ClickLog<T>>, text: &str) {
        harness.event(Event::Text(text.to_owned()));
        harness.run();
    }

    fn press<T>(harness: &mut Harness<'static, ClickLog<T>>, key: Key) {
        harness.key_press(key);
        harness.run();
    }
}

#[test]
fn a_long_list_stays_on_the_screen() {
    let harness = LongList::open(None);
    let rows = LongList::visible(&harness);
    assert_eq!(rows.len(), 10, "{rows:?}");
    assert_eq!(rows[0].0, "Option 00");

    // a trigger near the bottom of a small window: the list goes above it and stays inside
    for top in [10.0_f32, 130.0, 240.0] {
        let mut harness = ClickProbe::harness_with(None, move |ui, selected| {
            ui.add_space(top);
            Dropdown::new(egui::Id::unique(1), selected, LongList::options()).show(ui, 220.0)
        });
        harness.set_size(vec2(300.0, 300.0));
        harness.run();
        ClickProbe::click(&mut harness);
        let screen = harness.ctx.content_rect();
        let trigger = harness.state().rect;
        let rows = LongList::visible(&harness);
        assert!(rows.len() >= 3, "top {top}: {rows:?}");
        for (text, rect) in rows {
            assert!(screen.contains_rect(rect), "top {top}: {text} at {rect:?}");
            assert!(!trigger.intersects(rect), "top {top}: {text} covers the trigger");
        }
        let Some(hint) = ClickProbe::text_rect(&harness, "Filter") else { panic!("top {top}: no filter") };
        assert!(screen.contains_rect(hint), "top {top}: filter at {hint:?}");
    }
}

#[test]
fn a_long_list_opens_at_the_selected_option() {
    let harness = LongList::open(Some(60));
    assert!(LongList::names(&harness).contains(&"Option 60".to_owned()), "{:?}", LongList::names(&harness));
}

#[test]
fn the_wheel_scrolls_a_long_list() {
    let mut harness = ClickProbe::harness_with(None, |ui, selected| {
        ScrollArea::vertical()
            .show(ui, |ui| {
                let response = Dropdown::new(egui::Id::unique(1), selected, LongList::options()).show(ui, 220.0);
                ui.add_space(2000.0);
                response
            })
            .inner
    });
    let trigger = harness.state().rect;
    ClickProbe::click(&mut harness);
    let row = LongList::visible(&harness)[4].1;
    harness.hover_at(row.center());
    harness.run();
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Unknown,
        delta: vec2(0.0, -600.0),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let names = LongList::names(&harness);
    assert!(!names.is_empty() && !names.contains(&"Option 00".to_owned()), "{names:?}");
    assert_eq!(harness.state().rect, trigger, "the page behind the list scrolled");
}

#[test]
fn typing_filters_the_list() {
    let mut harness = LongList::open(None);
    LongList::type_text(&mut harness, " cAvE ");
    assert_eq!(LongList::names(&harness), ["Lush Caves", "Dripstone Caves", "Cave Lake"]);
    // Down and Enter act on the matches, and the pick is an index into all options
    LongList::press(&mut harness, Key::ArrowDown);
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, Some(42));
    assert_eq!(harness.state().changes, 1);
    assert!(LongList::names(&harness).is_empty(), "the list did not close");
}

#[test]
fn a_click_on_a_match_picks_it() {
    let mut harness = LongList::open(None);
    let Some(hint) = ClickProbe::text_rect(&harness, "Filter") else { panic!("no filter") };
    // a click in the filter field keeps the list open
    ClickProbe::click_at(&mut harness, hint.center());
    LongList::type_text(&mut harness, "lake");
    let rows = LongList::visible(&harness);
    assert_eq!(rows.len(), 1, "{rows:?}");
    ClickProbe::click_at(&mut harness, rows[0].1.center());
    assert_eq!(harness.state().value, Some(77));
}

#[test]
fn backspace_brings_options_back() {
    let mut harness = LongList::open(None);
    LongList::type_text(&mut harness, "lakex");
    assert!(LongList::names(&harness).is_empty());
    LongList::press(&mut harness, Key::Backspace);
    assert_eq!(LongList::names(&harness), ["Cave Lake"]);
    for _ in 0..4 {
        LongList::press(&mut harness, Key::Backspace);
    }
    assert_eq!(LongList::names(&harness).len(), 10);
}

#[test]
fn no_match_shows_a_message_and_enter_picks_nothing() {
    let mut harness = LongList::open(Some(5));
    LongList::type_text(&mut harness, "zzz");
    assert!(ClickProbe::texts(&harness).contains(&"No match".to_owned()));
    LongList::press(&mut harness, Key::ArrowDown);
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, Some(5));
    assert_eq!(harness.state().changes, 0);
    assert!(ClickProbe::texts(&harness).contains(&"No match".to_owned()), "the list closed");
    // the field still has the keyboard
    for _ in 0..3 {
        LongList::press(&mut harness, Key::Backspace);
    }
    assert_eq!(LongList::names(&harness).len(), 10);
}

#[test]
fn a_disabled_match_cannot_be_picked() {
    let mut harness = ClickProbe::harness_with(None, |ui, selected| {
        let mut options = LongList::options();
        options[77] = DropdownOption::new(Sample::text("Cave Lake")).enabled(false);
        Dropdown::new(egui::Id::unique(1), selected, options).show(ui, 220.0)
    });
    ClickProbe::click(&mut harness);
    LongList::type_text(&mut harness, "lake");
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, None);
}

#[test]
fn the_filter_is_empty_on_the_next_open() {
    let mut harness = LongList::open(None);
    LongList::type_text(&mut harness, "cave");
    LongList::press(&mut harness, Key::Escape);
    assert!(LongList::names(&harness).is_empty(), "Escape did not close");
    ClickProbe::click(&mut harness);
    assert_eq!(LongList::names(&harness).len(), 10);

    // closed by a click outside
    LongList::type_text(&mut harness, "cave");
    ClickProbe::click_at(&mut harness, pos2(700.0, 500.0));
    assert!(LongList::names(&harness).is_empty(), "the click outside did not close");
    ClickProbe::click(&mut harness);
    assert_eq!(LongList::names(&harness).len(), 10);
}

#[test]
fn escape_is_used_up_by_the_open_list() {
    let mut harness = ClickProbe::harness_with((None, 0_usize), |ui, (selected, escapes)| {
        let response = Dropdown::new(egui::Id::unique(1), selected, LongList::options()).show(ui, 220.0);
        *escapes += usize::from(ui.input(|input| input.key_pressed(Key::Escape)));
        response
    });
    ClickProbe::click(&mut harness);
    LongList::press(&mut harness, Key::Escape);
    assert_eq!(harness.state().value, (None, 0));
    assert!(LongList::names(&harness).is_empty());
}

#[test]
fn arrow_keys_keep_the_highlight_in_view() {
    let mut harness = LongList::open(Some(0));
    for _ in 0..20 {
        LongList::press(&mut harness, Key::ArrowDown);
    }
    assert!(LongList::names(&harness).contains(&"Option 20".to_owned()), "{:?}", LongList::names(&harness));
    for _ in 0..15 {
        LongList::press(&mut harness, Key::ArrowUp);
    }
    assert!(LongList::names(&harness).contains(&"Option 05".to_owned()), "{:?}", LongList::names(&harness));
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, Some(5));
}

#[test]
fn a_list_opened_by_the_keyboard_filters_at_once() {
    let mut harness = LongList::harness(None);
    ClickProbe::tab_and_press(&mut harness, Key::Space);
    LongList::type_text(&mut harness, "lake");
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, Some(77));
}

#[test]
fn a_short_list_has_no_filter() {
    let mut harness = ClickProbe::harness_with(None, |ui, selected| {
        let options = LongList::options().into_iter().take(10).collect();
        Dropdown::new(egui::Id::unique(1), selected, options).show(ui, 220.0)
    });
    ClickProbe::click(&mut harness);
    assert_eq!(LongList::names(&harness).len(), 10);
    assert!(!ClickProbe::texts(&harness).contains(&"Filter".to_owned()));
}

#[test]
fn typed_text_does_not_move_the_rows_over_the_filter_field() {
    let mut harness = LongList::open(None);
    let empty = LongList::visible(&harness)[0].1.top();
    LongList::type_text(&mut harness, "o");
    let typed = LongList::visible(&harness)[0].1.top();
    assert_eq!(typed, empty);
}

#[test]
fn an_emptied_filter_highlights_the_selected_option() {
    let mut harness = LongList::open(Some(44));
    LongList::type_text(&mut harness, "x");
    LongList::press(&mut harness, Key::Backspace);
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, Some(44));
}

#[test]
fn a_space_leaves_the_highlight_where_it_is() {
    let mut harness = LongList::open(Some(44));
    LongList::type_text(&mut harness, " ");
    assert!(LongList::names(&harness).contains(&"Option 44".to_owned()), "the list jumped");
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, Some(44));

    // a row the keyboard reached stays reached
    ClickProbe::click(&mut harness);
    LongList::press(&mut harness, Key::ArrowDown);
    LongList::type_text(&mut harness, " ");
    LongList::press(&mut harness, Key::Enter);
    assert_eq!(harness.state().value, Some(45));
}

#[test]
fn enter_acts_on_the_text_typed_in_the_same_frame() {
    let mut harness = LongList::open(Some(5));
    // queued events each get their own frame, so both go straight into the input of one
    let enter =
        Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    harness.input_mut().events.extend([Event::Text("lake".to_owned()), enter]);
    harness.run();
    assert_eq!(harness.state().value, Some(77));
    assert!(LongList::names(&harness).is_empty(), "the list did not close");
}

#[test]
fn the_highlight_stays_in_a_list_that_gets_shorter() {
    let mut harness = ClickProbe::harness_with((None, 89_usize), |ui, (selected, count)| {
        let options = LongList::options().into_iter().take(*count).collect();
        Dropdown::new(egui::Id::unique(1), selected, options).show(ui, 220.0)
    });
    for (key, picked) in [(Key::Enter, 11), (Key::ArrowUp, 10), (Key::ArrowDown, 11)] {
        harness.state_mut().value = (None, 89);
        harness.run();
        ClickProbe::click(&mut harness);
        for _ in 0..15 {
            LongList::press(&mut harness, Key::ArrowDown);
        }
        harness.state_mut().value.1 = 12;
        harness.run();
        LongList::press(&mut harness, key);
        if key != Key::Enter {
            LongList::press(&mut harness, Key::Enter);
        }
        assert_eq!(harness.state().value.0, Some(picked), "{key:?}");
    }
}
