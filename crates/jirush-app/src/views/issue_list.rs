use iced::widget::{
    button, column, container, row, rule, scrollable, space, svg, text, text_input,
};
use iced::{Alignment, Element, Font, Length};

use crate::icons;
use crate::message::Message;
use crate::state::{QuickFilter, WorkspaceState, WorkspaceView};
use crate::theme::{self, Palette};
use crate::views::{format_relative_time, status_lozenge, user_avatar};

pub fn view<'a>(p: Palette, ws: &'a WorkspaceState) -> Element<'a, Message> {
    let header_title = match ws.quick_filter {
        QuickFilter::ForYou => "For you — Assigned to me".to_string(),
        QuickFilter::Recent => "Recently updated issues".to_string(),
        QuickFilter::AllOpen => "All open issues".to_string(),
        QuickFilter::Project => format!(
            "{} — Issues",
            ws.active_project()
                .map(|pr| pr.name.as_str())
                .unwrap_or("Issues")
        ),
    };

    let header_row = row![
        text(header_title)
            .size(22)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_primary),
        space::horizontal().width(Length::Fill),
        container(
            row![
                button(text("Board").size(12))
                    .padding([5, 10])
                    .style(theme::btn_tab(p, ws.view == WorkspaceView::Board))
                    .on_press(Message::SwitchWorkspaceView(WorkspaceView::Board)),
                button(text("List").size(12))
                    .padding([5, 10])
                    .style(theme::btn_tab(p, ws.view == WorkspaceView::List))
                    .on_press(Message::SwitchWorkspaceView(WorkspaceView::List)),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(theme::pill_container(p.bg_sunken, p.text_primary, 5.0)),
    ]
    .align_y(Alignment::Center);

    let jql_bar = row![
        container(
            text("JQL")
                .size(11)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(p.brand),
        )
        .padding([6, 9])
        .style(theme::pill_container(p.info_bg, p.brand, 4.0)),
        text_input(
            "project = \"KEY\" AND statusCategory != Done ORDER BY updated DESC",
            &ws.jql_input,
        )
        .font(Font::MONOSPACE)
        .on_input(Message::JqlInputChanged)
        .on_submit(Message::RunJqlSearch)
        .padding([7, 10])
        .size(12)
        .width(Length::Fill)
        .style(theme::input_style(p)),
        button(text("Search").size(13).font(Font {
            weight: iced::font::Weight::Semibold,
            ..Font::DEFAULT
        }),)
        .padding([7, 16])
        .style(theme::btn_primary(p))
        .on_press(Message::RunJqlSearch),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // Table Header
    let table_header = container(
        row![
            col_header(p, "T", 28),
            col_header(p, "Key", 96),
            col_header_fill(p, "Summary"),
            col_header(p, "Status", 132),
            col_header(p, "Assignee", 150),
            col_header(p, "Priority", 92),
            col_header(p, "Updated", 96),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 12])
    .style(theme::surface_sunken(p));

    let selected_key = ws.detail.as_ref().map(|d| d.key.as_str());
    let mut rows_col = column![];

    if ws.list_issues.is_empty() {
        rows_col = rows_col.push(
            container(
                text(if ws.is_syncing {
                    "Searching Jira Cloud..."
                } else {
                    "No issues match your JQL query."
                })
                .size(13)
                .color(p.text_subtlest),
            )
            .width(Length::Fill)
            .padding(28)
            .center_x(Length::Fill),
        );
    } else {
        for issue in &ws.list_issues {
            let is_selected = selected_key == Some(issue.key.as_str());
            let prio_name = issue
                .priority
                .as_ref()
                .map(|pr| pr.name.as_str())
                .unwrap_or("Medium");
            let assignee_name = issue
                .assignee
                .as_ref()
                .map(|a| a.display_name.as_str())
                .unwrap_or("Unassigned");

            let issue_row = button(
                row![
                    container(
                        svg(icons::issue_type_icon(&issue.issue_type.name))
                            .width(16)
                            .height(16),
                    )
                    .width(28),
                    container(
                        text(&issue.key)
                            .size(12)
                            .font(Font {
                                weight: iced::font::Weight::Semibold,
                                ..Font::DEFAULT
                            })
                            .color(p.brand),
                    )
                    .width(96),
                    container(text(&issue.summary).size(13).color(p.text_primary))
                        .width(Length::Fill),
                    container(status_lozenge(p, &issue.status)).width(132),
                    container(
                        row![
                            user_avatar(issue.assignee.as_ref(), 20.0),
                            text(assignee_name).size(12).color(p.text_subtle),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .width(150),
                    container(
                        row![
                            svg(icons::priority_icon(prio_name)).width(14).height(14),
                            text(prio_name).size(12).color(p.text_subtle),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    )
                    .width(92),
                    container(
                        text(format_relative_time(issue.updated))
                            .size(12)
                            .color(p.text_subtlest),
                    )
                    .width(96),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 12])
            .style(theme::btn_nav_item(p, is_selected))
            .on_press(Message::OpenIssue(issue.key.clone()));

            rows_col = rows_col.push(issue_row).push(rule::horizontal(1));
        }
    }

    let mut footer_row = row![
        text(format!("Showing {} issues", ws.list_issues.len()))
            .size(12)
            .color(p.text_subtlest),
        space::horizontal().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if !ws.is_last_page && ws.next_page_token.is_some() {
        footer_row = footer_row.push(
            button(text("Load more issues").size(12))
                .padding([6, 14])
                .style(theme::btn_secondary(p))
                .on_press(Message::LoadMoreJql),
        );
    }

    let table_box = container(
        column![
            table_header,
            scrollable(rows_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::slim_scrollable(p)),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::bordered_panel(p, 6.0));

    container(
        column![header_row, jql_bar, table_box, footer_row]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([16, 20])
    .style(theme::surface_canvas(p))
    .into()
}

fn col_header<'a>(p: Palette, label: &'a str, width: u32) -> Element<'a, Message> {
    container(
        text(label)
            .size(11)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_subtlest),
    )
    .width(width)
    .into()
}

fn col_header_fill<'a>(p: Palette, label: &'a str) -> Element<'a, Message> {
    container(
        text(label)
            .size(11)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_subtlest),
    )
    .width(Length::Fill)
    .into()
}
