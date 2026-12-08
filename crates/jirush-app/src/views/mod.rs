pub mod adf_view;
pub mod board;
pub mod command_palette;
pub mod create_issue;
pub mod issue_detail;
pub mod issue_list;
pub mod login;
pub mod sidebar;
pub mod toast;
pub mod topbar;

use chrono::{DateTime, Utc};
use iced::widget::{column, container, image, row, rule, text};
use iced::{Alignment, Element, Font, Length};
use jirush_core::models::{IssueStatus, JiraUser};

use crate::icons;
use crate::message::Message;
use crate::state::{AppState, Screen, WorkspaceState, WorkspaceView};
use crate::theme::{self, Palette};

pub fn view(app: &AppState) -> Element<'_, Message> {
    let p = theme::palette(app.config.theme);

    let base: Element<'_, Message> = match &app.screen {
        Screen::Booting => container(
            column![
                image(icons::jirush_logo_image()).width(48).height(48),
                text("Starting Jirush...").size(15).color(p.text_subtle),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::surface_canvas(p))
        .into(),

        Screen::Login(login_state) => login::view(p, login_state),

        Screen::Workspace(ws) => workspace_view(p, ws),
    };

    if app.toasts.is_empty() {
        base
    } else {
        iced::widget::stack![base, toast::view(p, &app.toasts)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn workspace_view<'a>(p: Palette, ws: &'a WorkspaceState) -> Element<'a, Message> {
    let header = topbar::view(p, ws);

    let main_area: Element<'a, Message> = match ws.view {
        WorkspaceView::Board => board::view(p, ws),
        WorkspaceView::List => issue_list::view(p, ws),
    };

    let content_row: Element<'a, Message> = if let Some(detail) = &ws.detail {
        let split_main = container(main_area)
            .width(Length::FillPortion(6))
            .height(Length::Fill);
        let detail_panel = container(issue_detail::view(p, ws, detail))
            .width(Length::FillPortion(4))
            .max_width(540)
            .height(Length::Fill);

        row![
            split_main,
            rule::vertical(1).style(move |_| rule::Style {
                color: p.border_subtle,
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }),
            detail_panel,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        container(main_area)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    let body = if ws.sidebar_open {
        row![sidebar::view(p, ws), content_row]
            .width(Length::Fill)
            .height(Length::Fill)
    } else {
        row![content_row].width(Length::Fill).height(Length::Fill)
    };

    let shell = container(
        column![header, body]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::surface_canvas(p));

    let mut layers: Vec<Element<'a, Message>> = vec![shell.into()];

    if ws.account_menu_open {
        layers.push(topbar::account_menu_overlay(p, ws));
    }
    if let Some(modal) = &ws.create_modal {
        layers.push(create_issue::view(p, ws, modal));
    }
    if let Some(cp) = &ws.command_palette {
        layers.push(command_palette::view(p, ws, cp));
    }

    iced::widget::stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

pub fn status_lozenge<'a>(p: Palette, status: &IssueStatus) -> Element<'a, Message> {
    let (bg, fg) = theme::status_colors(p, status.category);
    container(
        text(status.name.to_ascii_uppercase())
            .size(11)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(fg),
    )
    .padding([2, 7])
    .style(theme::pill_container(bg, fg, 3.0))
    .into()
}

pub fn user_avatar<'a>(user: Option<&JiraUser>, diameter: f32) -> Element<'a, Message> {
    match user {
        Some(u) => {
            let bg = theme::avatar_color(&u.display_name);
            container(
                text(u.initials())
                    .size((diameter * 0.42).max(10.0))
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..Font::DEFAULT
                    })
                    .color(iced::Color::WHITE),
            )
            .width(diameter)
            .height(diameter)
            .center_x(diameter)
            .center_y(diameter)
            .style(theme::pill_container(
                bg,
                iced::Color::WHITE,
                diameter / 2.0,
            ))
            .into()
        }
        None => container(
            text("—")
                .size((diameter * 0.45).max(10.0))
                .color(iced::Color::from_rgb(0.5, 0.54, 0.6)),
        )
        .width(diameter)
        .height(diameter)
        .center_x(diameter)
        .center_y(diameter)
        .style(theme::pill_container(
            iced::Color::from_rgba(0.5, 0.55, 0.62, 0.16),
            iced::Color::from_rgb(0.5, 0.54, 0.6),
            diameter / 2.0,
        ))
        .into(),
    }
}

pub fn format_relative_time(dt: Option<DateTime<Utc>>) -> String {
    let Some(t) = dt else {
        return "—".into();
    };
    let diff = Utc::now().signed_duration_since(t);
    if diff.num_minutes() < 1 {
        "Just now".into()
    } else if diff.num_minutes() < 60 {
        format!("{}m ago", diff.num_minutes())
    } else if diff.num_hours() < 24 {
        format!("{}h ago", diff.num_hours())
    } else if diff.num_days() < 30 {
        format!("{}d ago", diff.num_days())
    } else {
        t.format("%b %d, %Y").to_string()
    }
}
