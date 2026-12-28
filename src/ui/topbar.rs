use std::path::Path;

use egui::{Align, Frame, Layout, Margin, Stroke};
use shadcn_egui::components::button::{Button, ButtonSize, ButtonVariant};
use shadcn_egui::components::input::Input;
use shadcn_egui::icons::phosphor;

use crate::ui::theme::{BG_TOPBAR, BORDER_SUBTLE, SPACE_SM};

pub struct TopBarAction {
    pub select_folder_clicked: bool,
    pub rescan_clicked: bool,
    pub open_file_clicked: bool,
}

pub fn show_topbar(
    ui: &mut egui::Ui,
    search_query: &mut String,
    music_dir: Option<&Path>,
) -> TopBarAction {
    let mut select_folder_clicked = false;
    let mut rescan_clicked = false;
    let mut open_file_clicked = false;

    egui::Panel::top("ember_topbar")
        .exact_size(52.0)
        .frame(
            Frame::NONE
                .fill(BG_TOPBAR)
                .inner_margin(Margin::symmetric(16, 8))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let search_width = (ui.available_width() - 360.0).clamp(180.0, 440.0);
                ui.add(
                    Input::new(search_query)
                        .hint("Search songs, artists, albums...")
                        .max_width(search_width)
                        .id_salt("ember_global_search"),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_SM;
                    let folder_label = if music_dir.is_some() {
                        "Change Folder"
                    } else {
                        "Select Folder"
                    };
                    if ui
                        .add(
                            Button::new(folder_label)
                                .icon(phosphor::FOLDER_OPEN)
                                .variant(ButtonVariant::Default)
                                .size(ButtonSize::Sm),
                        )
                        .clicked()
                    {
                        select_folder_clicked = true;
                    }

                    if music_dir.is_some()
                        && ui
                            .add(
                                Button::new("Rescan")
                                    .icon(phosphor::ARROWS_CLOCKWISE)
                                    .variant(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm),
                            )
                            .clicked()
                    {
                        rescan_clicked = true;
                    }

                    if ui
                        .add(
                            Button::new("Open File")
                                .icon(phosphor::FILE_AUDIO)
                                .variant(ButtonVariant::Outline)
                                .size(ButtonSize::Sm),
                        )
                        .clicked()
                    {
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
