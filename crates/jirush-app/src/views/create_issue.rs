use iced::widget::{
    button, column, container, pick_list, row, rule, space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Font, Length};

use crate::message::Message;
use crate::state::{CreateIssueModalState, WorkspaceState};
use crate::theme::{self, Palette};

pub fn view<'a>(
    p: Palette,
    ws: &'a WorkspaceState,
    m: &'a CreateIssueModalState,
) -> Element<'a, Message> {
    let proj_keys: Vec<String> = ws.projects.iter().map(|pr| pr.key.clone()).collect();
    let type_names: Vec<String> = m.issue_types.iter().map(|t| t.name.clone()).collect();
    let selected_type_name = m
        .selected_issue_type_id
        .as_ref()
        .and_then(|id| m.issue_types.iter().find(|t| &t.id == id))
        .map(|t| t.name.clone());

    let prio_names: Vec<String> = ws.priorities.iter().map(|pr| pr.name.clone()).collect();
    let selected_prio_name = m
        .selected_priority_id
        .as_ref()
        .and_then(|id| ws.priorities.iter().find(|pr| &pr.id == id))
        .map(|pr| pr.name.clone());

    let mut assignee_names = vec!["Unassigned".to_string()];
    for u in &m.assignable_users {
        if !assignee_names.contains(&u.display_name) {
            assignee_names.push(u.display_name.clone());
        }
    }
    let selected_assignee_name = m
        .selected_assignee_id
        .as_ref()
        .and_then(|id| m.assignable_users.iter().find(|u| &u.account_id == id))
        .map(|u| u.display_name.clone())
        .unwrap_or_else(|| "Unassigned".into());
    let users_ref = &m.assignable_users;

    let mut form = column![
        row![
            text("Create issue")
                .size(18)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(p.text_primary),
            space::horizontal().width(Length::Fill),
            button(text("✕").size(14).color(p.text_subtle))
                .padding([4, 8])
                .style(theme::btn_subtle(p))
                .on_press(Message::CloseCreateIssueModal),
        ]
        .align_y(Alignment::Center),
        rule::horizontal(1),
        row![
            column![
                text("Project *").size(12).color(p.text_subtle),
                pick_list(
                    proj_keys,
                    Some(m.project_key.clone()),
                    Message::CreateProjectSelected,
                )
                .width(Length::Fill)
                .text_size(13)
                .padding([7, 10])
                .style(theme::pick_list_style(p)),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
            column![
                text("Issue Type *").size(12).color(p.text_subtle),
                pick_list(
                    type_names,
                    selected_type_name,
                    Message::CreateIssueTypeSelected,
                )
                .placeholder("Loading types...")
                .width(Length::Fill)
                .text_size(13)
                .padding([7, 10])
                .style(theme::pick_list_style(p)),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
        ]
        .spacing(12),
        column![
            text("Summary *").size(12).color(p.text_subtle),
            text_input("What needs to be done?", &m.summary)
                .on_input(Message::CreateSummaryChanged)
                .padding([8, 10])
                .size(13)
                .style(theme::input_style(p)),
        ]
        .spacing(4),
        column![
            text("Description (Markdown -> ADF)")
                .size(12)
                .color(p.text_subtle),
            container(
                text_editor(&m.description_editor)
                    .placeholder("Add acceptance criteria, steps, or code blocks...")
                    .on_action(Message::CreateDescriptionAction)
                    .height(140)
                    .padding(10)
                    .size(13)
                    .style(theme::editor_style(p)),
            )
            .width(Length::Fill),
        ]
        .spacing(4),
        row![
            column![
                text("Priority").size(12).color(p.text_subtle),
                pick_list(
                    prio_names,
                    selected_prio_name,
                    Message::CreatePrioritySelected,
                )
                .width(Length::Fill)
                .text_size(13)
                .padding([7, 10])
                .style(theme::pick_list_style(p)),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
            column![
                text("Assignee").size(12).color(p.text_subtle),
                pick_list(
                    assignee_names,
                    Some(selected_assignee_name),
                    move |chosen| {
                        if chosen == "Unassigned" {
                            Message::CreateAssigneeSelected(None)
                        } else if let Some(u) = users_ref.iter().find(|u| u.display_name == chosen)
                        {
                            Message::CreateAssigneeSelected(Some(u.account_id.clone()))
                        } else {
                            Message::NoOp
                        }
                    },
                )
                .width(Length::Fill)
                .text_size(13)
                .padding([7, 10])
                .style(theme::pick_list_style(p)),
                text_input("Filter assignable users...", &m.assignee_query)
                    .on_input(Message::CreateAssigneeSearchChanged)
                    .padding([5, 8])
                    .size(11)
                    .style(theme::input_style(p)),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
        ]
        .spacing(12),
    ]
    .spacing(12);

    if let Some(err) = &m.error {
        form = form.push(
            container(text(err).size(12).color(p.danger_fg))
                .width(Length::Fill)
                .padding([8, 10])
                .style(theme::pill_container(p.danger_bg, p.danger_fg, 4.0)),
        );
    }

    let mut create_btn = button(
        text(if m.is_submitting {
            "Creating..."
        } else {
            "Create"
        })
        .size(13)
        .font(Font {
            weight: iced::font::Weight::Semibold,
            ..Font::DEFAULT
        }),
    )
    .padding([8, 18])
    .style(theme::btn_primary(p));

    if !m.is_submitting {
        create_btn = create_btn.on_press(Message::SubmitCreateIssue);
    }

    form = form.push(
        row![
            space::horizontal().width(Length::Fill),
            button(text("Cancel").size(13))
                .padding([8, 14])
                .style(theme::btn_subtle(p))
                .on_press(Message::CloseCreateIssueModal),
            create_btn,
        ]
        .spacing(8),
    );

    let dialog = container(form)
        .width(580)
        .padding(24)
        .style(theme::elevated_card(p));

    iced::widget::mouse_area(
        container(iced::widget::opaque(dialog))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::modal_backdrop(p)),
    )
    .on_press(Message::CloseCreateIssueModal)
    .into()
}
