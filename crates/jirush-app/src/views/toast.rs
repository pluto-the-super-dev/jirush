use iced::widget::{button, column, container, row, space, text};
use iced::{Alignment, Element, Length};

use crate::message::Message;
use crate::state::{ToastKind, ToastNotification};
use crate::theme::{self, Palette};

pub fn view<'a>(p: Palette, toasts: &'a [ToastNotification]) -> Element<'a, Message> {
    let mut stack_col = column![].spacing(8);

    for t in toasts {
        let (bg, fg) = match t.kind {
            ToastKind::Info => (p.info_bg, p.info_fg),
            ToastKind::Success => (p.success_bg, p.success_fg),
            ToastKind::Error => (p.danger_bg, p.danger_fg),
        };

        let card = container(
            row![
                container(text(" "))
                    .width(4)
                    .height(22)
                    .style(theme::pill_container(fg, fg, 2.0)),
                text(&t.message).size(12).color(p.text_primary),
                space::horizontal().width(Length::Fill),
                button(text("✕").size(11).color(p.text_subtle))
                    .padding([2, 6])
                    .style(theme::btn_subtle(p))
                    .on_press(Message::DismissToast(t.id)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(340)
        .padding([10, 12])
        .style(theme::pill_container(bg, p.text_primary, 6.0));

        stack_col = stack_col.push(card);
    }

    container(stack_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(18)
        .align_x(iced::alignment::Horizontal::Left)
        .align_y(iced::alignment::Vertical::Bottom)
        .into()
}
