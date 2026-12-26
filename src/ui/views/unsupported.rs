use iced::widget::{Space, button, column, container, row, svg, text};
use iced::{Alignment, Border, Color, Element, Length, Padding, Theme};

use crate::app::Message;
use crate::app::messages::ActionMsg;
use crate::core::utils::{format_file_size_with_bytes, shorten_path};
use crate::features::common::parser::types::UnsupportedFileInfo;
use crate::ui::theme::tokens::{radius, spacing, typography};
use crate::ui::theme::{AppTheme, default_button_primary, default_button_secondary};

static SVG_EXTERNAL_LINK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"></path><polyline points="15 3 21 3 21 9"></polyline><line x1="10" y1="14" x2="21" y2="3"></line></svg>"#;

static SVG_FOLDER_OPEN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"></path><path d="M2 10h20"></path></svg>"#;

static SVG_FILE_GENERIC: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"></path><polyline points="14 2 14 8 20 8"></polyline></svg>"#;

static SVG_FILE_BINARY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"></path><polyline points="14 2 14 8 20 8"></polyline><rect x="7.8" y="12.2" width="3.2" height="5.2" rx="1"></rect><path d="M14.2 12.2l1.2-.6v5.8"></path><path d="M13.8 17.4h3.2"></path></svg>"#;

static SVG_COPY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"></rect><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path></svg>"#;

static SVG_INFO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><line x1="12" y1="16" x2="12" y2="12"></line><line x1="12" y1="8" x2="12.01" y2="8"></line></svg>"#;

pub fn view_unsupported<'a>(
    info: &'a UnsupportedFileInfo,
    app_theme: AppTheme,
    font_family: Option<&'a str>,
    font_family_mono: Option<&'a str>,
) -> Element<'a, Message> {
    let palette = app_theme.palette();
    let base = palette.base;
    let roles = palette.roles;

    let main_font = crate::ui::theme::font::get_main_font(font_family);
    let mono_font = crate::ui::theme::font::get_code_font(font_family_mono);
    let bold_font = iced::Font {
        weight: iced::font::Weight::Bold,
        ..main_font
    };
    let semibold_font = iced::Font {
        weight: iced::font::Weight::Semibold,
        ..main_font
    };

    // Icon box (52x52 rounded square with subtle surface background)
    let icon_element: Element<'a, Message> = if info.is_binary {
        svg(svg::Handle::from_memory(SVG_FILE_BINARY))
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(28.0))
            .style(move |_theme: &Theme, _status| svg::Style {
                color: Some(base.text_dim),
            })
            .into()
    } else {
        let icon_name = crate::ui::theme::icon_theme::icon_for_entry(&info.file_name, false);
        if let Some(svg_handle) = crate::ui::theme::icon_theme::get_icon_handle(icon_name)
            .or_else(|| crate::ui::theme::icon_theme::get_icon_handle("application-octet-stream"))
            .or_else(|| crate::ui::theme::icon_theme::get_icon_handle("application-x-generic"))
        {
            svg(svg_handle)
                .width(Length::Fixed(28.0))
                .height(Length::Fixed(28.0))
                .into()
        } else {
            svg(svg::Handle::from_memory(SVG_FILE_GENERIC))
                .width(Length::Fixed(28.0))
                .height(Length::Fixed(28.0))
                .style(move |_theme: &Theme, _status| svg::Style {
                    color: Some(base.text_dim),
                })
                .into()
        }
    };

    let icon_box = container(icon_element)
        .width(Length::Fixed(52.0))
        .height(Length::Fixed(52.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_theme: &Theme| container::Style {
            background: Some(base.surface.into()),
            border: Border {
                radius: radius::LG.into(),
                width: 1.0,
                color: base.border,
            },
            ..Default::default()
        });

    // File name + status pill badge
    let file_name_text = text(&info.file_name)
        .size(typography::TITLE_SM)
        .font(bold_font)
        .style(move |_| iced::widget::text::Style {
            color: Some(base.text),
        })
        .wrapping(text::Wrapping::None);

    let badge_label = if info.is_binary {
        "No preview available (binary format)"
    } else {
        "No preview available (unsupported format)"
    };

    let badge_color = base.text_dim;
    let badge_bg = base.surface;
    let badge_border = base.border;

    let badge = container(
        row![
            svg(svg::Handle::from_memory(SVG_INFO))
                .width(Length::Fixed(13.0))
                .height(Length::Fixed(13.0))
                .style(move |_theme: &Theme, _status| svg::Style {
                    color: Some(badge_color),
                }),
            text(badge_label)
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(badge_color),
                })
        ]
        .spacing(spacing::XS)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 3.0,
        right: 10.0,
        bottom: 3.0,
        left: 10.0,
    })
    .style(move |_theme: &Theme| container::Style {
        background: Some(badge_bg.into()),
        border: Border {
            radius: radius::FLOATING_PILL.into(),
            width: 1.0,
            color: badge_border,
        },
        ..Default::default()
    });

    let header_row = row![
        icon_box,
        column![container(file_name_text).clip(true), badge]
            .spacing(spacing::XS)
            .width(Length::Fill),
    ]
    .spacing(spacing::M)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // Metadata card with hairline dividers
    let divider_color = base.border;
    let formatted_size = format_file_size_with_bytes(info.file_size);
    let (size_primary, size_bytes) = match formatted_size.split_once(" (") {
        Some((primary, rest)) => (primary.to_string(), Some(format!(" ({rest}"))),
        None => (formatted_size, None),
    };

    let modified_str: std::borrow::Cow<'_, str> = info
        .modified
        .map(|m| std::borrow::Cow::Owned(crate::core::utils::human_time(m)))
        .unwrap_or(std::borrow::Cow::Borrowed("Unknown"));

    let shortened_location = shorten_path(&info.location, 38);

    let top_row = row![
        container(meta_cell(
            "File type",
            info.file_type.as_str(),
            main_font,
            semibold_font,
            base.text_dim,
            base.text,
        ))
        .width(Length::FillPortion(1))
        .padding(Padding::from([spacing::S + 2.0, spacing::M])),
        container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill))
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(52.0))
            .style(move |_theme: &Theme| container::Style {
                background: Some(divider_color.into()),
                ..Default::default()
            }),
        container(meta_cell(
            "Last modified",
            modified_str,
            main_font,
            semibold_font,
            base.text_dim,
            base.text,
        ))
        .width(Length::FillPortion(1))
        .padding(Padding::from([spacing::S + 2.0, spacing::M])),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);

    let size_value_row = match size_bytes {
        Some(bytes_part) => row![
            text(size_primary)
                .size(typography::BODY_MD)
                .font(bold_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base.text),
                }),
            text(bytes_part)
                .size(typography::CAPTION)
                .font(mono_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base.text_dim),
                }),
        ]
        .align_y(Alignment::Center),
        None => row![
            text(size_primary)
                .size(typography::BODY_MD)
                .font(bold_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base.text),
                }),
        ],
    };

    let size_row = container(
        column![
            text("File size")
                .size(typography::CAPTION)
                .font(main_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(base.text_dim),
                }),
            size_value_row,
        ]
        .spacing(2.0)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::from([spacing::S + 2.0, spacing::M]));

    let copy_icon = svg(svg::Handle::from_memory(SVG_COPY))
        .width(Length::Fixed(15.0))
        .height(Length::Fixed(15.0))
        .style(move |_theme: &Theme, _status| svg::Style {
            color: Some(base.text_dim),
        });

    let copy_btn = button(copy_icon)
        .on_press(ActionMsg::CopyText(info.location.clone()).into())
        .padding(Padding::from([spacing::XS, spacing::XS]))
        .style(move |_theme: &Theme, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => Some(base.surface.into()),
                button::Status::Active | button::Status::Disabled => None,
            };
            button::Style {
                background: bg,
                border: Border {
                    radius: radius::SM.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                ..Default::default()
            }
        });

    let location_row = container(
        row![
            column![
                text("Location")
                    .size(typography::CAPTION)
                    .font(main_font)
                    .style(move |_| iced::widget::text::Style {
                        color: Some(base.text_dim),
                    }),
                container(
                    text(shortened_location)
                        .size(typography::CAPTION)
                        .font(mono_font)
                        .style(move |_| iced::widget::text::Style {
                            color: Some(base.text),
                        })
                        .wrapping(text::Wrapping::None)
                )
                .clip(true)
                .width(Length::Fill),
            ]
            .spacing(2.0)
            .width(Length::Fill),
            copy_btn,
        ]
        .spacing(spacing::S)
        .align_y(Alignment::End)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::from([spacing::S + 2.0, spacing::M]));

    let metadata_card = container(
        column![
            top_row,
            horizontal_divider(divider_color),
            size_row,
            horizontal_divider(divider_color),
            location_row,
        ]
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .style(move |_theme: &Theme| container::Style {
        background: Some(base.surface_raised.into()),
        border: Border {
            radius: radius::LG.into(),
            width: 1.0,
            color: base.border,
        },
        ..Default::default()
    });

    // Bottom Action Buttons (equal width, centered icon + label)
    let open_icon = svg(svg::Handle::from_memory(SVG_EXTERNAL_LINK))
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .style(move |_theme: &Theme, _status| svg::Style {
            color: Some(roles.accent_text),
        });

    let open_btn = button(
        container(
            row![
                open_icon,
                text("Open with app")
                    .size(typography::BODY_MD)
                    .font(semibold_font),
            ]
            .spacing(spacing::S)
            .align_y(Alignment::Center),
        )
        .center_x(Length::Fill),
    )
    .on_press(ActionMsg::OpenClicked.into())
    .style(default_button_primary)
    .padding(Padding {
        top: 10.0,
        right: 14.0,
        bottom: 10.0,
        left: 14.0,
    })
    .width(Length::FillPortion(1));

    let folder_icon = svg(svg::Handle::from_memory(SVG_FOLDER_OPEN))
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .style(move |_theme: &Theme, _status| svg::Style {
            color: Some(base.text),
        });

    let show_folder_btn = button(
        container(
            row![
                folder_icon,
                text("Show in folder")
                    .size(typography::BODY_MD)
                    .font(semibold_font),
            ]
            .spacing(spacing::S)
            .align_y(Alignment::Center),
        )
        .center_x(Length::Fill),
    )
    .on_press(ActionMsg::ShowInFolder.into())
    .style(default_button_secondary)
    .padding(Padding {
        top: 10.0,
        right: 14.0,
        bottom: 10.0,
        left: 14.0,
    })
    .width(Length::FillPortion(1));

    let action_row = row![open_btn, show_folder_btn]
        .spacing(spacing::M)
        .width(Length::Fill);

    let main_body = column![header_row, metadata_card, action_row]
        .spacing(spacing::M)
        .width(Length::Fill);

    container(container(main_body).width(Length::Fill).max_width(480.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::from([spacing::L, spacing::L]))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn horizontal_divider<'a>(color: Color) -> Element<'a, Message> {
    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(move |_theme: &Theme| container::Style {
            background: Some(color.into()),
            ..Default::default()
        })
        .into()
}

fn meta_cell<'a>(
    label: &'static str,
    value: impl iced::widget::text::IntoFragment<'a>,
    label_font: iced::Font,
    value_font: iced::Font,
    label_color: Color,
    value_color: Color,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(typography::CAPTION)
            .font(label_font)
            .style(move |_| iced::widget::text::Style {
                color: Some(label_color),
            }),
        container(
            text(value)
                .size(typography::BODY_MD)
                .font(value_font)
                .style(move |_| iced::widget::text::Style {
                    color: Some(value_color),
                })
                .wrapping(text::Wrapping::None)
        )
        .clip(true)
        .width(Length::Fill),
    ]
    .spacing(2.0)
    .width(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_unsupported_constructs_without_panic() {
        let binary_info = UnsupportedFileInfo {
            file_name: "test_binary.pkt".to_string(),
            file_size: 1024,
            file_type: "Packet Capture / Octet-stream".to_string(),
            modified: Some(std::time::SystemTime::UNIX_EPOCH),
            location: "/tmp".to_string(),
            is_binary: true,
        };
        let _el_dark = view_unsupported(&binary_info, AppTheme::Dark, None, None);

        let text_info = UnsupportedFileInfo {
            file_name: "unknown.xyz".to_string(),
            file_size: 0,
            file_type: "Unknown".to_string(),
            modified: None,
            location: "/home/user/very/long/path/that/gets/shortened".to_string(),
            is_binary: false,
        };
        let _el_light = view_unsupported(&text_info, AppTheme::Light, None, None);
    }

    #[test]
    fn test_view_unsupported_renders_with_iced_simulator() {
        let info = UnsupportedFileInfo {
            file_name: "kglance-daemon".to_string(),
            file_size: 1024,
            file_type: "Binary File / Octet-stream".to_string(),
            modified: Some(std::time::SystemTime::UNIX_EPOCH),
            location: "/home/user/target/debug".to_string(),
            is_binary: true,
        };

        let mut ui = iced_test::Simulator::with_size(
            iced::Settings::default(),
            iced::Size::new(450.0, 340.0),
            view_unsupported(&info, AppTheme::Light, None, None),
        );

        assert!(ui.find("kglance-daemon").is_ok());
        assert!(ui.find("No preview available (binary format)").is_ok());
        assert!(ui.find("Open with app").is_ok());
        assert!(ui.find("Show in folder").is_ok());
    }
}
