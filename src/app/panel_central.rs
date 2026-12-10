use eframe::egui;
use egui::{Color32, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Vec2};

use super::constants::{
    COLOR_ACCENT_ORANGE, COLOR_BG, COLOR_BORDER_MEDIUM, COLOR_BORDER_SUBTLE, COLOR_BTN_BLUE,
    COLOR_CARD_SURFACE, COLOR_LABEL_BLUE, COLOR_PREVIEW_BG, COLOR_PRIMARY_BORDER,
    COLOR_PRIMARY_TRANSLUCENT, COLOR_TEXT, COLOR_TEXT_SECONDARY,
};
use super::extras::{
    card_badge, layer_uv, visible_indices, AuxKind, AuxView, Channel, FormatFilter, SortMode,
    ViewerOptions, CUBE_FACE_NAMES,
};
use super::grid_layout::{GridMetrics, GridRowKind, GroupedGridLayout};
use super::search::SearchQuery;
use super::state::{AboutSection, AppState, FolderGallery, PreviewState, Tab};
use super::widgets::{
    brighten_color, ghost_button, guide_card, paint_checkerboard, paint_texture_fitted,
};

pub(super) fn draw(state: &mut AppState, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(COLOR_BG)
                .inner_margin(egui::Margin::symmetric(16.0, 16.0)),
        )
        .show(ctx, |ui| {
            if state.show_about {
                set_thumbnail_demand(state, &[]);
                draw_about(state, ui);
                return;
            }

            if state.show_logs {
                set_thumbnail_demand(state, &[]);
                draw_logs(state, ui);
                return;
            }

            if state.show_tweaks {
                set_thumbnail_demand(state, &[]);
                draw_tweaks(state, ui);
                return;
            }

            if state.active_tab().is_some_and(|t| t.show_full_preview) {
                set_thumbnail_demand(state, &[]);
                draw_full_preview(state, ctx, ui);
                return;
            }

            draw_grid(state, ctx, ui);
        });
}

fn set_thumbnail_demand(state: &mut AppState, indices: &[usize]) {
    let tab_id = state.active_tab_id;
    let selected = if state.show_about || state.show_logs || state.show_tweaks {
        None
    } else {
        state.active_tab().and_then(|tab| {
            let index = tab.selected_index?;
            AppState::dds_by_index(tab, index)?;
            Some((tab.id, index))
        })
    };
    state.previews.set_visible_thumbnails(
        indices
            .iter()
            .filter_map(|index| tab_id.map(|id| (id, *index))),
        selected,
    );
    if let Some((tab_id, index)) = selected {
        state.enqueue_preview_load(tab_id, index);
    }
}

#[allow(clippy::too_many_lines)]
fn draw_about(state: &mut AppState, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("About TEXembed")
                .color(COLOR_TEXT)
                .strong()
                .size(18.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghost_button(ui, "BACK TO PREVIEWS", Vec2::new(132.0, 28.0)).clicked() {
                state.show_about = false;
            }
        });
    });
    ui.add_space(12.0);

    ui.horizontal(|ui| {
        if about_tab_button(
            ui,
            "General Guide",
            state.about_section == AboutSection::Guide,
        )
        .clicked()
        {
            state.about_section = AboutSection::Guide;
        }
        if about_tab_button(
            ui,
            "Dithering doc",
            state.about_section == AboutSection::Argb,
        )
        .clicked()
        {
            state.about_section = AboutSection::Argb;
        }
    });
    ui.add_space(8.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Frame::none()
            .fill(COLOR_CARD_SURFACE)
            .stroke(egui::Stroke::new(1.0_f32, COLOR_BORDER_SUBTLE))
            .rounding(10.0)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());

                if state.about_section == AboutSection::Argb {
                    draw_about_argb(ui);
                    return;
                }

                ui.label(egui::RichText::new("TEXembed is an unofficial tool for the PC version of Split/Second - Velocity, designed to manage and extract .textures and .streamtex files. It loads these two file extensions, provides a preview of the DDS files inside them, and allows you to export them or replace them with new ones.").color(COLOR_TEXT).size(14.0));

                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new("Guide & Rules:")
                        .color(COLOR_LABEL_BLUE)
                        .size(16.0)
                        .strong(),
                );
                ui.add_space(8.0);

                guide_card(ui, "1. Getting Started", |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Open your files by dragging and dropping them into the window, or use the Open buttons on the left panel. To view multiple files at once, use the Open folder view feature. When dragging multiple files, you can choose to open them in Shared view (combined) or Separate tabs.")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        )
                        .wrap(),
                    );
                });

                guide_card(ui, "2. Navigating Textures", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Click any texture in the grid to view its properties in the right Inspector panel. You can switch between open files using")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        );
                        ui.label(egui::RichText::new("Ctrl + Tab").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(
                            egui::RichText::new("and close the current one with")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        );
                        ui.label(egui::RichText::new("Ctrl + W").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new(".").color(COLOR_TEXT).size(14.0));
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Press")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        );
                        ui.label(egui::RichText::new("Ctrl + F").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(
                            egui::RichText::new("to search textures by name. The grid filters as you type, Enter selects the first match, and Esc closes the search.")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        );
                    });
                });

                guide_card(ui, "3. Inspecting Details", |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Click the preview image in the Inspector to open the Full Preview mode. Here, you can use your mouse wheel to zoom, drag to pan, and click Reset to restore the view. To check alpha channels, toggle the Transparency background checkbox.")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        )
                        .wrap(),
                    );
                });

                guide_card(ui, "4. Exporting", |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("You can export the selected texture as a DDS (and optionally PNG) from the Inspector, or use Export all as DDS to extract every texture in the current tab into a folder.")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        )
                        .wrap(),
                    );
                });

                guide_card(ui, "5. Replacing Textures (Strict Rules)", |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("To modify the game's textures, select an item and click Replace. Your new DDS file MUST meet these technical requirements:")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        )
                        .wrap(),
                    );

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("• Dimensions:").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("The width and height must match the original texture exactly.").color(COLOR_TEXT).size(14.0));
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("• Mipmaps:").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("The number of mipmaps must be identical.").color(COLOR_TEXT).size(14.0));
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("• Compression Format:").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("The pixel format must match the original (e.g., BC1, BC3). Note: Obsolete DXT4 textures can be replaced directly with DXT5 (the tool will automatically normalize the format).").color(COLOR_TEXT).size(14.0));
                    });

                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Psst — you don't have to go through the file dialog every time. Just drag a DDS file straight onto the preview thumbnail in the Inspector and drop it there; it replaces the texture instantly, same as clicking Replace.")
                                .color(COLOR_TEXT_SECONDARY)
                                .italics()
                                .size(13.0),
                        )
                        .wrap(),
                    );
                });

                guide_card(ui, "6. Saving Your Work", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("Replacing a texture keeps the change in memory and reveals an Undo button if you make a mistake. Once you are satisfied, press").color(COLOR_TEXT).size(14.0));
                        ui.label(egui::RichText::new("Ctrl + S").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("or click Save changes to write the modified container file to your disk.").color(COLOR_TEXT).size(14.0));
                    });
                });

                guide_card(ui, "7. Batch Replace", |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Instead of replacing textures one by one, open a file and use the Batch Replace... button in the Tools section of the Inspector panel. It matches every texture in the current file against a folder of DDS files and replaces them all at once.")
                                .color(COLOR_TEXT)
                                .size(14.0),
                        )
                        .wrap(),
                    );

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("• Replacement folder:").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("Click Browse... and pick the folder that contains your replacement DDS files.").color(COLOR_TEXT).size(14.0));
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("• Matching rule:").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("Exact name matches by filename (recommended). Index matches by the texture's position, using files named 0.dds, 1.dds, and so on. Several entries can share one name; Export All suffixes those with _<index> (name_12.dds) and Batch Replace routes such files back to their exact entry.").color(COLOR_TEXT).size(14.0));
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("• Scan Folder:").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("Previews the matches before anything changes. Each row shows the entry's index, name and dimensions, plus the source file it matched with, so same-named entries stay distinguishable. Every texture shows whether it's ready, mismatched (wrong dimensions/mipmaps/format), or has no matching file, and any leftover files are listed as unused.").color(COLOR_TEXT).size(14.0));
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("• Apply Matched:").color(COLOR_TEXT).strong().size(14.0));
                        ui.label(egui::RichText::new("Replaces every ready texture in one step, still in memory. The same Undo and Save changes workflow from Section 6 applies afterwards.").color(COLOR_TEXT).size(14.0));
                    });

                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Psst — the same technical requirements from Section 5 (matching dimensions, mipmaps, and compression format) still apply to every file in the batch; mismatched ones are simply skipped and reported instead of applied.")
                                .color(COLOR_TEXT_SECONDARY)
                                .italics()
                                .size(13.0),
                        )
                        .wrap(),
                    );
                });

                ui.add_space(6.0);
                ui.label(egui::RichText::new("Need help? Check the Logs panel for detailed operations and error messages.").color(COLOR_TEXT_SECONDARY).size(13.0));

                ui.add_space(24.0);
                ui.label(
                    egui::RichText::new("CREDITS")
                        .color(Color32::from_rgb(255, 215, 0))
                        .size(18.0)
                        .strong(),
                );
                ui.label(egui::RichText::new("SPECIAL THANKS TO :").color(COLOR_TEXT_SECONDARY).size(14.0));

                ui.add_space(10.0);

                ui.label(egui::RichText::new("Lahvuun").color(COLOR_TEXT).size(16.0).strong());
                let (name_line_rect, _) =
                    ui.allocate_exact_size(Vec2::new(160.0, 6.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        Pos2::new(name_line_rect.left(), name_line_rect.center().y),
                        Pos2::new(name_line_rect.right(), name_line_rect.center().y),
                    ],
                    egui::Stroke::new(2.0_f32, COLOR_LABEL_BLUE),
                );
                ui.label(
                    egui::RichText::new("Released the base source for texture analysis and extraction.")
                        .color(COLOR_TEXT_SECONDARY)
                        .size(13.0),
                );

                ui.add_space(12.0);

                ui.label(egui::RichText::new("Selter").color(COLOR_TEXT).size(16.0).strong());
                let (name_line_rect, _) =
                    ui.allocate_exact_size(Vec2::new(160.0, 6.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        Pos2::new(name_line_rect.left(), name_line_rect.center().y),
                        Pos2::new(name_line_rect.right(), name_line_rect.center().y),
                    ],
                    egui::Stroke::new(2.0_f32, COLOR_ACCENT_ORANGE),
                );
                ui.label(
                    egui::RichText::new("Tool testing and lot of suggestions for improvement and optimization.")
                        .color(COLOR_TEXT_SECONDARY)
                        .size(13.0),
                );
            });
    });
}

fn about_tab_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let (fill, stroke, text_color) = if active {
        (
            COLOR_PRIMARY_TRANSLUCENT,
            egui::Stroke::new(1.0_f32, COLOR_PRIMARY_BORDER),
            COLOR_TEXT,
        )
    } else {
        (
            Color32::from_white_alpha(10),
            egui::Stroke::new(1.0_f32, COLOR_BORDER_MEDIUM),
            COLOR_TEXT_SECONDARY,
        )
    };
    let inner = egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(label)
                        .color(text_color)
                        .strong()
                        .size(12.0),
                )
                .selectable(false),
            );
        });
    // The frame itself does not sense clicks, so register a clickable region
    // over the exact rectangle it occupies.
    ui.interact(
        inner.response.rect,
        ui.id().with(("about_tab", label)),
        egui::Sense::click(),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

#[allow(clippy::too_many_lines)]
fn draw_about_argb(ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new("Dithering doc")
            .color(COLOR_LABEL_BLUE)
            .size(18.0)
            .strong(),
    );
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new("Some color schemes look grainy or banded on gradients, because they are stored with a compressed format (the main one is BC1 / DXT1). Using a different format — uncompressed A8R8G8B8 (ARGB) — removes that dithering, so the gradients show up clear and smooth.")
                .color(COLOR_TEXT)
                .size(14.0),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("• To fix it, turn on the .textures option in the Tweaks panel (the last button on the left). It lets you put your own DDS design into that .textures texture even if its compression is different.")
                .color(COLOR_TEXT)
                .size(14.0),
        );
    });
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("• Keep in mind this only applies to .textures files. For .streamtex there are separate checkboxes, explained in the same Tweaks panel.")
                .color(COLOR_TEXT)
                .size(14.0),
        );
    });

    guide_card(ui, "File structure (the knowledge)", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(
                    "• .streamtex: a plain sequence of records, each [u32 length][full DDS].",
                )
                .color(COLOR_TEXT)
                .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("• .textures (SXET container): header + catalog table + 12-byte catalog entries + static records. The streamed catalog (tex_data_size == 0) describes records stored in the external .streamtex file.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("• Each 12-byte entry: [record offset][pointer][data_off]. For streamed entries, data_off is the ABSOLUTE offset of the record's length prefix inside the .streamtex.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("• Static record fields: pf @ +12 (0x21 = DXT1, 0x24 = DXT4/DXT5, 0x02 = A8R8G8B8), mips @ +20, width @ +24, height @ +28.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
    });

    guide_card(ui, "The two rules that break things", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("1. Records are located by their absolute data_off — the engine does not walk the file sequentially. When one record changes size, every later record shifts; if the catalog offsets are stale, the game reads the wrong data (for example a black shadow rectangle).")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("2. The menu's streamed loader only accepts uncompressed records with a single mip level (mip 0). A full mip chain makes the vehicle fail to render entirely — no crash, the car just does not appear.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
    });

    guide_card(ui, "Use SSDC v2", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("Make sure you use the SSDC v2 build. In this build, an ARGB-compressed paint is displayed without any problem — no extra patch is needed.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("The same ~6 MB cap applies to frontend and UI .streamtex files: the game sets a fixed limit for them, and a .streamtex larger than that cannot be handled and will crash the game.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });

        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new("Psst — the two .streamtex options are completely optional and are mainly placed for testing. If you are not sure how to use them correctly, there is no need to enable them.")
                    .color(COLOR_TEXT_SECONDARY)
                    .italics()
                    .size(13.0),
            )
            .wrap(),
        );
    });

    guide_card(ui, "How TEXembed automates this", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("• Allow different compression & size: lets a .streamtex record be replaced with any format or size and rewrites the record length prefix on save. Uncompressed (A8R8G8B8) replacements are reduced to mip 0 (mips=1).")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("• Auto-patch paired .textures on save: after saving a .streamtex, the sibling .textures file is updated — the streamed-catalog data_off offsets are recomputed from the new record layout and the records' pf/mips/width/height are synced from the new DDS headers.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });

        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new("Psst — both options now live in the Tweaks panel (the last button on the left). The auto-patch only works when the same-named .textures sits in its proper folder next to the .streamtex; do not use the size-changing option on a standalone .streamtex that has no paired .textures.")
                    .color(COLOR_TEXT_SECONDARY)
                    .italics()
                    .size(13.0),
            )
            .wrap(),
        );
    });

    guide_card(
        ui,
        "Related: changing the compression of an embedded .textures texture",
        |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new("By default, replacing a texture requires an identical compression format (for example BC1 with BC1). The \"Allow different compression for .textures\" option — the first card in the Tweaks panel (the last button on the left) — relaxes that rule for .textures files: it lets you swap in a different compression, such as ARGB (uncompressed) or any other format the game supports (for example BC1 to BC3), and on save the catalog sizes and the static records are patched automatically so the game loads the new format. It is off by default.")
                        .color(COLOR_TEXT)
                        .size(14.0),
                )
                .wrap(),
            );

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new("• What is relaxed:").color(COLOR_TEXT).strong().size(14.0));
                ui.label(egui::RichText::new("the compression format may differ from the original. The width, height and mip count must still match exactly.").color(COLOR_TEXT).size(14.0));
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new("• How to use it:").color(COLOR_TEXT).strong().size(14.0));
                ui.label(egui::RichText::new("open a .textures file, select a texture, tick the checkbox, then Replace with the new-format DDS (or run Batch Replace with the checkbox enabled) and save with Ctrl + S. A log note tells you when the header is patched.").color(COLOR_TEXT).size(14.0));
            });

            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Psst — this option only applies to .textures files; the .streamtex options in the Tweaks panel (the last button on the left) handle .streamtex records instead.")
                        .color(COLOR_TEXT_SECONDARY)
                        .italics()
                        .size(13.0),
                )
                .wrap(),
            );
        },
    );

    guide_card(ui, "Step-by-step workflow", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("1. Make sure you use the SSDC v2 build (see above).")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("2. Open the bodypaint.textures of the car you want.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("3. In the Tweaks panel (the last button on the left), turn on the .textures option.").color(COLOR_TEXT).size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("4. Select the body-paint texture and replace it with your A8R8G8B8 (ARGB) DDS using Replace or drag & drop.").color(COLOR_TEXT).size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(
                    "5. Save with Ctrl+S. The log tells you when the header is patched.",
                )
                .color(COLOR_TEXT)
                .size(14.0),
            );
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("6. Launch the game and check the car.")
                    .color(COLOR_TEXT)
                    .size(14.0),
            );
        });
    });

    ui.add_space(6.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new("Psst — keep the same width, height and mip count as the original texture; only the compression format may differ in this workflow.")
                .color(COLOR_TEXT_SECONDARY)
                .italics()
                .size(13.0),
        )
        .wrap(),
    );
}

fn draw_logs(state: &mut AppState, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Logs")
                .color(COLOR_TEXT)
                .strong()
                .size(18.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghost_button(ui, "CLEAR", Vec2::new(70.0, 28.0)).clicked() {
                state.logs.clear();
            }
            if ghost_button(ui, "BACK TO PREVIEWS", Vec2::new(132.0, 28.0)).clicked() {
                state.show_logs = false;
            }
        });
    });
    ui.add_space(12.0);

    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .show(ui, |ui| {
            egui::Frame::none()
                .fill(COLOR_CARD_SURFACE)
                .stroke(egui::Stroke::new(1.0_f32, COLOR_BORDER_SUBTLE))
                .rounding(10.0)
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    for line in &state.logs {
                        ui.label(egui::RichText::new(line).color(COLOR_TEXT).monospace());
                    }
                });
        });
}

fn draw_tweaks(state: &mut AppState, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Tweaks")
                .color(COLOR_TEXT)
                .strong()
                .size(18.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghost_button(ui, "BACK TO PREVIEWS", Vec2::new(132.0, 28.0)).clicked() {
                state.show_tweaks = false;
            }
        });
    });
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "These are advanced switches that change how TEXembed checks and rewrites textures when you replace and save. They are all OFF by default — leaving them off is the safest choice. Turn one on only when you actually need it and you understand what it does.",
            )
            .color(COLOR_TEXT_SECONDARY)
            .size(13.0),
        )
        .wrap(),
    );
    ui.add_space(12.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Frame::none()
            .fill(COLOR_CARD_SURFACE)
            .stroke(egui::Stroke::new(1.0_f32, COLOR_BORDER_SUBTLE))
            .rounding(10.0)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());

                tweak_card(
                    ui,
                    &mut state.patch_header_on_replace,
                    "Allow different compression for .textures (patch header on save)",
                    "Normally, when you replace a texture inside a .textures file, the new DDS must use exactly the same compression as the original (for example BC1 stays BC1). Turn this on to allow a different compression for the replacement — such as ARGB (uncompressed) or any other format the game supports, for example BC1 to BC3. TEXembed then rewrites the file's internal header and records on save so the game still reads it correctly.",
                    "Leave this OFF unless a replacement keeps getting skipped for a compression mismatch. The width, height and mip count must still match the original exactly — this only relaxes the compression format.",
                );

                tweak_card(
                    ui,
                    &mut state.resize_on_replace,
                    "Allow a different size and mip count on replace (patch the record on save)",
                    "Normally a replacement must have exactly the same width, height and mip count as the texture you are replacing. Turn this on to allow a completely different size and mip count instead (for example a 2048x2048 with a full mip chain in place of a 1024x1024 single mip). This applies to the items inside the .textures you opened, and also to .streamtex records. On save TEXembed rewrites the file's own header — for a .textures that means the record that sits before the DDS (format, mips, width, height) and the catalog sizes; for a .streamtex it means the record's length prefix. The DDS header is stored as-is, so whatever format and dimensions you bring are used.",
                    "Leave this OFF for normal edits and keep the original size and mips. Use it only when you really need a different resolution, and keep the paired-file options in mind for .streamtex: a standalone .streamtex with no same-named .textures next to it should not be resized, because the record locations cannot be fixed. If you are not sure you need this, keep it off. Important: this option is not recommended at all for volumetric (3D) textures — the ones that have depth, not just width and height. Their depth cannot be resized, so a mismatched replacement is simply rejected.",
                );

                tweak_card(
                    ui,
                    &mut state.streamtex_allow_resize,
                    "Allow different compression and size for .streamtex records",
                    "The same idea as the .textures option above, but for records inside a .streamtex: it lets you swap in a different compression (for example DXT1 to A8R8G8B8) and also a different size. The new image is stored as-is and the record's length value is rewritten when you save. When the paired .textures file sits next to it with the same name, that file is updated automatically too, so the two stay in sync. Uncompressed (ARGB) replacements are reduced to mip 0 (a single mip level), because the game's menu only accepts that form.",
                    "Keep this OFF unless you deliberately need it — it is fully optional and mainly meant for testing. Do not use it on a standalone .streamtex whose same-named .textures is not in its proper folder next to it: without that file the record locations cannot be fixed and the game will read broken data. If you are not sure how to use it correctly, there is no need to enable it.",
                );

                tweak_card(
                    ui,
                    &mut state.streamtex_patch_sidecar,
                    "Auto-patch the paired .textures when saving a .streamtex",
                    "A .streamtex is paired with a sibling .textures that stores where each record lives. When you change a record's size, every later record shifts, so those stored locations become stale and the game reads the wrong data. Turn this on and, after saving the .streamtex, TEXembed updates the paired .textures too — it recomputes the record offsets and syncs each record's format, mips, width and height from the new DDS headers.",
                    "Keep this ON together with the option above whenever you change a record's size, otherwise the game may show wrong or broken textures. If you only replace records with the identical size, this is not needed.",
                );

                ui.add_space(4.0);
                egui::Frame::none()
                    .fill(COLOR_CARD_SURFACE)
                    .stroke(egui::Stroke::new(1.0_f32, COLOR_BORDER_SUBTLE))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            egui::RichText::new("Note — frontend / UI .streamtex")
                                .color(COLOR_LABEL_BLUE)
                                .strong()
                                .size(14.0),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "The game sets a fixed cap for these: a frontend or UI .streamtex larger than about 6 MB cannot be handled and will crash the game. Both .streamtex options above are completely optional and are mainly here for testing — if you are not sure how to use them correctly, simply leave them off.",
                                )
                                .color(COLOR_TEXT_SECONDARY)
                                .size(13.0),
                            )
                            .wrap(),
                        );
                    });
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn tweak_card(ui: &mut egui::Ui, value: &mut bool, title: &str, plain: &str, safe: &str) {
    egui::Frame::none()
        .fill(COLOR_CARD_SURFACE)
        .stroke(egui::Stroke::new(1.0_f32, COLOR_BORDER_SUBTLE))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.checkbox(
                    value,
                    egui::RichText::new(title)
                        .color(COLOR_TEXT)
                        .strong()
                        .size(15.0),
                );
            });
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(egui::RichText::new(plain).color(COLOR_TEXT).size(14.0)).wrap(),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Safest use:")
                        .color(COLOR_LABEL_BLUE)
                        .strong()
                        .size(13.0),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(safe)
                            .color(COLOR_TEXT_SECONDARY)
                            .size(13.0),
                    )
                    .wrap(),
                );
            });
        });
    ui.add_space(12.0);
}

fn paint_unsaved_badge(ui: &egui::Ui, rect: Rect) {
    let painter = ui.painter();
    let center = Pos2::new(rect.right() - 11.0, rect.top() + 11.0);

    painter.circle_filled(center, 7.0, Color32::from_black_alpha(150));
    painter.circle_filled(center, 4.5, COLOR_ACCENT_ORANGE);
}

#[allow(clippy::too_many_arguments)]
fn draw_texture_card(
    ui: &mut egui::Ui,
    state: &AppState,
    tab_id: usize,
    index: usize,
    card_size: f32,
    is_selected: bool,
    is_multi: bool,
    is_unsaved: bool,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(card_size), Sense::hover());
    let response = ui.interact(
        rect,
        ui.id().with(("texture_card", tab_id, index)),
        Sense::click(),
    );

    if !ui.clip_rect().intersects(rect) {
        return response.on_hover_cursor(CursorIcon::PointingHand);
    }

    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let response = response.on_hover_ui(|ui| {
        let Some(dds) = state
            .tab_by_id(tab_id)
            .and_then(|tab| AppState::dds_by_index(tab, index))
        else {
            return;
        };
        let name = if dds.name.is_empty() {
            format!("texture_{index}")
        } else {
            dds.name.clone()
        };
        ui.label(egui::RichText::new(name).strong());
        ui.label(format!(
            "{}x{} | {} | {} mip{}",
            dds.width,
            dds.height,
            super::preview::format_pixel_format(dds.bytes.as_ref()),
            dds.mipmap_count,
            if dds.mipmap_count == 1 { "" } else { "s" }
        ));
        match card_badge(dds.bytes.as_ref()) {
            Some("CUBE") => {
                ui.label("Cubemap (6 faces)");
            }
            Some(_) => {
                ui.label("Volume texture (3D)");
            }
            None => {}
        }
        if is_unsaved {
            ui.colored_label(COLOR_ACCENT_ORANGE, "Modified - not saved yet");
        }
        ui.label(
            egui::RichText::new("Ctrl+click: multi-select | Shift+click: range")
                .color(COLOR_TEXT_SECONDARY)
                .size(11.0),
        );
    });

    let painter = ui.painter();
    let is_hovered = response.hovered();
    let draw_rect = rect;
    let rounding = egui::Rounding::same(4.0);

    if is_hovered {
        let shadow_rect = draw_rect.translate(Vec2::new(0.0, 3.0));
        painter.rect_filled(shadow_rect, rounding, Color32::from_black_alpha(90));
    }

    let bg = if is_hovered {
        brighten_color(COLOR_PREVIEW_BG, 1.14)
    } else if is_selected || is_multi {
        brighten_color(COLOR_PREVIEW_BG, 1.08)
    } else {
        COLOR_PREVIEW_BG
    };
    painter.rect_filled(draw_rect, rounding, bg);
    painter.rect_stroke(
        draw_rect,
        rounding,
        egui::Stroke::new(1.0_f32, COLOR_BORDER_SUBTLE),
    );

    if state.show_transparency_bg {
        paint_checkerboard(
            ui,
            draw_rect.shrink(4.0),
            (card_size / 12.0).max(6.0),
            Color32::from_rgb(38, 38, 42),
            Color32::from_rgb(26, 26, 30),
        );
    }
    if let Some(PreviewState::Ready(texture)) = state.previews.get(&(tab_id, index)) {
        paint_texture_fitted(ui, draw_rect.shrink(4.0), texture);
    }

    if let Some(badge) = state
        .tab_by_id(tab_id)
        .and_then(|tab| AppState::dds_by_index(tab, index))
        .and_then(|dds| card_badge(dds.bytes.as_ref()))
    {
        paint_card_badge(ui, draw_rect, badge);
    }

    if is_unsaved {
        painter.rect_stroke(
            draw_rect.shrink(1.0),
            rounding,
            egui::Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(
                    COLOR_ACCENT_ORANGE.r(),
                    COLOR_ACCENT_ORANGE.g(),
                    COLOR_ACCENT_ORANGE.b(),
                    170,
                ),
            ),
        );
        paint_unsaved_badge(ui, draw_rect);
    }

    if is_selected || is_multi {
        painter.rect_stroke(
            draw_rect,
            rounding,
            egui::Stroke::new(2.0_f32, COLOR_BTN_BLUE),
        );
    } else if is_hovered {
        painter.rect_stroke(
            draw_rect,
            rounding,
            egui::Stroke::new(1.5_f32, COLOR_PRIMARY_BORDER),
        );
    }
    if is_multi {
        paint_check_mark(ui, draw_rect);
    }

    response
}

/// Small pill in the top-left corner ("CUBE" / "3D").
fn paint_card_badge(ui: &egui::Ui, rect: Rect, text: &str) {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        text.to_string(),
        FontId::new(10.0, FontFamily::Proportional),
        COLOR_ACCENT_ORANGE,
    );
    let pos = rect.left_top() + Vec2::new(8.0, 7.0);
    let pill = Rect::from_min_size(pos, galley.size()).expand2(Vec2::new(4.0, 2.0));
    painter.rect_filled(
        pill,
        egui::Rounding::same(3.0),
        Color32::from_black_alpha(170),
    );
    painter.galley(pos, galley, COLOR_ACCENT_ORANGE);
}

/// Round check mark in the bottom-left corner of a multi-selected card.
fn paint_check_mark(ui: &egui::Ui, rect: Rect) {
    let painter = ui.painter();
    let c = Pos2::new(rect.left() + 14.0, rect.bottom() - 14.0);
    painter.circle_filled(c, 8.0, COLOR_BTN_BLUE);
    painter.add(egui::Shape::line(
        vec![
            c + Vec2::new(-3.5, 0.5),
            c + Vec2::new(-1.0, 3.0),
            c + Vec2::new(4.0, -3.0),
        ],
        egui::Stroke::new(2.0_f32, Color32::WHITE),
    ));
}

#[allow(clippy::too_many_lines, clippy::float_cmp)]
/// What the Full Preview toolbar needs to know about the selected texture.
struct ViewerInfo {
    width: u32,
    height: u32,
    mip_levels: usize,
    depth: u32,
    is_cube: bool,
    has_original: bool,
}

fn draw_viewer_toolbar(state: &mut AppState, ui: &mut egui::Ui, info: &ViewerInfo) {
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
    ui.horizontal_wrapped(|ui| {
        // Channel isolation.
        ui.label(
            egui::RichText::new("Channel")
                .color(COLOR_TEXT_SECONDARY)
                .size(12.0),
        );
        for channel in Channel::ALL {
            if chip(ui, channel.label(), state.x.viewer.channel == channel).clicked() {
                state.x.viewer.channel = channel;
            }
        }
        ui.add_space(6.0);

        // Mip level.
        if info.mip_levels > 1 {
            let level = state.x.viewer.mip.min(info.mip_levels - 1);
            let dims = |l: usize| ((info.width >> l).max(1), (info.height >> l).max(1));
            let (w, h) = dims(level);
            egui::ComboBox::from_id_salt("viewer_mip")
                .selected_text(format!("Mip {level} ({w}x{h})"))
                .show_ui(ui, |ui| {
                    for l in 0..info.mip_levels {
                        let (w, h) = dims(l);
                        ui.selectable_value(
                            &mut state.x.viewer.mip,
                            l,
                            format!("Mip {l} ({w}x{h})"),
                        );
                    }
                });
        }

        // Slice (3D) or face (cubemap).
        if info.is_cube {
            if chip(ui, "All faces", state.x.viewer.layer.is_none()).clicked() {
                state.x.viewer.layer = None;
            }
            for (face, name) in CUBE_FACE_NAMES.iter().enumerate() {
                if chip(ui, name, state.x.viewer.layer == Some(face)).clicked() {
                    state.x.viewer.layer = Some(face);
                }
            }
        } else if info.depth > 1 {
            let single = state.x.viewer.layer.is_some();
            if chip(ui, "Single slice", single).clicked() {
                state.x.viewer.layer = if single { None } else { Some(0) };
            }
            if let Some(layer) = state.x.viewer.layer.as_mut() {
                let mut shown = *layer + 1;
                ui.spacing_mut().slider_width = 140.0;
                if ui
                    .add(
                        egui::Slider::new(&mut shown, 1..=info.depth as usize)
                            .text(format!("of {}", info.depth)),
                    )
                    .changed()
                {
                    *layer = shown - 1;
                }
            }
        }

        if info.has_original {
            ui.add_space(6.0);
            let original = state.x.compare_original;
            if chip(ui, "Show original", original).clicked() {
                state.x.compare_original = !original;
            }
        }
    });
}

fn draw_full_preview(state: &mut AppState, ctx: &egui::Context, ui: &mut egui::Ui) {
    let Some(tab) = state.active_tab() else {
        return;
    };
    let tab_id = tab.id;
    let Some(index) = tab.selected_index else {
        if let Some(tab) = state.active_tab_mut() {
            tab.show_full_preview = false;
        }
        return;
    };
    let mut show_full_preview = tab.show_full_preview;
    let mut full_preview_zoom = tab.full_preview_zoom;
    let mut full_preview_pan = tab.full_preview_pan;
    let Some(dds) = AppState::dds_by_index(tab, index) else {
        if let Some(tab) = state.active_tab_mut() {
            tab.show_full_preview = false;
        }
        return;
    };
    let current_bytes = dds.bytes.clone();
    let backup_bytes = tab.replace_backups.get(&index).map(|b| b.bytes.clone());
    let info = ViewerInfo {
        width: dds.width,
        height: dds.height,
        mip_levels: super::preview::readable_mip_levels(current_bytes.as_ref()),
        depth: super::volume::volume_depth(current_bytes.as_ref()),
        is_cube: super::extras::is_cubemap(current_bytes.as_ref()),
        has_original: backup_bytes.is_some(),
    };

    // New texture selected: start from the plain view again.
    if state.x.viewer_for != Some((tab_id, index)) {
        state.x.viewer = ViewerOptions::default();
        state.x.compare_original = false;
        state.x.viewer_for = Some((tab_id, index));
    }
    if backup_bytes.is_none() {
        state.x.compare_original = false;
    }
    state.x.viewer.mip = state.x.viewer.mip.min(info.mip_levels.saturating_sub(1));
    if let Some(layer) = state.x.viewer.layer {
        let limit = if info.is_cube { 6 } else { info.depth as usize };
        if limit == 0 || layer >= limit {
            state.x.viewer.layer = None;
        }
    }

    state.enqueue_full_preview_load(tab_id, index);

    let mut one_to_one = false;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Full Preview")
                .color(COLOR_TEXT)
                .strong()
                .size(18.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ghost_button(ui, "BACK", Vec2::new(64.0, 28.0)).clicked() {
                show_full_preview = false;
            }
            if ghost_button(ui, "RESET", Vec2::new(76.0, 28.0)).clicked() {
                full_preview_zoom = 1.0;
                full_preview_pan = Vec2::ZERO;
            }
            if ghost_button(ui, "1:1", Vec2::new(46.0, 28.0)).clicked() {
                one_to_one = true;
            }
            if ghost_button(ui, "−", Vec2::new(34.0, 28.0)).clicked() {
                full_preview_zoom = (full_preview_zoom / 1.15).clamp(0.1, 20.0);
            }
            if ghost_button(ui, "+", Vec2::new(34.0, 28.0)).clicked() {
                full_preview_zoom = (full_preview_zoom * 1.15).clamp(0.1, 20.0);
            }
        });
    });
    ui.add_space(6.0);
    let viewer_before = (state.x.viewer, state.x.compare_original);
    draw_viewer_toolbar(state, ui, &info);
    if viewer_before != (state.x.viewer, state.x.compare_original) {
        // A different mip or slice changes the image size: refit.
        if viewer_before.0.mip != state.x.viewer.mip
            || viewer_before.0.layer != state.x.viewer.layer
        {
            full_preview_zoom = 1.0;
            full_preview_pan = Vec2::ZERO;
        }
    }
    ui.add_space(6.0);

    // Pick the texture to show: the regular full preview, or a decoded variant
    // (other mip / channel / the pre-replace original).
    let opts = state.x.viewer;
    let showing_original = state.x.compare_original && backup_bytes.is_some();
    let variant = showing_original || opts.mip > 0 || opts.channel != Channel::Rgba;
    let view = if variant {
        let source = if showing_original {
            backup_bytes
                .clone()
                .unwrap_or_else(|| current_bytes.clone())
        } else {
            current_bytes.clone()
        };
        state.x.aux.get_state(
            ctx,
            &source,
            AuxKind::Level {
                level: opts.mip,
                channel: opts.channel,
            },
        )
    } else {
        match state.previews.get_full(&(tab_id, index)) {
            Some(PreviewState::Ready(texture)) => AuxView::Ready(texture.clone()),
            Some(_) => AuxView::Failed,
            None => AuxView::Loading,
        }
    };
    let uv = opts
        .layer
        .and_then(|layer| layer_uv(info.is_cube, info.depth, layer))
        .unwrap_or_else(|| Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)));
    // Size of what is actually shown (the whole texture or one slice / face).
    let shown_size = match &view {
        AuxView::Ready(texture) => {
            let size = texture.size_vec2();
            Vec2::new(size.x * uv.width(), size.y * uv.height())
        }
        _ => Vec2::ZERO,
    };

    let avail = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(avail, Sense::drag());
    let response = response.on_hover_cursor(CursorIcon::Grab);

    ui.painter()
        .rect_filled(rect, egui::Rounding::same(10.0), COLOR_PREVIEW_BG);
    ui.painter().rect_stroke(
        rect,
        egui::Rounding::same(10.0),
        egui::Stroke::new(1.0_f32, COLOR_BORDER_SUBTLE),
    );
    let content_rect = rect.shrink(8.0);
    if state.show_transparency_bg {
        paint_checkerboard(
            ui,
            content_rect,
            16.0,
            Color32::from_rgb(38, 38, 42),
            Color32::from_rgb(26, 26, 30),
        );
    }

    let base_scale = if shown_size.x > 0.0 && shown_size.y > 0.0 {
        (content_rect.width() / shown_size.x).min(content_rect.height() / shown_size.y)
    } else {
        0.0
    };
    if one_to_one && base_scale > 0.0 {
        // One texture pixel per screen pixel.
        full_preview_zoom = ((1.0 / ctx.pixels_per_point()) / base_scale).clamp(0.1, 20.0);
        full_preview_pan = Vec2::ZERO;
    }

    if response.dragged() {
        let delta = ctx.input(|i| i.pointer.delta());
        full_preview_pan += delta;
        ctx.request_repaint();
    }

    // Zoom keeping the point under the cursor fixed.
    let zoom_at = |zoom: &mut f32, pan: &mut Vec2, mouse: Pos2, z_new: f32| {
        if base_scale > 0.0 {
            let z_old = *zoom;
            let tex_rel = (mouse - content_rect.center() - *pan) / (base_scale * z_old);
            *pan = mouse - content_rect.center() - tex_rel * base_scale * z_new;
        }
        *zoom = z_new;
    };
    if response.hovered() {
        if let Some(mouse_pos) = ctx.input(|i| i.pointer.hover_pos()) {
            let zoom_delta = ctx.input(egui::InputState::zoom_delta);
            if zoom_delta != 1.0 {
                let z_new = (full_preview_zoom * zoom_delta).clamp(0.1, 20.0);
                zoom_at(
                    &mut full_preview_zoom,
                    &mut full_preview_pan,
                    mouse_pos,
                    z_new,
                );
                ctx.request_repaint();
            }
            let wheel = ctx.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0.0 {
                let factor = (1.0 + (wheel / 400.0)).max(0.1);
                let z_new = (full_preview_zoom * factor).clamp(0.1, 20.0);
                zoom_at(
                    &mut full_preview_zoom,
                    &mut full_preview_pan,
                    mouse_pos,
                    z_new,
                );
                ctx.input_mut(|i| {
                    i.smooth_scroll_delta.y = 0.0;
                    i.raw_scroll_delta.y = 0.0;
                });
                ctx.request_repaint();
            }
        }
    }

    match view {
        AuxView::Ready(texture) => {
            if shown_size.x > 0.0
                && shown_size.y > 0.0
                && content_rect.width() > 0.0
                && content_rect.height() > 0.0
            {
                let draw_size = shown_size * (base_scale * full_preview_zoom);
                let max_pan_x = ((draw_size.x - content_rect.width()) * 0.5).max(0.0);
                let max_pan_y = ((draw_size.y - content_rect.height()) * 0.5).max(0.0);
                full_preview_pan.x = full_preview_pan.x.clamp(-max_pan_x, max_pan_x);
                full_preview_pan.y = full_preview_pan.y.clamp(-max_pan_y, max_pan_y);
                let draw_rect =
                    Rect::from_center_size(content_rect.center() + full_preview_pan, draw_size);
                let painter = ui.painter().with_clip_rect(content_rect);
                painter.image(texture.id(), draw_rect, uv, Color32::WHITE);
                if showing_original {
                    painter.text(
                        content_rect.left_top() + Vec2::new(10.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        "ORIGINAL",
                        FontId::new(13.0, FontFamily::Proportional),
                        COLOR_ACCENT_ORANGE,
                    );
                }
            }
        }
        // While the image decodes the canvas simply stays empty; a flashing
        // "Loading preview..." label only added noise.
        AuxView::Loading => {}
        AuxView::Failed => {
            ui.painter().text(
                content_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Preview\nnot\navailable",
                FontId::new(26.0, FontFamily::Proportional),
                Color32::WHITE,
            );
        }
    }

    if let Some(tab) = state.active_tab_mut() {
        tab.show_full_preview = show_full_preview;
        tab.full_preview_zoom = full_preview_zoom;
        tab.full_preview_pan = full_preview_pan;
    }
    if !show_full_preview {
        state.previews.retain_full(None);
    }
}

#[derive(Default)]
struct GridActions {
    enqueue: Vec<usize>,
    clicked: Option<(usize, egui::Modifiers)>,
    toggle_files: Vec<usize>,
}

fn draw_grid_cards(
    ui: &mut egui::Ui,
    state: &AppState,
    tab: &Tab,
    indices: impl IntoIterator<Item = usize>,
    actions: &mut GridActions,
) {
    let card_size = state.x.card_size.max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        for index in indices {
            let response = draw_texture_card(
                ui,
                state,
                tab.id,
                index,
                card_size,
                tab.selected_index == Some(index),
                state.is_in_selection(index),
                AppState::is_index_unsaved(tab, index),
            );
            if ui.clip_rect().intersects(response.rect) {
                actions.enqueue.push(index);
            }
            if response.clicked() {
                actions.clicked = Some((index, ui.input(|i| i.modifiers)));
            }
        }
    });
}

fn draw_group_header(ui: &mut egui::Ui, file_name: &str, expanded: bool, height: f32) -> bool {
    let origin = ui.max_rect().min;
    let button_height = height - 6.0;
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let arrow = if expanded { "v" } else { ">" };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(22.0, button_height), Sense::hover());
        let response = ui
            .interact(rect, ui.id().with("file_toggle"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            visuals.rounding,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            arrow,
            FontId::new(13.0, FontFamily::Proportional),
            visuals.fg_stroke.color,
        );
        clicked = response.clicked();
        ui.add(
            egui::Label::new(egui::RichText::new(file_name).color(COLOR_TEXT).size(13.0))
                .truncate()
                .sense(Sense::hover()),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(file_name);
    });
    let line = Rect::from_min_size(
        origin + Vec2::new(0.0, button_height),
        Vec2::new(ui.max_rect().width(), 1.0),
    );
    ui.painter().rect_filled(line, 0.0, COLOR_BORDER_SUBTLE);
    clicked
}

fn draw_grouped_grid(
    ui: &mut egui::Ui,
    state: &AppState,
    tab: &Tab,
    gallery: &FolderGallery,
    filter: Option<&[usize]>,
    actions: &mut GridActions,
) {
    egui::ScrollArea::vertical()
        .id_salt(("textures_scroll", tab.id))
        .show_viewport(ui, |ui, viewport| {
            let spacing = 5.0;
            let width = ui.available_width();
            let card_size = state.x.card_size.max(80.0);
            let columns = ((width + spacing) / (card_size + spacing)).floor() as usize;
            let metrics = GridMetrics {
                columns,
                card_height: card_size,
                row_gap: spacing,
                header_height: ui.spacing().interact_size.y.max(22.0) + 6.0,
                section_gap: spacing,
            };

            // `section_files[n]` is the file shown by layout section `n`. While a
            // search is active only files with matches get a section, their cards
            // are positions in the sorted `found` list, and all of them are
            // expanded so matches are never hidden behind a collapsed header.
            let mut section_files: Vec<usize> = Vec::new();
            let mut sections: Vec<(std::ops::Range<usize>, bool)> = Vec::new();
            for (file_index, range) in gallery.file_global_ranges.iter().enumerate() {
                match filter {
                    None => {
                        let expanded = gallery
                            .file_expanded
                            .get(file_index)
                            .copied()
                            .unwrap_or(true);
                        section_files.push(file_index);
                        sections.push((range.clone(), expanded));
                    }
                    Some(found) => {
                        let first = found.partition_point(|&index| index < range.start);
                        let last = found.partition_point(|&index| index < range.end);
                        if last > first {
                            section_files.push(file_index);
                            sections.push((first..last, true));
                        }
                    }
                }
            }
            let layout = GroupedGridLayout::new(sections, metrics);
            ui.set_width(width);
            ui.set_height(layout.height());
            let origin = ui.max_rect().min;
            for row in layout.visible_rows(viewport.min.y..viewport.max.y) {
                let rect = Rect::from_min_size(
                    origin + Vec2::new(0.0, row.top),
                    Vec2::new(width, row.height),
                );
                let (section, row_id) = match &row.kind {
                    GridRowKind::Header { section } => (*section, None),
                    GridRowKind::Cards { section, indices } => (*section, Some(indices.start)),
                };
                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("grouped_row", tab.id, section, row_id))
                        .max_rect(rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                match row.kind {
                    GridRowKind::Header { section } => {
                        let file_index = section_files[section];
                        let file = &gallery.files[file_index];
                        let file_name = file.path.file_name().unwrap_or_default().to_string_lossy();
                        let expanded = filter.is_some()
                            || gallery
                                .file_expanded
                                .get(file_index)
                                .copied()
                                .unwrap_or(true);
                        if draw_group_header(&mut row_ui, &file_name, expanded, row.height)
                            && filter.is_none()
                        {
                            actions.toggle_files.push(file_index);
                        }
                    }
                    GridRowKind::Cards { indices, .. } => {
                        let cards: Vec<usize> = match filter {
                            Some(found) => found[indices].to_vec(),
                            None => indices.collect(),
                        };
                        draw_grid_cards(&mut row_ui, state, tab, cards, actions);
                    }
                }
            }
        });
}

/// Rounded filter chip. Returns the click response.
pub(super) fn chip(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let text_color = if active {
        Color32::WHITE
    } else {
        COLOR_TEXT_SECONDARY
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(12.0, FontFamily::Proportional),
        text_color,
    );
    let size = galley.size() + Vec2::new(18.0, 10.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if active {
        COLOR_BTN_BLUE.gamma_multiply(0.75)
    } else if response.hovered() {
        brighten_color(COLOR_CARD_SURFACE, 1.5)
    } else {
        COLOR_CARD_SURFACE
    };
    let painter = ui.painter();
    painter.rect_filled(rect, egui::Rounding::same(11.0), fill);
    painter.rect_stroke(
        rect,
        egui::Rounding::same(11.0),
        egui::Stroke::new(
            1.0_f32,
            if active {
                COLOR_BTN_BLUE
            } else {
                COLOR_BORDER_MEDIUM
            },
        ),
    );
    painter.galley(rect.center() - galley.size() * 0.5, galley, text_color);
    response
}

fn small_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(text).size(12.0).color(COLOR_TEXT))
            .min_size(Vec2::new(0.0, 22.0))
            .rounding(egui::Rounding::same(4.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// Row above the grid: counts, sort, filter chips and card size. It wraps onto
/// several lines on narrow windows instead of overflowing. Returns `true` when
/// sort or filter changed (so the caller refreshes its list).
fn draw_toolbar(state: &mut AppState, ui: &mut egui::Ui, shown: usize, total: usize) -> bool {
    let before = (state.x.sort, state.x.filter);
    let selected = state.selected_indices().len();
    let multi = state.has_multi_selection();
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

    let mut count_text = if shown == total {
        format!("{total} textures")
    } else {
        format!("{shown} of {total}")
    };
    if multi {
        count_text.push_str(&format!(" | {selected} selected"));
    }

    // egui's wrapping row does not wrap combo boxes or sliders: they overflow
    // and widen the whole panel (the grid then ran under the inspector). So
    // the controls are packed into rows by hand, from their approximate widths.
    let count_width = count_text.chars().count() as f32 * 7.5 + 8.0 + 150.0;
    let groups = [count_width, 200.0, 240.0, 150.0];
    let available = ui.available_width();
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0;
    for (group, width) in groups.iter().enumerate() {
        if used > 0.0 && used + width > available {
            rows.push(Vec::new());
            used = 0.0;
        }
        if let Some(row) = rows.last_mut() {
            row.push(group);
        }
        used += width + 8.0;
    }

    for row in rows {
        ui.horizontal(|ui| {
            for group in row {
                match group {
                    0 => {
                        ui.label(
                            egui::RichText::new(&count_text)
                                .color(COLOR_TEXT)
                                .size(13.0),
                        );
                        egui::ComboBox::from_id_salt("grid_sort")
                            .selected_text(format!("Sort: {}", state.x.sort.label()))
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for mode in SortMode::ALL {
                                    ui.selectable_value(&mut state.x.sort, mode, mode.label());
                                }
                            });
                    }
                    1 => {
                        let filter = &mut state.x.filter;
                        if chip(ui, "Modified", filter.modified).clicked() {
                            filter.modified = !filter.modified;
                        }
                        if chip(ui, "Cubemap", filter.cube).clicked() {
                            filter.cube = !filter.cube;
                        }
                        if chip(ui, "3D", filter.volume).clicked() {
                            filter.volume = !filter.volume;
                        }
                    }
                    2 => {
                        let filter = &mut state.x.filter;
                        egui::ComboBox::from_id_salt("grid_format")
                            .selected_text(filter.format.label())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for format in FormatFilter::ALL {
                                    ui.selectable_value(&mut filter.format, format, format.label());
                                }
                            });
                        if filter.is_active() && small_button(ui, "Clear filters", true).clicked() {
                            filter.clear();
                        }
                    }
                    _ => {
                        // Right-aligned when there is room on this row.
                        let remaining = ui.available_width();
                        if remaining > 150.0 + 8.0 {
                            ui.add_space(remaining - 150.0);
                        }
                        ui.spacing_mut().slider_width = 110.0;
                        ui.add(
                            egui::Slider::new(&mut state.x.card_size, 80.0..=260.0)
                                .show_value(false)
                                .text(
                                    egui::RichText::new("Size")
                                        .color(COLOR_TEXT_SECONDARY)
                                        .size(12.0),
                                ),
                        )
                        .on_hover_text("Thumbnail size");
                    }
                }
            }
        });
    }

    if multi {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("{selected} selected"))
                    .color(COLOR_LABEL_BLUE)
                    .size(12.0),
            );
            if small_button(ui, "Export selected...", true).clicked() {
                state.export_selected_to_folder();
            }
            if small_button(ui, "Replace from folder...", state.can_batch_replace()).clicked() {
                state.open_batch_replace_for_selection();
            }
            let has_changes = state.active_tab().is_some_and(|tab| {
                state
                    .selected_indices()
                    .iter()
                    .any(|index| tab.replace_backups.contains_key(index))
            });
            if small_button(ui, "Revert selected", has_changes).clicked() {
                state.revert_selected();
            }
            if small_button(ui, "Deselect", true).clicked() {
                state.clear_selection();
            }
        });
    }
    ui.add_space(4.0);
    before != (state.x.sort, state.x.filter)
}

/// Keyboard: arrows move the selection (Shift extends it), Ctrl+A selects the
/// shown textures, Enter opens Full Preview, Esc clears a multi-selection.
fn handle_grid_keys(state: &mut AppState, ctx: &egui::Context, order: &[usize], columns: usize) {
    if ctx.wants_keyboard_input() || order.is_empty() {
        return;
    }
    let (select_all, esc, enter, dx, dy, shift) = ctx.input_mut(|i| {
        let shift = i.modifiers.shift;
        let select_all = i.consume_key(egui::Modifiers::COMMAND, egui::Key::A);
        let esc = !state.search_open && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        let enter = i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        let mut dx = 0isize;
        let mut dy = 0isize;
        for (mods, key, ddx, ddy) in [
            (egui::Modifiers::NONE, egui::Key::ArrowLeft, -1, 0),
            (egui::Modifiers::NONE, egui::Key::ArrowRight, 1, 0),
            (egui::Modifiers::NONE, egui::Key::ArrowUp, 0, -1),
            (egui::Modifiers::NONE, egui::Key::ArrowDown, 0, 1),
            (egui::Modifiers::SHIFT, egui::Key::ArrowLeft, -1, 0),
            (egui::Modifiers::SHIFT, egui::Key::ArrowRight, 1, 0),
            (egui::Modifiers::SHIFT, egui::Key::ArrowUp, 0, -1),
            (egui::Modifiers::SHIFT, egui::Key::ArrowDown, 0, 1),
        ] {
            if i.consume_key(mods, key) {
                dx += ddx;
                dy += ddy;
            }
        }
        (select_all, esc, enter, dx, dy, shift)
    });

    if select_all {
        state.select_all(order);
    }
    if esc && state.has_multi_selection() {
        state.clear_selection();
    }
    if enter {
        if let Some(tab) = state.active_tab_mut() {
            if tab.selected_index.is_some() {
                tab.show_full_preview = true;
                tab.full_preview_zoom = 1.0;
                tab.full_preview_pan = Vec2::ZERO;
            }
        }
    }
    if dx != 0 || dy != 0 {
        let current = state
            .active_tab()
            .and_then(|tab| tab.selected_index)
            .and_then(|selected| order.iter().position(|&i| i == selected));
        let columns = columns.max(1) as isize;
        let target = match current {
            Some(pos) => (pos as isize + dx + dy * columns).clamp(0, order.len() as isize - 1),
            None => 0,
        } as usize;
        let mods = if shift {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        state.click_card(order[target], mods, order);
        state.x.scroll_to = Some(order[target]);
    }
}

fn draw_grid(state: &mut AppState, ctx: &egui::Context, ui: &mut egui::Ui) {
    let panel_rect = ui.max_rect();
    let Some(tab) = state.active_tab() else {
        set_thumbnail_demand(state, &[]);
        ui.centered_and_justified(|ui| {
            let response = ui.label(
                egui::RichText::new("Open a file or drop it here to view textures.")
                    .color(COLOR_TEXT_SECONDARY)
                    .size(18.0),
            );
            response.on_hover_cursor(egui::CursorIcon::Default);
        });
        return;
    };

    let tab_id = tab.id;
    let grouped = tab
        .folder_gallery
        .as_ref()
        .is_some_and(|gallery| gallery.include_multi_texture);
    let total = AppState::total_textures_in_tab(tab);
    let query = if state.search_open {
        SearchQuery::parse(&state.search_query)
    } else {
        None
    };
    let compute = |state: &AppState| -> Option<Vec<usize>> {
        let tab = state.active_tab()?;
        let found = query
            .as_ref()
            .map(|query| super::search::matching_indices(tab, query));
        visible_indices(
            tab,
            found.as_deref(),
            &state.x.filter,
            state.x.sort,
            !grouped,
        )
    };
    let mut view: Option<Vec<usize>> = compute(state);
    if draw_toolbar(state, ui, view.as_ref().map_or(total, Vec::len), total) {
        view = compute(state);
    }
    let Some(tab) = state.active_tab() else {
        return;
    };
    let shown = view.as_ref().map_or(total, Vec::len);
    let spacing = 5.0;
    let card_size = state.x.card_size.max(80.0);
    let columns =
        (((ui.available_width() + spacing) / (card_size + spacing)).floor() as usize).max(1);

    let mut actions = GridActions::default();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if shown == 0 {
            ui.centered_and_justified(|ui| {
                let message = if query.is_some() {
                    format!("No textures match \"{}\"", state.search_query.trim())
                } else if state.x.filter.is_active() {
                    "No textures match the active filters".to_string()
                } else {
                    "This file has no textures".to_string()
                };
                ui.label(
                    egui::RichText::new(message)
                        .color(COLOR_TEXT_SECONDARY)
                        .size(16.0),
                );
            });
            return;
        }
        if let Some(gallery) = tab.folder_gallery.as_ref().filter(|_| grouped) {
            draw_grouped_grid(ui, state, tab, gallery, view.as_deref(), &mut actions);
            return;
        }

        let row_count = shown.div_ceil(columns);
        let stride = card_size + spacing;
        let mut area = egui::ScrollArea::vertical().id_salt(("textures_scroll", tab_id));
        // Keyboard navigation: bring the newly selected row into view.
        if let Some(target) = state.x.scroll_to {
            let position = match &view {
                Some(list) => list.iter().position(|&i| i == target),
                None => Some(target),
            };
            if let Some(position) = position {
                let row = position / columns;
                let (first, last) = state.x.visible_rows.get();
                if row < first {
                    area = area.vertical_scroll_offset(row as f32 * stride);
                } else if row >= last.saturating_sub(1) {
                    let viewport = ui.available_height();
                    area = area
                        .vertical_scroll_offset(((row + 1) as f32 * stride - viewport).max(0.0));
                }
            }
        }
        area.show_rows(ui, stride, row_count, |ui, rows| {
            state.x.visible_rows.set((rows.start, rows.end));
            for row in rows {
                let start = row * columns;
                let end = start.saturating_add(columns).min(shown);
                let cards: Vec<usize> = match &view {
                    Some(list) => list[start..end].to_vec(),
                    None => (start..end).collect(),
                };
                draw_grid_cards(ui, state, tab, cards, &mut actions);
                ui.add_space(spacing);
            }
        });
    });
    state.x.scroll_to = None;

    if let Some(t) = state.active_tab_mut() {
        if let Some(gallery) = t.folder_gallery.as_mut() {
            for file_idx in actions.toggle_files {
                if let Some(v) = gallery.file_expanded.get_mut(file_idx) {
                    *v = !*v;
                }
            }
        }
    }

    let order = || -> Vec<usize> { view.clone().unwrap_or_else(|| (0..total).collect()) };
    if let Some((index, modifiers)) = actions.clicked {
        state.click_card(index, modifiers, &order());
    }
    handle_grid_keys(state, ctx, &order(), columns);
    set_thumbnail_demand(state, &actions.enqueue);
    for index in actions.enqueue {
        state.enqueue_preview_load(tab_id, index);
    }
    super::search::draw_bar(state, ctx, panel_rect, shown, total);
}

#[cfg(test)]
mod toolbar_tests {
    use super::*;

    /// Regression: the toolbar used to push its size slider past the panel edge,
    /// which widened the whole panel, so the card grid ran under the inspector
    /// and could not scroll.
    #[test]
    fn toolbar_never_widens_the_panel() {
        for width in [520.0_f32, 700.0, 1000.0, 1400.0, 3000.0] {
            let ctx = egui::Context::default();
            let mut state = AppState::default();
            state.x.card_size = 120.0;
            let mut seen = Vec::new();
            for _ in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 600.0))),
                    ..Default::default()
                };
                seen.clear();
                let _ = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let panel_right = ui.max_rect().right();
                        draw_toolbar(&mut state, ui, 56, 56);
                        seen.push((ui.min_rect().right(), panel_right, ui.available_width()));
                    });
                });
            }
            let (used_right, panel_right, available) = seen[0];
            assert!(
                used_right <= panel_right + 0.5,
                "width {width}: toolbar reached {used_right}, panel ends at {panel_right}"
            );
            assert!(available <= width, "width {width}: available {available}");
        }
    }
}
