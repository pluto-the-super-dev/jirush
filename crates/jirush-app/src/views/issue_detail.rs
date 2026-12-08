use iced::widget::{
    button, column, container, pick_list, row, rule, scrollable, space, svg, text, text_editor,
    text_input,
};
use iced::{Alignment, Element, Font, Length};

use crate::icons;
use crate::message::Message;
use crate::state::{IssueDetailState, WorkspaceState};
use crate::theme::{self, Palette};
use crate::views::{adf_view, format_relative_time, user_avatar};

pub fn view<'a>(
    p: Palette,
    ws: &'a WorkspaceState,
    d: &'a IssueDetailState,
) -> Element<'a, Message> {
    let issue = &d.issue;

    // Breadcrumb & Top Action Bar
    let site_browse_url = ws
        .profile
        .active_site()
        .map(|s| format!("{}/browse/{}", s.url.trim_end_matches('/'), d.key))
        .unwrap_or_default();

    let mut header_bar = row![
        svg(icons::issue_type_icon(&issue.issue_type.name))
            .width(16)
            .height(16),
        button(
            text(&d.key)
                .size(13)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..Font::DEFAULT
                })
                .color(p.brand),
        )
        .padding([3, 6])
        .style(theme::btn_subtle(p))
        .on_press(Message::CopyIssueKey(d.key.clone())),
        space::horizontal().width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !site_browse_url.is_empty() {
        header_bar = header_bar.push(
            button(text("Open in Web ↗").size(12).color(p.text_subtle))
                .padding([4, 8])
                .style(theme::btn_subtle(p))
                .on_press(Message::OpenUrl(site_browse_url)),
        );
    }

    header_bar = header_bar.push(
        button(text("✕").size(14).color(p.text_subtle))
            .padding([4, 8])
            .style(theme::btn_subtle(p))
            .on_press(Message::CloseIssueDetail),
    );

    // Editable Summary
    let summary_row = row![
        text_input("Issue summary", &d.summary_draft)
            .on_input(Message::DetailSummaryChanged)
            .on_submit(Message::SaveDetailSummary)
            .padding([8, 10])
            .size(17)
            .font(Font {
                weight: iced::font::Weight::Semibold,
                ..Font::DEFAULT
            })
            .width(Length::Fill)
            .style(theme::input_style(p)),
    ];

    let summary_save_row: Element<'a, Message> = if d.summary_draft.trim() != issue.summary {
        row![
            button(text("Save summary").size(12))
                .padding([4, 10])
                .style(theme::btn_primary(p))
                .on_press(Message::SaveDetailSummary),
            button(text("Discard").size(12))
                .padding([4, 10])
                .style(theme::btn_secondary(p))
                .on_press(Message::DetailSummaryChanged(issue.summary.clone())),
        ]
        .spacing(6)
        .into()
    } else {
        space::horizontal().width(0).into()
    };

    // Status Transition Picker (exact colored Jira workflow button!)
    let (st_bg, st_fg) = theme::status_colors(p, issue.status.category);
    let status_widget: Element<'a, Message> = if d.transitions.is_empty() {
        container(
            text(issue.status.name.to_ascii_uppercase())
                .size(12)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(st_fg),
        )
        .padding([6, 12])
        .style(theme::pill_container(st_bg, st_fg, 4.0))
        .into()
    } else {
        let mut names: Vec<String> = Vec::with_capacity(d.transitions.len() + 1);
        names.push(issue.status.name.clone());
        for t in &d.transitions {
            if !names.contains(&t.to.name) {
                names.push(t.to.name.clone());
            }
        }
        let transitions_ref = &d.transitions;
        let issue_key = d.key.clone();
        let current_name = issue.status.name.clone();
        pick_list(names, Some(current_name.clone()), move |chosen| {
            if chosen == current_name {
                return Message::NoOp;
            }
            if let Some(tr) = transitions_ref
                .iter()
                .find(|t| t.to.name == chosen || t.name == chosen)
            {
                Message::TransitionIssue {
                    issue_key: issue_key.clone(),
                    transition_id: tr.id.clone(),
                }
            } else {
                Message::NoOp
            }
        })
        .text_size(12)
        .padding([6, 12])
        .style(theme::pick_list_status_style(st_bg, st_fg))
        .into()
    };

    let status_bar = row![
        status_widget,
        space::horizontal().width(Length::Fill),
        if d.is_loading {
            text("Refreshing...").size(11).color(p.text_subtlest)
        } else if d.is_saving {
            text("Saving...").size(11).color(p.brand)
        } else {
            text("").size(11)
        },
    ]
    .align_y(Alignment::Center);

    // Description Section
    let desc_header = row![
        text("Description")
            .size(13)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_primary),
        space::horizontal().width(Length::Fill),
        button(
            text(if d.editing_description {
                "Cancel"
            } else {
                "Edit"
            })
            .size(12)
            .color(p.brand),
        )
        .padding([2, 8])
        .style(theme::btn_subtle(p))
        .on_press(Message::ToggleEditDescription),
    ]
    .align_y(Alignment::Center);

    let desc_body: Element<'a, Message> = if d.editing_description {
        column![
            container(
                text_editor(&d.description_editor)
                    .placeholder("Write description using Markdown...")
                    .on_action(Message::DetailDescriptionAction)
                    .height(180)
                    .padding(10)
                    .size(13)
                    .style(theme::editor_style(p)),
            )
            .width(Length::Fill),
            row![
                button(text("Save Description").size(12))
                    .padding([6, 12])
                    .style(theme::btn_primary(p))
                    .on_press(Message::SaveDetailDescription),
                button(text("Cancel").size(12))
                    .padding([6, 12])
                    .style(theme::btn_secondary(p))
                    .on_press(Message::ToggleEditDescription),
            ]
            .spacing(8),
        ]
        .spacing(8)
        .into()
    } else if let Some(adf) = &issue.description {
        container(adf_view::render_adf(p, adf))
            .width(Length::Fill)
            .padding(10)
            .style(theme::bordered_panel(p, 4.0))
            .into()
    } else {
        container(
            text("No description yet. Click Edit to add one.")
                .size(13)
                .color(p.text_subtlest),
        )
        .width(Length::Fill)
        .padding(10)
        .style(theme::bordered_panel(p, 4.0))
        .into()
    };

    // Details Metadata Box (Classic Jira Bordered Panel)
    let prio_names: Vec<String> = ws.priorities.iter().map(|pr| pr.name.clone()).collect();
    let cur_prio = issue.priority.as_ref().map(|pr| pr.name.clone());

    let assignee_label = issue
        .assignee
        .as_ref()
        .map(|a| a.display_name.clone())
        .unwrap_or_else(|| "Unassigned".into());

    let mut assignee_options = vec!["Unassigned".to_string()];
    for u in &d.assignable_users {
        if !assignee_options.contains(&u.display_name) {
            assignee_options.push(u.display_name.clone());
        }
    }
    if !assignee_options.contains(&assignee_label) {
        assignee_options.push(assignee_label.clone());
    }
    let assignable_ref = &d.assignable_users;

    let mut labels_row = row![].spacing(4);
    for lbl in &issue.labels {
        labels_row = labels_row.push(
            button(text(format!("{lbl} ×")).size(11).color(p.text_subtle))
                .padding([2, 7])
                .style(theme::btn_secondary(p))
                .on_press(Message::RemoveDetailLabel(lbl.clone())),
        );
    }

    let details_card = container(
        column![
            text("Details")
                .size(12)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(p.text_primary),
            rule::horizontal(1),
            // Assignee
            detail_field_row(
                p,
                "Assignee",
                column![
                    row![
                        user_avatar(issue.assignee.as_ref(), 22.0),
                        pick_list(assignee_options, Some(assignee_label), move |chosen| {
                            if chosen == "Unassigned" {
                                Message::DetailAssigneeSelected(None)
                            } else if let Some(u) =
                                assignable_ref.iter().find(|u| u.display_name == chosen)
                            {
                                Message::DetailAssigneeSelected(Some(u.account_id.clone()))
                            } else {
                                Message::NoOp
                            }
                        })
                        .width(Length::Fill)
                        .text_size(12)
                        .padding([4, 8])
                        .style(theme::pick_list_style(p)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text_input("Find assignable user...", &d.assignee_query)
                        .on_input(Message::DetailAssigneeSearchChanged)
                        .padding([4, 8])
                        .size(11)
                        .style(theme::input_style(p)),
                ]
                .spacing(4)
                .into(),
            ),
            // Priority
            detail_field_row(
                p,
                "Priority",
                if prio_names.is_empty() {
                    text(cur_prio.unwrap_or_else(|| "Medium".into()))
                        .size(12)
                        .color(p.text_primary)
                        .into()
                } else {
                    pick_list(prio_names, cur_prio, Message::DetailPriorityChanged)
                        .width(Length::Fill)
                        .text_size(12)
                        .padding([4, 8])
                        .style(theme::pick_list_style(p))
                        .into()
                },
            ),
            // Reporter
            detail_field_row(
                p,
                "Reporter",
                row![
                    user_avatar(issue.reporter.as_ref(), 20.0),
                    text(
                        issue
                            .reporter
                            .as_ref()
                            .map(|r| r.display_name.as_str())
                            .unwrap_or("—"),
                    )
                    .size(12)
                    .color(p.text_primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            ),
            // Labels
            detail_field_row(
                p,
                "Labels",
                column![
                    labels_row,
                    row![
                        text_input("Add label + Enter", &d.new_label_input)
                            .on_input(Message::DetailNewLabelChanged)
                            .on_submit(Message::AddDetailLabel)
                            .padding([4, 8])
                            .size(11)
                            .width(Length::Fill)
                            .style(theme::input_style(p)),
                    ],
                ]
                .spacing(4)
                .into(),
            ),
            // Timestamps
            row![
                text(format!("Created {}", format_relative_time(issue.created)))
                    .size(11)
                    .color(p.text_subtlest),
                space::horizontal().width(Length::Fill),
                text(format!("Updated {}", format_relative_time(issue.updated)))
                    .size(11)
                    .color(p.text_subtlest),
            ],
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(12)
    .style(theme::bordered_panel(p, 6.0));

    // Activity / Comments
    let mut comments_col = column![
        text(format!("Activity & Comments ({})", d.comments.len()))
            .size(13)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_primary),
        container(
            text_editor(&d.comment_editor)
                .placeholder("Add a comment (Markdown supported)...")
                .on_action(Message::CommentEditorAction)
                .height(86)
                .padding(8)
                .size(13)
                .style(theme::editor_style(p)),
        )
        .width(Length::Fill),
        row![
            button(text("Post Comment").size(12))
                .padding([6, 12])
                .style(theme::btn_primary(p))
                .on_press(Message::SubmitComment),
        ],
    ]
    .spacing(8);

    for c in &d.comments {
        comments_col = comments_col.push(
            container(
                column![
                    row![
                        user_avatar(Some(&c.author), 22.0),
                        text(&c.author.display_name)
                            .size(12)
                            .font(Font {
                                weight: iced::font::Weight::Semibold,
                                ..Font::DEFAULT
                            })
                            .color(p.text_primary),
                        space::horizontal().width(Length::Fill),
                        text(format_relative_time(c.created))
                            .size(11)
                            .color(p.text_subtlest),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    adf_view::render_adf(p, &c.body),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(10)
            .style(theme::bordered_panel(p, 6.0)),
        );
    }

    let body = column![
        summary_row,
        summary_save_row,
        status_bar,
        desc_header,
        desc_body,
        details_card,
        comments_col,
    ]
    .spacing(12)
    .padding(iced::Padding {
        top: 4.0,
        right: 4.0,
        bottom: 16.0,
        left: 4.0,
    });

    container(
        column![
            header_bar,
            rule::horizontal(1),
            scrollable(body)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::slim_scrollable(p)),
        ]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([14, 16])
    .style(theme::surface_canvas(p))
    .into()
}

fn detail_field_row<'a>(
    p: Palette,
    label: &'a str,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    row![
        container(
            text(label)
                .size(12)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..Font::DEFAULT
                })
                .color(p.text_subtle),
        )
        .width(86),
        container(content).width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Start)
    .into()
}
