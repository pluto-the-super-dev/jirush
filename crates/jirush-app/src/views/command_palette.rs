use iced::widget::{button, column, container, row, rule, scrollable, space, text, text_input};
use iced::{Alignment, Element, Font, Length};

use crate::message::Message;
use crate::state::{CommandPaletteState, WorkspaceState};
use crate::theme::{self, Palette};

pub fn view<'a>(
    p: Palette,
    ws: &'a WorkspaceState,
    cp: &'a CommandPaletteState,
) -> Element<'a, Message> {
    let items = ws.build_palette_items(&cp.query);

    let search = text_input(
        "Type an issue key, summary, project, or command...",
        &cp.query,
    )
    .on_input(Message::CommandPaletteQueryChanged)
    .on_submit(Message::ExecuteCommandPaletteIndex(cp.selected_index))
    .padding([10, 14])
    .size(14)
    .width(Length::Fill)
    .style(theme::input_style(p));

    let mut list_col = column![].spacing(2);
    if items.is_empty() {
        list_col = list_col.push(
            container(
                text("No matching commands, projects, or issues.")
                    .size(13)
                    .color(p.text_subtlest),
            )
            .padding(16),
        );
    } else {
        for (idx, item) in items.into_iter().enumerate() {
            let selected = idx == cp.selected_index;
            let row_btn = button(
                row![
                    container(
                        text(item.badge)
                            .size(10)
                            .font(Font {
                                weight: iced::font::Weight::Bold,
                                ..Font::DEFAULT
                            })
                            .color(if selected { p.brand } else { p.text_subtle }),
                    )
                    .padding([2, 6])
                    .style(theme::pill_container(
                        if selected { p.info_bg } else { p.bg_sunken },
                        if selected { p.brand } else { p.text_subtle },
                        3.0,
                    )),
                    column![
                        text(item.title).size(13).color(p.text_primary),
                        text(item.subtitle).size(11).color(p.text_subtlest),
                    ]
                    .spacing(1),
                    space::horizontal().width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::btn_nav_item(p, selected))
            .on_press(Message::ExecuteCommandPaletteIndex(idx));

            list_col = list_col.push(row_btn);
        }
    }

    let palette_card = container(
        column![
            search,
            rule::horizontal(1),
            scrollable(list_col)
                .width(Length::Fill)
                .height(340)
                .style(theme::slim_scrollable(p)),
            rule::horizontal(1),
            row![
                text("↑↓ Navigate   •   Enter Select   •   Esc Close")
                    .size(11)
                    .color(p.text_subtlest),
                space::horizontal().width(Length::Fill),
                button(text("Close").size(11).color(p.text_subtle))
                    .padding([2, 6])
                    .style(theme::btn_subtle(p))
                    .on_press(Message::CloseCommandPalette),
            ]
            .padding([4, 8])
            .align_y(Alignment::Center),
        ]
        .spacing(6),
    )
    .width(620)
    .padding(12)
    .style(theme::elevated_card(p));

    iced::widget::mouse_area(
        container(iced::widget::opaque(palette_card))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([72, 20])
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .style(theme::modal_backdrop(p)),
    )
    .on_press(Message::CloseCommandPalette)
    .into()
}
