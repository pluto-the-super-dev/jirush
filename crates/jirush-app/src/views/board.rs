use iced::widget::{
    button, column, container, pick_list, row, scrollable, space, svg, text, text_input,
};
use iced::{Alignment, Element, Font, Length};
use jirush_core::models::{Issue, StatusCategory};

use crate::icons;
use crate::message::Message;
use crate::state::{WorkspaceState, WorkspaceView};
use crate::theme::{self, Palette};
use crate::views::user_avatar;

struct RenderedColumn<'a> {
    title: String,
    issues: Vec<&'a Issue>,
}

pub fn view<'a>(p: Palette, ws: &'a WorkspaceState) -> Element<'a, Message> {
    let project_name = ws
        .active_project()
        .map(|pr| pr.name.as_str())
        .unwrap_or("Projects");
    let project_key = ws.selected_project_key.as_deref().unwrap_or("");
    let board_name = ws
        .active_board()
        .map(|b| b.name.as_str())
        .unwrap_or("Board");

    let breadcrumb = text(format!(
        "Projects  /  {project_name} ({project_key})  /  {board_name}"
    ))
    .size(12)
    .color(p.text_subtlest);

    let title_text = if let Some(sp) = &ws.active_sprint {
        sp.name.clone()
    } else {
        board_name.to_string()
    };

    let mut header_row = row![
        text(title_text)
            .size(22)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_primary),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    if let Some(sp) = &ws.active_sprint {
        let dates = match (&sp.start_date, &sp.end_date) {
            (Some(s), Some(e)) => format!(
                "{} -> {}",
                s.get(..10).unwrap_or(s),
                e.get(..10).unwrap_or(e)
            ),
            _ => "Active Sprint".into(),
        };
        header_row = header_row.push(
            container(
                text(dates)
                    .size(11)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .color(p.status_prog_fg),
            )
            .padding([3, 8])
            .style(theme::pill_container(
                p.status_prog_bg,
                p.status_prog_fg,
                10.0,
            )),
        );
    }

    header_row = header_row.push(space::horizontal().width(Length::Fill));

    // View mode switcher pill (Board / List)
    let view_switch = container(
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
    .style(theme::pill_container(p.bg_sunken, p.text_primary, 5.0));

    header_row = header_row.push(view_switch);

    // Filter Toolbar matching New Jira Web
    let mut prio_options = vec!["All".to_string()];
    for pr in &ws.priorities {
        prio_options.push(pr.name.clone());
    }

    let toolbar = row![
        text_input("Search this board", &ws.board_search)
            .on_input(Message::BoardSearchChanged)
            .width(220)
            .padding([6, 10])
            .size(13)
            .style(theme::input_style(p)),
        button(text("Only my issues").size(12).font(Font {
            weight: if ws.only_my_issues {
                iced::font::Weight::Semibold
            } else {
                iced::font::Weight::Normal
            },
            ..Font::DEFAULT
        }),)
        .padding([6, 12])
        .style(theme::btn_nav_item(p, ws.only_my_issues))
        .on_press(Message::ToggleOnlyMyIssues),
        pick_list(
            prio_options,
            Some(ws.board_priority_filter.clone()),
            Message::BoardPriorityFilterChanged,
        )
        .text_size(12)
        .padding([6, 10])
        .style(theme::pick_list_style(p)),
        space::horizontal().width(Length::Fill),
        text(format!("{} issues", ws.filtered_board_issues().len()))
            .size(12)
            .color(p.text_subtlest),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let columns_data = group_issues_into_columns(ws);
    let selected_key = ws.detail.as_ref().map(|d| d.key.as_str());

    let board_content: Element<'a, Message> =
        if ws.board_issues.is_empty() && !ws.is_syncing {
            container(
                column![
                text("No issues on this board yet")
                    .size(16)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .color(p.text_primary),
                text("Create a new issue or switch to List & JQL view to query across the project.")
                    .size(13)
                    .color(p.text_subtle),
                row![
                    button(text("+ Create issue").size(13))
                        .padding([8, 14])
                        .style(theme::btn_primary(p))
                        .on_press(Message::OpenCreateIssueModal),
                    button(text("Open List & JQL").size(13))
                        .padding([8, 14])
                        .style(theme::btn_secondary(p))
                        .on_press(Message::SwitchWorkspaceView(WorkspaceView::List)),
                ]
                .spacing(10),
            ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        } else {
            let mut cols_row = row![].spacing(12).height(Length::Fill);
            for (col_idx, col_data) in columns_data.into_iter().enumerate() {
                cols_row = cols_row.push(render_column(p, col_data, selected_key, col_idx == 0));
            }

            scrollable(cols_row)
                .horizontal()
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::slim_scrollable(p))
                .into()
        };

    container(
        column![breadcrumb, header_row, toolbar, board_content]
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

fn group_issues_into_columns<'a>(ws: &'a WorkspaceState) -> Vec<RenderedColumn<'a>> {
    let filtered = ws.filtered_board_issues();

    if let Some(cfg) = &ws.board_config
        && !cfg.columns.is_empty()
    {
        let mut columns: Vec<RenderedColumn<'a>> = cfg
            .columns
            .iter()
            .map(|c| RenderedColumn {
                title: c.name.clone(),
                issues: Vec::new(),
            })
            .collect();

        let mut unassigned_col = Vec::new();

        for issue in filtered {
            if let Some(idx) = cfg
                .columns
                .iter()
                .position(|c| c.status_ids.iter().any(|sid| sid == &issue.status.id))
            {
                columns[idx].issues.push(issue);
            } else {
                unassigned_col.push(issue);
            }
        }

        if !unassigned_col.is_empty() {
            columns.push(RenderedColumn {
                title: "Other".into(),
                issues: unassigned_col,
            });
        }
        return columns;
    }

    // Fallback: group cleanly by Jira StatusCategory (To Do / In Progress / Done)
    let mut todo = Vec::new();
    let mut in_prog = Vec::new();
    let mut done = Vec::new();

    for issue in filtered {
        match issue.status.category {
            StatusCategory::InProgress => in_prog.push(issue),
            StatusCategory::Done => done.push(issue),
            StatusCategory::ToDo | StatusCategory::Unknown => todo.push(issue),
        }
    }

    vec![
        RenderedColumn {
            title: "TO DO".into(),
            issues: todo,
        },
        RenderedColumn {
            title: "IN PROGRESS".into(),
            issues: in_prog,
        },
        RenderedColumn {
            title: "DONE".into(),
            issues: done,
        },
    ]
}

fn render_column<'a>(
    p: Palette,
    col: RenderedColumn<'a>,
    selected_key: Option<&'a str>,
    is_first: bool,
) -> Element<'a, Message> {
    let count = col.issues.len();

    let header = container(
        row![
            text(col.title.to_ascii_uppercase())
                .size(11)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(p.text_subtle),
            container(
                text(count.to_string())
                    .size(11)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .color(p.text_subtle),
            )
            .padding([1, 6])
            .style(theme::pill_container(p.border_subtle, p.text_subtle, 10.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10, 10]);

    let mut cards = column![].spacing(8).padding(iced::Padding {
        top: 0.0,
        right: 8.0,
        bottom: 8.0,
        left: 8.0,
    });
    for issue in col.issues {
        let is_selected = selected_key == Some(issue.key.as_str());
        cards = cards.push(render_issue_card(p, issue, is_selected));
    }

    if is_first {
        cards = cards.push(
            button(text("+ Create issue").size(12).color(p.text_subtle))
                .width(Length::Fill)
                .padding([8, 10])
                .style(theme::btn_subtle(p))
                .on_press(Message::OpenCreateIssueModal),
        );
    }

    let cards_scroll = scrollable(cards)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::slim_scrollable(p));

    container(
        column![header, cards_scroll]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(284)
    .height(Length::Fill)
    .style(theme::board_column_style(p))
    .into()
}

fn render_issue_card<'a>(p: Palette, issue: &'a Issue, selected: bool) -> Element<'a, Message> {
    let mut card_col = column![
        text(&issue.summary)
            .size(13)
            .line_height(1.35)
            .color(p.text_primary),
    ]
    .spacing(8);

    if !issue.labels.is_empty() {
        let mut labels_row = row![].spacing(4);
        for lbl in issue.labels.iter().take(3) {
            labels_row = labels_row.push(
                container(text(lbl).size(10).color(p.text_subtle))
                    .padding([1, 6])
                    .style(theme::pill_container(p.bg_sunken, p.text_subtle, 3.0)),
            );
        }
        card_col = card_col.push(labels_row);
    }

    let prio_name = issue
        .priority
        .as_ref()
        .map(|pr| pr.name.as_str())
        .unwrap_or("Medium");

    let footer = row![
        row![
            svg(icons::issue_type_icon(&issue.issue_type.name))
                .width(15)
                .height(15),
            text(&issue.key)
                .size(12)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..Font::DEFAULT
                })
                .color(p.text_subtle),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        space::horizontal().width(Length::Fill),
        row![
            svg(icons::priority_icon(prio_name)).width(14).height(14),
            user_avatar(issue.assignee.as_ref(), 22.0),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .align_y(Alignment::Center);

    card_col = card_col.push(footer);

    button(card_col)
        .width(Length::Fill)
        .padding(12)
        .style(theme::btn_issue_card(p, selected))
        .on_press(Message::OpenIssue(issue.key.clone()))
        .into()
}
