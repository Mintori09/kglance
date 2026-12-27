use crate::features::notebook::types::CellOutput;
use crate::ui::theme::AppTheme;
use crate::ui::theme::font::get_code_font;
use iced::widget::{button, column, container, image, text};
use iced::{Element, Length, Padding};
use kglance_messages::Message;

pub fn render_cell_output<'a>(
    output: &'a CellOutput,
    execution_count: Option<i64>,
    font_size: f32,
    theme: AppTheme,
    font_family_mono: Option<&'a str>,
    cell_index: usize,
    output_index: usize,
) -> Element<'a, Message> {
    let base = theme.palette().base;
    let roles = theme.palette().roles;
    let code_font = get_code_font(font_family_mono);

    match output {
        CellOutput::Text {
            text: out_text,
            is_error,
            truncated,
        } => {
            let text_color = if *is_error { roles.danger } else { base.text };
            let bg_color = if *is_error {
                iced::Color {
                    a: 0.12,
                    ..roles.danger
                }
            } else {
                base.surface
            };
            let border_color = if *is_error { roles.danger } else { base.border };

            let prompt_text = if let Some(ec) = execution_count {
                format!("Out [{ec}]:")
            } else {
                "Out:".to_string()
            };

            let prompt_badge = text(prompt_text)
                .font(code_font)
                .size((font_size * 0.82).max(11.0))
                .color(base.text_dim);

            let mut content_col = column![
                text(out_text.as_str())
                    .font(code_font)
                    .size((font_size * 0.9).max(12.0))
                    .color(text_color)
            ]
            .spacing(4);

            if *truncated {
                let notice = text("Output truncated at 200 lines")
                    .font(code_font)
                    .size((font_size * 0.8).max(11.0))
                    .color(roles.link);
                content_col = content_col.push(notice);
            }

            let text_container = container(content_col)
                .padding(Padding::from([8, 12]))
                .width(Length::Fill)
                .style(move |_: &iced::Theme| container::Style {
                    background: Some(bg_color.into()),
                    border: iced::Border {
                        color: border_color,
                        width: 1.0,
                        radius: crate::ui::theme::tokens::radius::MD.into(),
                    },
                    ..Default::default()
                });

            column![prompt_badge, text_container].spacing(4).into()
        }
        CellOutput::Image { handle, .. } => {
            let img_widget = image(handle.clone()).content_fit(iced::ContentFit::Contain);

            let prompt_text = if let Some(ec) = execution_count {
                format!("Out [{ec}]:")
            } else {
                "Out:".to_string()
            };

            let prompt_badge = text(prompt_text)
                .font(code_font)
                .size((font_size * 0.82).max(11.0))
                .color(base.text_dim);

            let img_container = container(img_widget)
                .padding(Padding::from([8, 12]))
                .width(Length::Fill)
                .style(move |_: &iced::Theme| container::Style {
                    background: Some(base.surface.into()),
                    border: iced::Border {
                        color: base.border,
                        width: 1.0,
                        radius: crate::ui::theme::tokens::radius::MD.into(),
                    },
                    ..Default::default()
                });

            let image_id = format!("cell_{cell_index}_out_{output_index}");
            let img_btn = button(img_container)
                .on_press(kglance_messages::NotebookMsg::OpenImageLightbox(image_id).into())
                .padding(0)
                .style(move |t: &iced::Theme, status: button::Status| {
                    let mut hover_color =
                        crate::ui::theme::AppTheme::from(t).palette().roles.accent;
                    let border_color = match status {
                        button::Status::Hovered => {
                            hover_color.a = 0.5;
                            hover_color
                        }
                        button::Status::Pressed => {
                            hover_color.a = 0.8;
                            hover_color
                        }
                        _ => iced::Color::TRANSPARENT,
                    };
                    button::Style {
                        background: None,
                        text_color: iced::Color::TRANSPARENT,
                        border: iced::Border {
                            width: crate::ui::theme::tokens::border::THIN,
                            color: border_color,
                            radius: crate::ui::theme::tokens::radius::MD.into(),
                        },
                        shadow: iced::Shadow::default(),
                        snap: false,
                    }
                });

            let img_with_tooltip = iced::widget::tooltip(
                img_btn,
                text("Open image in lightbox").size(crate::ui::theme::tokens::typography::CAPTION),
                iced::widget::tooltip::Position::FollowCursor,
            )
            .style(crate::ui::theme::default_tooltip);

            column![prompt_badge, img_with_tooltip]
                .spacing(crate::ui::theme::tokens::spacing::XS)
                .into()
        }
    }
}
