use iced::widget::{button, column, container, pick_list, row, rule, scrollable, text, text_input};
use iced::{Alignment, Element, Font, Length};

use crate::message::Message;
use crate::state::{QuickFilter, WorkspaceState, WorkspaceView};
use crate::theme::{self, Palette};

pub fn view<'a>(p: Palette, ws: &'a WorkspaceState) -> Element<'a, Message> {
    let quick_section = column![
        section_label(p, "YOUR WORK"),
        nav_button(
            p,
            "For you",
            ws.quick_filter == QuickFilter::ForYou,
            Message::SelectQuickFilter(QuickFilter::ForYou),
        ),
        nav_button(
            p,
            "Recent",
            ws.quick_filter == QuickFilter::Recent,
            Message::SelectQuickFilter(QuickFilter::Recent),
        ),
        nav_button(
            p,
            "All open issues",
            ws.quick_filter == QuickFilter::AllOpen,
            Message::SelectQuickFilter(QuickFilter::AllOpen),
        ),
    ]
    .spacing(2);

    let mut project_section = column![
        section_label(p, "PROJECTS"),
        text_input("Filter projects...", &ws.project_filter)
            .on_input(Message::ProjectFilterChanged)
            .padding([6, 8])
            .size(12)
            .style(theme::input_style(p)),
    ]
    .spacing(6);

    let filter_q = ws.project_filter.trim().to_ascii_lowercase();
    let mut projects_list = column![].spacing(3);

    for proj in &ws.projects {
        if !filter_q.is_empty()
            && !proj.key.to_ascii_lowercase().contains(&filter_q)
            && !proj.name.to_ascii_lowercase().contains(&filter_q)
        {
            continue;
        }

        let is_selected = ws.selected_project_key.as_deref() == Some(proj.key.as_str())
            && ws.quick_filter == QuickFilter::Project;

        let badge_bg = theme::avatar_color(&proj.key);
        let proj_badge = container(
            text(proj.key.chars().take(2).collect::<String>())
                .size(10)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(iced::Color::WHITE),
        )
        .width(20)
        .height(20)
        .center_x(20)
        .center_y(20)
        .style(theme::pill_container(badge_bg, iced::Color::WHITE, 4.0));

        let proj_btn = button(
            row![
                proj_badge,
                column![
                    text(&proj.name).size(13).font(Font {
                        weight: if is_selected {
                            iced::font::Weight::Semibold
                        } else {
                            iced::font::Weight::Normal
                        },
                        ..Font::DEFAULT
                    }),
                    text(&proj.key).size(10).color(p.text_subtlest),
                ]
                .spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 8])
        .style(theme::btn_nav_item(p, is_selected))
        .on_press(Message::SelectProject(proj.key.clone()));

        projects_list = projects_list.push(proj_btn);

        // Expand sub-navigation for active project just like New Jira Web!
        if is_selected {
            let mut sub_nav = column![].spacing(2).padding(iced::Padding {
                top: 2.0,
                right: 0.0,
                bottom: 6.0,
                left: 14.0,
            });

            if ws.boards.len() > 1 {
                let board_names: Vec<String> = ws.boards.iter().map(|b| b.name.clone()).collect();
                let active_board_name = ws.active_board().map(|b| b.name.clone());
                let boards_ref = &ws.boards;
                sub_nav = sub_nav.push(
                    pick_list(board_names, active_board_name, move |chosen| {
                        let id = boards_ref
                            .iter()
                            .find(|b| b.name == chosen)
                            .map(|b| b.id)
                            .unwrap_or(0);
                        Message::SelectBoard(id)
                    })
                    .width(Length::Fill)
                    .text_size(12)
                    .padding([5, 8])
                    .style(theme::pick_list_style(p)),
                );
            }

            sub_nav = sub_nav
                .push(nav_button(
                    p,
                    "⊞  Board",
                    ws.view == WorkspaceView::Board,
                    Message::SwitchWorkspaceView(WorkspaceView::Board),
                ))
                .push(nav_button(
                    p,
                    "☰  List & JQL",
                    ws.view == WorkspaceView::List,
                    Message::SwitchWorkspaceView(WorkspaceView::List),
                ));

            projects_list = projects_list.push(sub_nav);
        }
    }

    if ws.projects.is_empty() {
        projects_list = projects_list.push(
            text(if ws.is_syncing {
                "Loading projects..."
            } else {
                "No projects found"
            })
            .size(12)
            .color(p.text_subtlest),
        );
    }

    project_section = project_section.push(
        scrollable(projects_list)
            .height(Length::Fill)
            .style(theme::slim_scrollable(p)),
    );

    let footer = container(
        text("Shortcuts: Ctrl+K  •  C New  •  Ctrl+R Sync")
            .size(11)
            .color(p.text_subtlest),
    )
    .padding([8, 4]);

    container(
        column![quick_section, rule::horizontal(1), project_section, footer,]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(244)
    .height(Length::Fill)
    .padding(12)
    .style(theme::surface_sunken(p))
    .into()
}

fn section_label<'a>(p: Palette, title: &'a str) -> Element<'a, Message> {
    container(
        text(title)
            .size(11)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_subtlest),
    )
    .padding([4, 8])
    .into()
}

fn nav_button<'a>(p: Palette, label: &'a str, active: bool, msg: Message) -> Element<'a, Message> {
    button(text(label).size(13).font(Font {
        weight: if active {
            iced::font::Weight::Semibold
        } else {
            iced::font::Weight::Normal
        },
        ..Font::DEFAULT
    }))
    .width(Length::Fill)
    .padding([7, 10])
    .style(theme::btn_nav_item(p, active))
    .on_press(msg)
    .into()
}
