use iced::widget::{button, container, image, pick_list, row, rule, space, text};
use iced::{Alignment, Element, Font, Length};

use crate::icons;
use crate::message::Message;
use crate::state::WorkspaceState;
use crate::theme::{self, Palette};
use crate::views::user_avatar;

pub fn view<'a>(p: Palette, ws: &'a WorkspaceState) -> Element<'a, Message> {
    let sidebar_btn = button(
        text(if ws.sidebar_open { "◧" } else { "☰" })
            .size(15)
            .color(p.text_subtle),
    )
    .padding([5, 8])
    .style(theme::btn_subtle(p))
    .on_press(Message::ToggleSidebar);

    let brand = row![
        image(icons::jirush_logo_image()).width(24).height(24),
        text("Jirush")
            .size(16)
            .font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            })
            .color(p.text_primary),
    ]
    .spacing(7)
    .align_y(Alignment::Center);

    let site_names: Vec<String> = ws.profile.sites.iter().map(|s| s.name.clone()).collect();
    let current_site_name = ws.profile.active_site().map(|s| s.name.clone());

    let site_picker: Element<'a, Message> = if site_names.len() > 1 {
        let sites_ref = &ws.profile.sites;
        pick_list(site_names, current_site_name, move |chosen| {
            let idx = sites_ref.iter().position(|s| s.name == chosen).unwrap_or(0);
            Message::SwitchSite(idx)
        })
        .text_size(12)
        .padding([4, 8])
        .style(theme::pick_list_style(p))
        .into()
    } else {
        container(
            text(current_site_name.unwrap_or_else(|| "Atlassian".into()))
                .size(12)
                .color(p.text_subtle),
        )
        .padding([4, 8])
        .style(theme::pill_container(p.bg_sunken, p.text_subtle, 4.0))
        .into()
    };

    // Centered Jira-style global search bar (opens Command Palette Ctrl+K)
    let search_trigger = button(
        row![
            text("🔍").size(12).color(p.text_subtlest),
            text("Search issues, projects, or press Ctrl+K")
                .size(13)
                .color(p.text_subtlest),
            space::horizontal().width(Length::Fill),
            container(text("Ctrl+K").size(11).color(p.text_subtlest))
                .padding([1, 5])
                .style(theme::pill_container(p.bg_sunken, p.text_subtlest, 3.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(440)
    .padding([6, 12])
    .style(theme::btn_secondary(p))
    .on_press(Message::OpenCommandPalette);

    let create_btn = button(text("+ Create").size(13).font(Font {
        weight: iced::font::Weight::Semibold,
        ..Font::DEFAULT
    }))
    .padding([6, 14])
    .style(theme::btn_primary(p))
    .on_press(Message::OpenCreateIssueModal);

    let sync_badge: Element<'a, Message> = if ws.is_syncing {
        container(text("Syncing…").size(11).color(p.brand))
            .padding([3, 8])
            .style(theme::pill_container(p.info_bg, p.brand, 10.0))
            .into()
    } else {
        space::horizontal().width(0).into()
    };

    let refresh_btn = button(text("↻").size(15).color(p.text_subtle))
        .padding([5, 8])
        .style(theme::btn_subtle(p))
        .on_press(Message::RefreshWorkspace);

    let theme_btn = button(
        text(if p.is_dark { "☀" } else { "☾" })
            .size(14)
            .color(p.text_subtle),
    )
    .padding([5, 8])
    .style(theme::btn_subtle(p))
    .on_press(Message::ToggleTheme);

    let account_user = jirush_core::models::JiraUser {
        account_id: ws.profile.account_id.clone().unwrap_or_default(),
        display_name: ws.profile.display_name.clone(),
        email_address: Some(ws.profile.email.clone()),
        avatar_url: None,
    };

    let avatar_btn = button(user_avatar(Some(&account_user), 28.0))
        .padding(2)
        .style(theme::btn_subtle(p))
        .on_press(Message::ToggleAccountMenu);

    let bar = container(
        row![
            row![sidebar_btn, brand, site_picker]
                .spacing(10)
                .align_y(Alignment::Center),
            space::horizontal().width(Length::FillPortion(1)),
            row![search_trigger, create_btn]
                .spacing(8)
                .align_y(Alignment::Center),
            space::horizontal().width(Length::FillPortion(1)),
            row![sync_badge, refresh_btn, theme_btn, avatar_btn]
                .spacing(6)
                .align_y(Alignment::Center),
        ]
        .width(Length::Fill)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(50)
    .padding([0, 14])
    .center_y(50)
    .style(theme::topbar_style(p));

    bar.into()
}

pub fn account_menu_overlay<'a>(p: Palette, ws: &'a WorkspaceState) -> Element<'a, Message> {
    let site_url = ws
        .profile
        .active_site()
        .map(|s| s.url.as_str())
        .unwrap_or("");

    let card = container(
        iced::widget::column![
            text(&ws.profile.display_name)
                .size(14)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(p.text_primary),
            text(&ws.profile.email).size(12).color(p.text_subtle),
            text(site_url).size(11).color(p.text_subtlest),
            rule::horizontal(1),
            button(text("Switch / Add Account").size(13))
                .width(Length::Fill)
                .padding([7, 10])
                .style(theme::btn_subtle(p))
                .on_press(Message::AddAnotherAccount),
            button(text("Sign Out").size(13).color(p.danger_fg))
                .width(Length::Fill)
                .padding([7, 10])
                .style(theme::btn_subtle(p))
                .on_press(Message::LogoutCurrentAccount),
        ]
        .spacing(6),
    )
    .width(250)
    .padding(14)
    .style(theme::elevated_card(p));

    // Click outside dismisses menu; opaque keeps clicks inside card from bubbling.
    iced::widget::mouse_area(
        container(iced::widget::opaque(card))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([54, 14])
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::alignment::Vertical::Top),
    )
    .on_press(Message::ToggleAccountMenu)
    .into()
}
