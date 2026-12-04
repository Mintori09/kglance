use std::path::Path;

use iced::widget::{button, row, text};
use iced::{Alignment, Border, Element, Font, Shadow, Theme};

use crate::app::Message;
use crate::ui::theme::AppTheme;
use crate::ui::theme::color::base::BaseColors;
use crate::ui::theme::color::roles;
use crate::ui::theme::tokens::{radius, spacing, typography};

pub fn create_breadcrumbs<'a>(
    folder_path: &'a str,
    main_font: Font,
    theme: AppTheme,
) -> Element<'a, Message> {
    let path = Path::new(folder_path);
    let mut segments = Vec::new();

    let mut current = Some(path);
    while let Some(p) = current {
        if let Some(file_name) = p.file_name().and_then(|s| s.to_str()) {
            segments.push((file_name.to_string(), p.to_string_lossy().into_owned()));
        } else if p == Path::new("/") {
            segments.push(("/".to_string(), "/".to_string()));
            break;
        }
        current = p.parent();
    }
    segments.reverse();

    if segments.is_empty() {
        return text(folder_path)
            .size(typography::BODY)
            .font(main_font)
            .into();
    }

    let mut breadcrumbs_row = row![].spacing(spacing::XXS).align_y(Alignment::Center);
    let total = segments.len();

    for (idx, (name, target_path)) in segments.into_iter().enumerate() {
        let is_last = idx == total - 1;

        if is_last {
            let label = text(name)
                .size(typography::CAPTION)
                .font(main_font)
                .color(theme.palette().base.text_dim);
            breadcrumbs_row = breadcrumbs_row.push(label);
        } else {
            let dim = theme.palette().base.text_dim;
            let btn = button(
                text(name)
                    .size(typography::CAPTION)
                    .font(main_font)
                    .color(dim),
            )
            .padding([spacing::XXS as u16, spacing::XS as u16])
            .on_press(crate::app::messages::NavigationMsg::OpenPath(target_path).into())
            .style(breadcrumb_button_style);

            let separator = text("›")
                .size(typography::CAPTION)
                .font(main_font)
                .color(dim);

            breadcrumbs_row = breadcrumbs_row.push(btn).push(separator);
        }
    }

    breadcrumbs_row.into()
}

fn breadcrumb_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let p = BaseColors::palette(theme);
    let role = roles::palette(theme);
    let sb = AppTheme::from(theme).palette().sidebar;

    let (bg, text_color) = match status {
        button::Status::Hovered => (Some(sb.hover_press.into()), role.accent_hover),
        button::Status::Pressed => (Some(sb.hover_press.into()), role.accent_pressed),
        _ => (None, p.text_dim),
    };

    button::Style {
        background: bg,
        text_color,
        border: Border {
            radius: radius::SM.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}
