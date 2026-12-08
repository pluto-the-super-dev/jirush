use iced::widget::{button, column, container, image, radio, row, rule, space, text, text_input};
use iced::{Alignment, Element, Font, Length};

use crate::icons;
use crate::message::Message;
use crate::state::{LoginState, LoginTab};
use crate::theme::{self, Palette};

pub fn view<'a>(p: Palette, state: &'a LoginState) -> Element<'a, Message> {
    let header = column![
        row![
            image(icons::jirush_logo_image()).width(40).height(40),
            text("Jirush")
                .size(26)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(p.text_primary),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text("Sign in with your Atlassian account")
            .size(14)
            .color(p.text_subtle),
    ]
    .spacing(8)
    .align_x(Alignment::Center);

    let body: Element<'a, Message> = if let Some(picker) = &state.pending_site_picker {
        let mut sites_col = column![
            text(format!("Signed in as {}", picker.user.display_name))
                .size(15)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..Font::DEFAULT
                })
                .color(p.text_primary),
            text("Choose the Jira Cloud site to open:")
                .size(13)
                .color(p.text_subtle),
        ]
        .spacing(10);

        for (idx, site) in picker.sites.iter().enumerate() {
            let label = format!("{}  ({})", site.name, site.url);
            sites_col = sites_col.push(
                radio(
                    label,
                    idx,
                    Some(picker.selected_index),
                    Message::SelectPendingOAuthSite,
                )
                .size(16),
            );
        }

        sites_col = sites_col.push(
            button(
                text("Open Selected Site")
                    .size(14)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .center(),
            )
            .width(Length::Fill)
            .padding([10, 16])
            .style(theme::btn_primary(p))
            .on_press(Message::ConfirmPendingOAuthSite),
        );

        sites_col.into()
    } else if state.is_waiting_oauth {
        column![
            container(
                column![
                    text("Complete sign-in in your browser")
                        .size(15)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..Font::DEFAULT
                        })
                        .color(p.text_primary),
                    text("After you click Accept on Atlassian, the browser will automatically open Jirush via jirush:// (with local loopback fallback).")
                        .size(12)
                        .line_height(1.45)
                        .color(p.text_subtle),
                    button(text("Cancel Login").size(13).center())
                        .padding([8, 16])
                        .style(theme::btn_secondary(p))
                        .on_press(Message::CancelOAuthLogin),
                ]
                .spacing(12)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(20)
            .style(theme::bordered_panel(p, 6.0)),
        ]
        .spacing(12)
        .into()
    } else {
        let mut main_col = column![].spacing(14);

        // 1-Click Magic Browser Login Hero CTA
        let cta_label = if state.is_magic_login_ready() {
            "Continue with Atlassian  ->"
        } else {
            "Set up Browser Login / Sign in  ->"
        };

        main_col = main_col.push(
            button(
                text(cta_label)
                    .size(14)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .center(),
            )
            .width(Length::Fill)
            .padding([12, 16])
            .style(theme::btn_primary(p))
            .on_press(Message::StartOAuthLogin),
        );

        let helper_hint = if state.is_magic_login_ready() {
            "Opens Atlassian login in your default browser and returns automatically to Jirush."
        } else {
            "1-click browser login works via an Auth Broker URL, a one-time OAuth app in .env, or API Token below."
        };

        main_col = main_col.push(
            text(helper_hint)
                .size(12)
                .line_height(1.4)
                .color(p.text_subtlest)
                .center(),
        );

        main_col = main_col.push(rule::horizontal(1));

        main_col = main_col.push(
            button(
                row![
                    text(if state.show_more_options {
                        "▾  Hide sign-in options"
                    } else {
                        "▸  More sign-in options (API Token / One-time OAuth)"
                    })
                    .size(12)
                    .font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .color(p.text_subtle),
                    space::horizontal().width(Length::Fill),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(theme::btn_subtle(p))
            .on_press(Message::ToggleMoreLoginOptions),
        );

        if state.show_more_options {
            let tabs = container(
                row![
                    button(text("API Token (No Setup)").size(12).center())
                        .width(Length::Fill)
                        .padding([7, 10])
                        .style(theme::btn_tab(p, state.tab == LoginTab::ApiToken))
                        .on_press(Message::SwitchLoginTab(LoginTab::ApiToken)),
                    button(text("Browser Auth Setup").size(12).center())
                        .width(Length::Fill)
                        .padding([7, 10])
                        .style(theme::btn_tab(p, state.tab == LoginTab::OAuth2))
                        .on_press(Message::SwitchLoginTab(LoginTab::OAuth2)),
                ]
                .spacing(6),
            )
            .padding(4)
            .style(theme::pill_container(p.bg_sunken, p.text_primary, 6.0));

            let panel: Element<'a, Message> = match state.tab {
                LoginTab::ApiToken => api_token_tab(p, state),
                LoginTab::OAuth2 => browser_setup_tab(p, state),
            };

            main_col = main_col.push(tabs).push(panel);
        }

        if let Some(err) = &state.error {
            main_col = main_col.push(
                container(text(err).size(12).color(p.danger_fg))
                    .width(Length::Fill)
                    .padding([10, 12])
                    .style(theme::pill_container(p.danger_bg, p.danger_fg, 4.0)),
            );
        }

        main_col.into()
    };

    let card = container(column![header, body].spacing(20))
        .width(450)
        .padding(32)
        .style(theme::elevated_card(p));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::surface_sunken(p))
        .into()
}

fn browser_setup_tab<'a>(p: Palette, state: &'a LoginState) -> Element<'a, Message> {
    let mut col = column![
        column![
            text("Auth Broker URL (Zero-key 1-click browser login)")
                .size(12)
                .color(p.text_subtle),
            text_input(
                "https://jirush-auth-broker.your-name.workers.dev",
                &state.auth_broker_url,
            )
            .on_input(Message::AuthBrokerUrlChanged)
            .padding([8, 10])
            .size(13)
            .style(theme::input_style(p)),
        ]
        .spacing(4),
        row![
            text("Or configure direct OAuth 2.0 (saved once in OS Keychain)")
                .size(11)
                .color(p.text_subtlest),
            space::horizontal().width(Length::Fill),
            button(
                text(if state.show_oauth_advanced {
                    "Hide"
                } else {
                    "Direct OAuth"
                })
                .size(11)
                .color(p.brand),
            )
            .padding([2, 6])
            .style(theme::btn_subtle(p))
            .on_press(Message::ToggleOAuthAdvanced),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if state.show_oauth_advanced {
        col = col
            .push(
                column![
                    text("Atlassian Client ID").size(12).color(p.text_subtle),
                    text_input("Client ID", &state.oauth_client_id)
                        .on_input(Message::OAuthClientIdChanged)
                        .padding([8, 10])
                        .size(13)
                        .style(theme::input_style(p)),
                ]
                .spacing(4),
            )
            .push(
                column![
                    text("Atlassian Client Secret (stored in OS Keychain)")
                        .size(12)
                        .color(p.text_subtle),
                    text_input("Client Secret", &state.oauth_client_secret)
                        .secure(true)
                        .on_input(Message::OAuthClientSecretChanged)
                        .padding([8, 10])
                        .size(13)
                        .style(theme::input_style(p)),
                ]
                .spacing(4),
            )
            .push(
                column![
                    text("Callback Port (http://127.0.0.1:<port>/callback)")
                        .size(12)
                        .color(p.text_subtle),
                    text_input("41820", &state.oauth_port)
                        .on_input(Message::OAuthPortChanged)
                        .padding([8, 10])
                        .size(13)
                        .style(theme::input_style(p)),
                ]
                .spacing(4),
            )
            .push(
                button(
                    text("Open Atlassian Developer Console ->")
                        .size(12)
                        .color(p.brand),
                )
                .padding([2, 0])
                .style(theme::btn_subtle(p))
                .on_press(Message::OpenUrl(
                    "https://developer.atlassian.com/console/myapps/".into(),
                )),
            );
    }

    col = col.push(
        button(
            text("Save & Launch Browser Login")
                .size(13)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..Font::DEFAULT
                })
                .center(),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::btn_secondary(p))
        .on_press(Message::StartOAuthLogin),
    );

    col.into()
}

fn api_token_tab<'a>(p: Palette, state: &'a LoginState) -> Element<'a, Message> {
    let mut col = column![
        column![
            text("Jira Site URL").size(12).color(p.text_subtle),
            text_input("https://your-team.atlassian.net", &state.api_site_url)
                .on_input(Message::ApiSiteUrlChanged)
                .padding([9, 10])
                .size(13)
                .style(theme::input_style(p)),
        ]
        .spacing(4),
        column![
            text("Atlassian Account Email")
                .size(12)
                .color(p.text_subtle),
            text_input("you@company.com", &state.api_email)
                .on_input(Message::ApiEmailChanged)
                .padding([9, 10])
                .size(13)
                .style(theme::input_style(p)),
        ]
        .spacing(4),
        column![
            row![
                text("API Token").size(12).color(p.text_subtle),
                space::horizontal().width(Length::Fill),
                button(
                    text(if state.show_api_token { "Hide" } else { "Show" })
                        .size(11)
                        .color(p.brand),
                )
                .padding([1, 4])
                .style(theme::btn_subtle(p))
                .on_press(Message::ToggleShowApiToken),
            ]
            .align_y(Alignment::Center),
            text_input("ATATT3xFfGF0...", &state.api_token)
                .secure(!state.show_api_token)
                .on_input(Message::ApiTokenChanged)
                .on_submit(Message::SubmitApiTokenLogin)
                .padding([9, 10])
                .size(13)
                .style(theme::input_style(p)),
        ]
        .spacing(4),
        button(
            text("Create an API token at id.atlassian.com ->")
                .size(12)
                .color(p.brand),
        )
        .padding([2, 0])
        .style(theme::btn_subtle(p))
        .on_press(Message::OpenUrl(
            "https://id.atlassian.com/manage-profile/security/api-tokens".into(),
        )),
    ]
    .spacing(12);

    let btn_label = if state.is_submitting {
        "Connecting..."
    } else {
        "Connect with API Token"
    };

    let mut submit_btn = button(
        text(btn_label)
            .size(13)
            .font(Font {
                weight: iced::font::Weight::Semibold,
                ..Font::DEFAULT
            })
            .center(),
    )
    .width(Length::Fill)
    .padding([10, 16])
    .style(theme::btn_secondary(p));

    if !state.is_submitting {
        submit_btn = submit_btn.on_press(Message::SubmitApiTokenLogin);
    }

    col = col.push(submit_btn);
    col.into()
}
