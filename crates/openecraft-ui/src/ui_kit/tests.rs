use super::*;

#[test]
fn primitives_render_in_dark_and_light_themes() {
    for dark in [true, false] {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        ctx.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
        let mut active = 0u8;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _frame = floating_frame(ui.style());
            egui::CentralPanel::default().show(ui, |ui| {
                identity_header(ui, Icon::Symbol, "Relay", "10 / 20 mm", Some("-K1"), |_| {});
                segmented_tabs(ui, "test_tabs", &[(0, "One"), (1, "Two")], &mut active);
                toolbar(ui, |ui| {
                    let _ = severity_chip(ui, Level::Error, "1 error", true);
                    let _ = severity_chip(ui, Level::Warning, "2 warnings", false);
                });
                card(ui, |ui| {
                    card_header(ui, "Section");
                    card_header_with(ui, "Device", |ui| chip(ui, "OK"));
                    hairline(ui);
                    let id = ui.make_persistent_id("toggle");
                    let _ = collapse_toggle(ui, id, "Default", "2", false);
                });
            });
        });
        out.textures_delta.clear();
        assert_eq!(active, 0);
    }
}

#[test]
fn a_row_filled_from_the_right_is_one_line_high() {
    let ctx = egui::Context::default();
    let mut height = 0.0;
    let mut text = String::new();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let top = ui.cursor().top();
        row_from_right(ui, |ui| {
            let _ = ui.button("x");
            let w = ui.available_width();
            ui.add(egui::TextEdit::singleline(&mut text).desired_width(w));
        });
        height = ui.cursor().top() - top;
    })
    .textures_delta
    .clear();
    assert!(height > 0.0 && height < 60.0, "{height}");
}

#[test]
fn cards_in_a_row_stand_side_by_side_with_their_contents_below_each_other() {
    let ctx = egui::Context::default();
    let mut rects = Vec::new();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        rects.clear();
        ui.horizontal_top(|ui| {
            for _ in 0..2 {
                card_column(ui, 200.0, |ui| {
                    rects.push(ui.label("a").rect);
                    rects.push(ui.label("b").rect);
                });
            }
        });
    })
    .textures_delta
    .clear();
    assert!(rects[1].top() >= rects[0].bottom(), "below each other: {rects:?}");
    assert!(rects[2].left() >= rects[0].left() + 200.0 && rects[2].left() < rects[0].left() + 240.0, "side by side: {rects:?}");
}

fn header_rect(dark: bool, density: style::Density) -> egui::Rect {
    let ctx = egui::Context::default();
    style::apply(&ctx);
    ctx.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
    style::density(&ctx, density);
    let mut rect = egui::Rect::NOTHING;
    for _ in 0..2 {
        ctx.run_ui(egui::RawInput::default(), |ui| {
            table("t").num_columns(3).show(ui, |ui| {
                rect = table_header(ui, &["Name", "Pages", ""]);
                for i in 0..3 {
                    ui.label(i.to_string());
                    ui.label("a");
                    ui.label("b");
                    ui.end_row();
                }
            });
        })
        .textures_delta
        .clear();
    }
    rect
}

#[test]
fn a_table_header_renders_in_both_themes_as_high_as_a_row() {
    for dark in [true, false] {
        let r = header_rect(dark, style::Density::Compact);
        assert!(r.width() > 0.0, "{r:?}");
        assert_eq!(r.height(), style::Density::Compact.sizes().interact);
    }
}

#[test]
fn a_table_header_grows_from_compact_to_touch() {
    let heights: Vec<f32> = style::Density::ALL.iter().map(|&d| header_rect(false, d).height()).collect();
    assert!(heights.windows(2).all(|w| w[0] < w[1]), "{heights:?}");
    assert!(heights[2] >= 40.0, "{heights:?}");
}

#[test]
fn the_titles_of_a_table_header_are_readable_on_the_header_surface() {
    for v in [egui::Visuals::dark(), egui::Visuals::light()] {
        let s = style::tones(&v);
        assert_ne!(s.header, s.content);
        assert!(style::contrast(v.strong_text_color(), s.header) >= 4.5);
    }
}

#[test]
fn cards_toolbars_and_toggles_grow_with_the_density() {
    let heights = |d: style::Density| {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        style::density(&ctx, d);
        let mut h = [0.0; 3];
        ctx.run_ui(egui::RawInput::default(), |ui| {
            h[0] = ui.scope(|ui| card(ui, |ui| ui.label("a"))).response.rect.height();
            h[1] = ui.scope(|ui| toolbar(ui, |ui| ui.label("a"))).response.rect.height();
            h[2] = collapse_toggle_rect(ui);
        })
        .textures_delta
        .clear();
        h
    };
    let all = style::Density::ALL.map(heights);
    for pair in all.windows(2) {
        assert!(pair[0].iter().zip(&pair[1]).all(|(a, b)| a < b), "{all:?}");
    }
}

fn collapse_toggle_rect(ui: &mut Ui) -> f32 {
    let top = ui.cursor().top();
    collapse_toggle(ui, ui.make_persistent_id("toggle"), "Default", "", false);
    ui.cursor().top() - top
}

#[test]
fn a_text_field_grows_with_its_text_up_to_a_limit() {
    let ctx = egui::Context::default();
    let mut widths = (0.0, 0.0, 0.0, 0.0);
    ctx.run_ui(egui::RawInput::default(), |ui| {
        widths = (
            field_width(ui, "", 200.0),
            field_width(ui, "Extension of the production hall, building 2, second floor", 200.0),
            field_width(ui, &"W".repeat(400), 200.0),
            field_width(ui, &"W".repeat(400), 600.0),
        );
    })
    .textures_delta
    .clear();
    let (empty, long, huge, wide) = widths;
    assert_eq!(empty, 200.0, "an empty field keeps its width");
    assert!(long > 300.0 && long < FIELD_MAX_WIDTH, "a long name is shown whole: {long}");
    assert_eq!(huge, FIELD_MAX_WIDTH, "but not wider than the limit");
    assert_eq!(wide, 600.0, "a field asked wider than the limit keeps its width");
}
