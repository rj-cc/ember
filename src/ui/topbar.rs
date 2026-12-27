use std::path::Path;

use egui::{Align, Button, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, TextEdit, Vec2};

use crate::ui::theme::{ACCENT, BG_INPUT, BG_TOPBAR, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY};

pub struct TopBarAction {
    pub select_folder_clicked: bool,
    pub rescan_clicked: bool,
    pub open_file_clicked: bool,
}

pub fn show_topbar(
    ctx: &egui::Context,
    search_query: &mut String,
    music_dir: Option<&Path>,
) -> TopBarAction {
    let mut select_folder_clicked = false;
    let mut rescan_clicked = false;
    let mut open_file_clicked = false;

    egui::TopBottomPanel::top("ember_topbar")
        .exact_height(46.0)
        .frame(
            Frame::NONE
                .fill(BG_TOPBAR)
                .inner_margin(Margin::symmetric(14, 7))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let search_width = (ui.available_width() - 340.0).clamp(200.0, 480.0);
                Frame::NONE
                    .fill(BG_INPUT)
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.set_width(search_width);
                        ui.add(
                            TextEdit::singleline(search_query)
                                .frame(false)
                                .desired_width(f32::INFINITY)
                                .text_color(TEXT_PRIMARY)
                                .hint_text(
                                    RichText::new("Search songs, artists, albums...")
                                        .color(TEXT_MUTED),
                                ),
                        );
                    });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let folder_label = if music_dir.is_some() {
                        "Change Folder"
                    } else {
                        "Select Music Folder"
                    };
                    let folder_btn = Button::new(
                        RichText::new(folder_label)
                            .color(Color32::BLACK)
                            .strong()
                            .size(13.0),
                    )
                    .fill(ACCENT)
                    .corner_radius(CornerRadius::same(18))
                    .min_size(Vec2::new(112.0, 28.0));
                    if ui.add(folder_btn).clicked() {
                        select_folder_clicked = true;
                    }

                    if music_dir.is_some() {
                        let rescan_btn = Button::new(
                            RichText::new("Rescan").color(TEXT_PRIMARY).size(13.0),
                        )
                        .corner_radius(CornerRadius::same(18))
                        .min_size(Vec2::new(66.0, 28.0));
                        if ui.add(rescan_btn).clicked() {
                            rescan_clicked = true;
                        }
                    }

                    let file_btn = Button::new(
                        RichText::new("Open File").color(TEXT_PRIMARY).size(13.0),
                    )
                    .corner_radius(CornerRadius::same(18))
                    .min_size(Vec2::new(76.0, 28.0));
                    if ui.add(file_btn).clicked() {
                        open_file_clicked = true;
                    }
                });
            });
        });

    TopBarAction {
        select_folder_clicked,
        rescan_clicked,
        open_file_clicked,
    }
}
