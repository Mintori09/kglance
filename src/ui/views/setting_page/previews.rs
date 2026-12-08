use iced::widget::{button, column, container, pick_list, row, text, text_input, toggler};
use iced::{Alignment, Element, Font, Theme};

use super::{build_setting_row, toggler_row};
use crate::app::messages::{CustomActionEditorMsg, Message, SettingsMsg};
use crate::core::config::{
    ComicReadingMode, EpubReadingMode, MarkdownLineBreakMode, MermaidRenderer, RubyDisplayMode,
    UiConfig,
};
use crate::core::selection_action::{CustomActionEditorState, SelectionMenuConfig};
use crate::ui::theme::color::BaseColors;
use crate::ui::theme::tokens::{spacing, typography};
use crate::ui::theme::{
    default_button, default_card, default_inset, default_menu, default_pick_list,
    default_text_input, default_toggler,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpubModeDisplay {
    SingleChapter,
    Continuous,
}

impl std::fmt::Display for EpubModeDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EpubModeDisplay::SingleChapter => write!(f, "Single chapter (paged)"),
            EpubModeDisplay::Continuous => write!(f, "Continuous scroll"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RubyModeDisplay {
    Stacked,
    Tooltip,
    Parentheses,
    Hidden,
}

impl std::fmt::Display for RubyModeDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RubyModeDisplay::Stacked => write!(f, "Stacked (Furigana on top)"),
            RubyModeDisplay::Tooltip => write!(f, "Tooltip (hover over text)"),
            RubyModeDisplay::Parentheses => write!(f, "Parentheses (text(ruby))"),
            RubyModeDisplay::Hidden => write!(f, "Hidden (base text only)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MermaidRendererDisplay {
    Mmdr,
    MermaidCli,
    Pele,
}

impl std::fmt::Display for MermaidRendererDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MermaidRendererDisplay::Mmdr => write!(f, "mmdr (Internal)"),
            MermaidRendererDisplay::MermaidCli => write!(f, "mermaid-cli (mmdc)"),
            MermaidRendererDisplay::Pele => write!(f, "pele (Obsidian)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkdownLineBreakModeDisplay {
    Newline,
    Space,
}

impl std::fmt::Display for MarkdownLineBreakModeDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MarkdownLineBreakModeDisplay::Newline => write!(f, "Newline (Preserve)"),
            MarkdownLineBreakModeDisplay::Space => write!(f, "Space (CommonMark)"),
        }
    }
}

pub fn previews_tab<'a>(
    theme: &Theme,
    config: &UiConfig,
    selection_menu_config: &'a SelectionMenuConfig,
    action_editor: Option<&'a CustomActionEditorState>,
    trash_config: &'a crate::core::config::TrashConfig,
    keybinding_config: &'a crate::core::config::KeybindingConfig,
    main_font: Font,
) -> Element<'a, Message> {
    let base_colors = BaseColors::palette(theme);

    // --- CARD 1: DOCUMENTS & E-BOOKS ---
    let current_mode = match config.epub_reading_mode {
        EpubReadingMode::SingleChapter => EpubModeDisplay::SingleChapter,
        EpubReadingMode::Continuous => EpubModeDisplay::Continuous,
    };

    let modes = [EpubModeDisplay::SingleChapter, EpubModeDisplay::Continuous];

    let epub_picker = pick_list(modes, Some(current_mode), |selected| {
        let mode = match selected {
            EpubModeDisplay::SingleChapter => EpubReadingMode::SingleChapter,
            EpubModeDisplay::Continuous => EpubReadingMode::Continuous,
        };
        Message::Settings(SettingsMsg::EpubReadingModeChanged(mode))
    })
    .font(main_font)
    .width(240)
    .style(default_pick_list)
    .menu_style(default_menu);

    let epub_row = build_setting_row(
        "EPUB reading mode",
        "Choose between continuous smooth scroll and single chapter pagination",
        epub_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let comic_modes = [ComicReadingMode::Continuous, ComicReadingMode::SinglePage];
    let comic_picker = pick_list(comic_modes, Some(config.comic_reading_mode), |mode| {
        Message::Settings(SettingsMsg::ComicReadingModeChanged(mode))
    })
    .font(main_font)
    .width(240)
    .style(default_pick_list);

    let comic_row = build_setting_row(
        "Comic reading mode",
        "Choose between continuous vertical scroll and single page for CBZ comics",
        comic_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let current_ruby_mode = match config.ruby_display_mode {
        RubyDisplayMode::Stacked => RubyModeDisplay::Stacked,
        RubyDisplayMode::Tooltip => RubyModeDisplay::Tooltip,
        RubyDisplayMode::Parentheses => RubyModeDisplay::Parentheses,
        RubyDisplayMode::Hidden => RubyModeDisplay::Hidden,
    };

    let ruby_modes = vec![
        RubyModeDisplay::Stacked,
        RubyModeDisplay::Tooltip,
        RubyModeDisplay::Parentheses,
        RubyModeDisplay::Hidden,
    ];

    let ruby_picker = pick_list(ruby_modes, Some(current_ruby_mode), |selected| {
        let mode = match selected {
            RubyModeDisplay::Stacked => RubyDisplayMode::Stacked,
            RubyModeDisplay::Tooltip => RubyDisplayMode::Tooltip,
            RubyModeDisplay::Parentheses => RubyDisplayMode::Parentheses,
            RubyModeDisplay::Hidden => RubyDisplayMode::Hidden,
        };
        Message::Settings(SettingsMsg::RubyDisplayModeChanged(mode))
    })
    .font(main_font)
    .width(240)
    .style(default_pick_list)
    .menu_style(default_menu);

    let ruby_row = build_setting_row(
        "Furigana / ruby text",
        "Display mode for Japanese readings and annotations (<ruby> tags)",
        ruby_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let selected_mermaid = match config.mermaid_renderer {
        MermaidRenderer::Mmdr => MermaidRendererDisplay::Mmdr,
        MermaidRenderer::MermaidCli => MermaidRendererDisplay::MermaidCli,
        MermaidRenderer::Pele => MermaidRendererDisplay::Pele,
    };

    let mut mermaid_options = vec![MermaidRendererDisplay::Mmdr];
    if crate::features::markdown::is_mmdc_available()
        || config.mermaid_renderer == MermaidRenderer::MermaidCli
    {
        mermaid_options.push(MermaidRendererDisplay::MermaidCli);
    }
    if crate::features::markdown::is_pele_available()
        || config.mermaid_renderer == MermaidRenderer::Pele
    {
        mermaid_options.push(MermaidRendererDisplay::Pele);
    }

    let mermaid_picker = pick_list(mermaid_options, Some(selected_mermaid), |display_mode| {
        let mode = match display_mode {
            MermaidRendererDisplay::Mmdr => MermaidRenderer::Mmdr,
            MermaidRendererDisplay::MermaidCli => MermaidRenderer::MermaidCli,
            MermaidRendererDisplay::Pele => MermaidRenderer::Pele,
        };
        Message::Settings(SettingsMsg::MermaidRendererChanged(mode))
    })
    .font(main_font)
    .width(240)
    .style(default_pick_list)
    .menu_style(default_menu);

    let mermaid_row = build_setting_row(
        "Mermaid renderer",
        "Choose renderer engine for Mermaid diagrams (mmdr, mermaid-cli, pele)",
        mermaid_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let selected_line_break_mode = match config.markdown_line_break_mode {
        MarkdownLineBreakMode::Newline => MarkdownLineBreakModeDisplay::Newline,
        MarkdownLineBreakMode::Space => MarkdownLineBreakModeDisplay::Space,
    };

    let line_break_options = [
        MarkdownLineBreakModeDisplay::Newline,
        MarkdownLineBreakModeDisplay::Space,
    ];

    let line_break_picker = pick_list(
        line_break_options,
        Some(selected_line_break_mode),
        |display_mode| {
            let mode = match display_mode {
                MarkdownLineBreakModeDisplay::Newline => MarkdownLineBreakMode::Newline,
                MarkdownLineBreakModeDisplay::Space => MarkdownLineBreakMode::Space,
            };
            Message::Settings(SettingsMsg::MarkdownLineBreakModeChanged(mode))
        },
    )
    .font(main_font)
    .width(240)
    .style(default_pick_list)
    .menu_style(default_menu);

    let line_break_row = build_setting_row(
        "Markdown line breaks",
        "Treat single newlines as line breaks (Newline) or join with a space (CommonMark)",
        line_break_picker,
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let doc_card = container(
        column![
            text("Documents & e-books")
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base_colors.text_dim)
                }),
            epub_row,
            comic_row,
            ruby_row,
            mermaid_row,
            line_break_row,
        ]
        .spacing(spacing::M),
    )
    .padding(spacing::M)
    .style(default_card);

    // --- CARD 2: SELECTION & QUICK ACTIONS ---
    let selection_menu_row = toggler_row(
        "Selection context menu",
        "Show floating quick actions (copy, search, translate, custom scripts) on text selection",
        selection_menu_config.enabled,
        |enabled| Message::Settings(SettingsMsg::SelectionMenuToggled(enabled)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let mut selection_card_items: Vec<Element<'a, Message>> = vec![
        text("Selection & quick actions")
            .size(typography::CAPTION)
            .font(main_font)
            .style(move |_| iced::widget::text::Style {
                color: Some(base_colors.text_dim),
            })
            .into(),
        selection_menu_row,
    ];

    if selection_menu_config.enabled {
        let mut actions_column = column![].spacing(spacing::S);

        if selection_menu_config.custom_actions.is_empty() {
            actions_column = actions_column.push(
                text("No custom actions configured.")
                    .size(typography::BODY)
                    .font(main_font)
                    .style(move |_| iced::widget::text::Style {
                        color: Some(base_colors.text_dim),
                    }),
            );
        } else {
            for (i, action) in selection_menu_config.custom_actions.iter().enumerate() {
                let action_enabled = action.enabled;
                let toggle_btn = toggler(action_enabled)
                    .on_toggle(move |enabled| {
                        Message::Settings(SettingsMsg::CustomAction(
                            CustomActionEditorMsg::ToggleEnabled { index: i, enabled },
                        ))
                    })
                    .style(default_toggler);

                let mut badges = Vec::new();
                if action.popup {
                    badges.push("Popup");
                }
                if action.stream {
                    badges.push("Stream");
                }
                if action.toast {
                    badges.push("Toast");
                }
                let badge_str = if badges.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", badges.join(", "))
                };

                let name_label = row![
                    text(&action.name)
                        .size(typography::BODY_MD)
                        .font(main_font)
                        .style(move |_| {
                            iced::widget::text::Style {
                                color: Some(base_colors.text),
                            }
                        }),
                    text(badge_str)
                        .size(typography::CAPTION)
                        .font(main_font)
                        .style(move |_| {
                            iced::widget::text::Style {
                                color: Some(base_colors.text_dim),
                            }
                        }),
                ]
                .spacing(spacing::XS)
                .align_y(Alignment::Center);

                let cmd_label = text(&action.command)
                    .size(typography::CAPTION)
                    .font(main_font)
                    .style(move |_| iced::widget::text::Style {
                        color: Some(base_colors.text_dim),
                    });

                let info_col = column![name_label, cmd_label]
                    .spacing(spacing::XXS)
                    .width(iced::Length::Fill);

                let edit_btn = button(text("Edit").size(typography::CAPTION).font(main_font))
                    .on_press(Message::Settings(SettingsMsg::CustomAction(
                        CustomActionEditorMsg::OpenEdit(i),
                    )))
                    .style(default_button)
                    .padding([spacing::XS, spacing::S]);

                let delete_btn = button(text("✕").size(typography::CAPTION).font(main_font))
                    .on_press(Message::Settings(SettingsMsg::CustomAction(
                        CustomActionEditorMsg::Delete(i),
                    )))
                    .style(default_button)
                    .padding([spacing::XS, spacing::S]);

                let action_row = row![toggle_btn, info_col, edit_btn, delete_btn]
                    .spacing(spacing::S)
                    .align_y(Alignment::Center);

                actions_column = actions_column.push(action_row);
            }
        }

        // Form editor if active
        if let Some(editor) = action_editor {
            let form_title = if editor.editing_index.is_some() {
                "Edit custom action"
            } else {
                "New custom action"
            };

            let name_input = text_input("Action name (e.g. Translate VI)", &editor.name)
                .font(main_font)
                .padding([spacing::XXS, spacing::XS])
                .on_input(|s| {
                    Message::Settings(SettingsMsg::CustomAction(
                        CustomActionEditorMsg::NameChanged(s),
                    ))
                })
                .style(default_text_input);

            let cmd_input = text_input("Shell command (e.g. trans -b :vi)", &editor.command)
                .font(main_font)
                .padding([spacing::XXS, spacing::XS])
                .on_input(|s| {
                    Message::Settings(SettingsMsg::CustomAction(
                        CustomActionEditorMsg::CommandChanged(s),
                    ))
                })
                .style(default_text_input);

            let flag_opt = |label: &'static str,
                            checked: bool,
                            msg: fn(bool) -> CustomActionEditorMsg| {
                row![
                    toggler(checked)
                        .on_toggle(move |b| Message::Settings(SettingsMsg::CustomAction(msg(b))))
                        .style(default_toggler),
                    text(label)
                        .size(typography::CAPTION)
                        .font(main_font)
                        .style(move |_| iced::widget::text::Style {
                            color: Some(base_colors.text),
                        })
                ]
                .spacing(spacing::XS)
                .align_y(Alignment::Center)
            };

            let options_row = row![
                flag_opt(
                    "Popup card",
                    editor.popup,
                    CustomActionEditorMsg::PopupToggled
                ),
                flag_opt(
                    "Streaming",
                    editor.stream,
                    CustomActionEditorMsg::StreamToggled
                ),
                flag_opt(
                    "Toast notification",
                    editor.toast,
                    CustomActionEditorMsg::ToastToggled,
                ),
            ]
            .spacing(spacing::M)
            .align_y(Alignment::Center);

            let cancel_btn = button(text("Cancel").size(typography::CAPTION).font(main_font))
                .on_press(Message::Settings(SettingsMsg::CustomAction(
                    CustomActionEditorMsg::Cancel,
                )))
                .style(default_button)
                .padding([spacing::XS, spacing::M]);

            let save_btn = button(
                text("Save action")
                    .size(typography::CAPTION)
                    .font(main_font),
            )
            .on_press(Message::Settings(SettingsMsg::CustomAction(
                CustomActionEditorMsg::Save,
            )))
            .style(default_button)
            .padding([spacing::XS, spacing::M]);

            let form_box = container(
                column![
                    text(form_title)
                        .size(typography::BODY)
                        .font(main_font)
                        .style(move |_| iced::widget::text::Style {
                            color: Some(base_colors.text),
                        }),
                    name_input,
                    cmd_input,
                    text("Selected text is passed via stdin and $KGLANCE_TEXT. File path is in $KGLANCE_FILE.")
                        .size(typography::BADGE)
                        .font(main_font)
                        .style(move |_| iced::widget::text::Style {
                            color: Some(base_colors.text_dim),
                        }),
                    options_row,
                    row![
                        iced::widget::Space::new().width(iced::Length::Fill),
                        cancel_btn,
                        save_btn,
                    ]
                    .spacing(spacing::S)
                    .align_y(Alignment::Center),
                ]
                .spacing(spacing::S),
            )
            .padding(spacing::M)
            .style(default_inset);

            actions_column = actions_column.push(form_box);
        } else {
            let add_btn = button(
                text("+ Add custom action")
                    .size(typography::CAPTION)
                    .font(main_font),
            )
            .on_press(Message::Settings(SettingsMsg::CustomAction(
                CustomActionEditorMsg::OpenAdd,
            )))
            .style(default_button)
            .padding([spacing::XS, spacing::M]);

            actions_column = actions_column.push(add_btn);
        }

        selection_card_items.push(actions_column.into());
    }

    let selection_card = container(column(selection_card_items).spacing(spacing::M))
        .padding(spacing::M)
        .style(default_card);

    // --- CARD 3: SOURCE CODE & DATA ---
    let wrap_row = toggler_row(
        "Code word wrap (Ctrl+W)",
        "Automatically soft-wrap long lines in source text and syntax viewers",
        config.word_wrap,
        |enabled| Message::Settings(SettingsMsg::WordWrapChanged(enabled)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let json_row = toggler_row(
        "JSON tree view by default",
        "Parse and display JSON documents in interactive collapsible tree mode",
        config.json_tree_view,
        |enabled| Message::Settings(SettingsMsg::JsonTreeViewChanged(enabled)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let code_card = container(
        column![
            text("Source code & data")
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base_colors.text_dim)
                }),
            wrap_row,
            json_row,
        ]
        .spacing(spacing::M),
    )
    .padding(spacing::M)
    .style(default_card);

    // --- CARD 4: TRASH & FILE ACTIONS ---
    let trash_enabled_row = toggler_row(
        "Enable move to trash",
        "Allow sending active preview file to Trash via shortcut or menu",
        trash_config.enabled,
        |enabled| Message::Settings(SettingsMsg::TrashEnabledChanged(enabled)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let confirm_row = toggler_row(
        "Confirm before moving to trash",
        "Prompt with a confirmation dialog before trashing the file",
        trash_config.confirm_on_delete,
        |confirm| Message::Settings(SettingsMsg::TrashConfirmOnDeleteChanged(confirm)),
        main_font,
        base_colors.text,
        base_colors.text_dim,
    );

    let undo_label = text(format!(
        "Shortcut: {} • Undo: {} (Toast: {}s)",
        keybinding_config.trash_file,
        keybinding_config.undo_trash,
        trash_config.undo_timeout_seconds
    ))
    .size(typography::CAPTION)
    .font(main_font)
    .style(move |_| iced::widget::text::Style {
        color: Some(base_colors.text_dim),
    });

    let trash_card = container(
        column![
            text("Trash & file management")
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base_colors.text_dim)
                }),
            trash_enabled_row,
            confirm_row,
            undo_label,
        ]
        .spacing(spacing::M),
    )
    .padding(spacing::M)
    .style(default_card);

    column![doc_card, selection_card, code_card, trash_card]
        .spacing(spacing::M)
        .into()
}
