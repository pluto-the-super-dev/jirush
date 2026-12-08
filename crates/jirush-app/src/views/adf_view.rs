use iced::widget::{column, container, rich_text, row, rule, span, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length};
use jirush_core::adf::{AdfDocument, AdfMark, AdfNode};

use crate::message::Message;
use crate::theme::{self, Palette};

pub fn render_adf<'a>(p: Palette, doc: &'a AdfDocument) -> Element<'a, Message> {
    if doc.content.is_empty() {
        return text("No description provided.")
            .size(13)
            .color(p.text_subtlest)
            .into();
    }

    let mut col = column![].spacing(8);
    for node in &doc.content {
        col = col.push(render_block_node(p, node));
    }
    col.width(Length::Fill).into()
}

fn render_block_node<'a>(p: Palette, node: &'a AdfNode) -> Element<'a, Message> {
    match node {
        AdfNode::Paragraph { content } => render_inline_nodes(p, content, 14.0),

        AdfNode::Heading { level, content } => {
            let size = match level {
                1 => 20.0,
                2 => 17.0,
                3 => 15.0,
                _ => 14.0,
            };
            let mut spans = Vec::new();
            collect_inline_spans(p, content, &mut spans, true);
            rich_text(spans)
                .size(size)
                .on_link_click(Message::OpenUrl)
                .into()
        }

        AdfNode::BulletList { items } => {
            let mut list_col = column![].spacing(4).padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 10.0,
            });
            for item in items {
                let inner = match item {
                    AdfNode::ListItem { content } => render_list_item_content(p, content),
                    other => render_block_node(p, other),
                };
                list_col = list_col.push(
                    row![text("•").size(14).color(p.text_subtle), inner]
                        .spacing(8)
                        .align_y(Alignment::Start),
                );
            }
            list_col.into()
        }

        AdfNode::OrderedList { order, items } => {
            let mut list_col = column![].spacing(4).padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 10.0,
            });
            for (idx, item) in items.iter().enumerate() {
                let num = format!("{}.", order + idx as u32);
                let inner = match item {
                    AdfNode::ListItem { content } => render_list_item_content(p, content),
                    other => render_block_node(p, other),
                };
                list_col = list_col.push(
                    row![text(num).size(13).color(p.text_subtle), inner]
                        .spacing(8)
                        .align_y(Alignment::Start),
                );
            }
            list_col.into()
        }

        AdfNode::ListItem { content } => render_list_item_content(p, content),

        AdfNode::CodeBlock {
            language,
            text: code,
        } => {
            let mut code_col = column![].spacing(4);
            if let Some(lang) = language
                && !lang.is_empty()
            {
                code_col = code_col.push(
                    text(lang.to_ascii_uppercase())
                        .size(10)
                        .color(p.text_subtlest),
                );
            }
            code_col = code_col.push(
                text(code)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(p.text_primary),
            );
            container(code_col)
                .width(Length::Fill)
                .padding(10)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.bg_code)),
                    border: Border {
                        color: p.border_subtle,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                })
                .into()
        }

        AdfNode::Blockquote { content } => {
            let mut inner = column![].spacing(6);
            for child in content {
                inner = inner.push(render_block_node(p, child));
            }
            row![
                container(text(" ")).width(3).style(theme::pill_container(
                    p.border_strong,
                    p.border_strong,
                    2.0
                )),
                container(inner).padding([2, 10]).width(Length::Fill),
            ]
            .spacing(6)
            .into()
        }

        AdfNode::Panel {
            panel_type,
            content,
        } => {
            let (bg, fg) = match panel_type.as_str() {
                "warning" => (p.warn_bg, p.warn_fg),
                "error" => (p.danger_bg, p.danger_fg),
                "success" => (p.success_bg, p.success_fg),
                _ => (p.info_bg, p.info_fg),
            };
            let mut inner = column![
                text(panel_type.to_ascii_uppercase())
                    .size(10)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..Font::DEFAULT
                    })
                    .color(fg),
            ]
            .spacing(4);
            for child in content {
                inner = inner.push(render_block_node(p, child));
            }
            container(inner)
                .width(Length::Fill)
                .padding(10)
                .style(theme::pill_container(bg, p.text_primary, 4.0))
                .into()
        }

        AdfNode::Rule => rule::horizontal(1).into(),

        AdfNode::Table { rows } => {
            let mut tbl = column![];
            for row_node in rows {
                if let AdfNode::TableRow { cells } = row_node {
                    let mut r = row![].width(Length::Fill);
                    for cell in cells {
                        if let AdfNode::TableCell { is_header, content } = cell {
                            let mut cell_col = column![].spacing(2);
                            for c in content {
                                cell_col = cell_col.push(render_block_node(p, c));
                            }
                            let bg = if *is_header { p.bg_sunken } else { p.bg_card };
                            r = r.push(container(cell_col).width(Length::Fill).padding(6).style(
                                move |_| container::Style {
                                    background: Some(Background::Color(bg)),
                                    border: Border {
                                        color: p.border_subtle,
                                        width: 1.0,
                                        radius: 0.0.into(),
                                    },
                                    ..Default::default()
                                },
                            ));
                        }
                    }
                    tbl = tbl.push(r);
                }
            }
            tbl.into()
        }

        AdfNode::MediaPlaceholder { label } => {
            container(text(format!("📎 {label}")).size(12).color(p.text_subtle))
                .padding([6, 10])
                .style(theme::bordered_panel(p, 4.0))
                .into()
        }

        AdfNode::Unknown {
            node_type,
            fallback_text,
        } => {
            if fallback_text.is_empty() {
                text(format!("[{node_type}]"))
                    .size(12)
                    .color(p.text_subtlest)
                    .into()
            } else {
                text(fallback_text).size(13).color(p.text_subtle).into()
            }
        }

        inline => render_inline_nodes(p, std::slice::from_ref(inline), 14.0),
    }
}

fn render_list_item_content<'a>(p: Palette, content: &'a [AdfNode]) -> Element<'a, Message> {
    let mut col = column![].spacing(4).width(Length::Fill);
    for child in content {
        col = col.push(render_block_node(p, child));
    }
    col.into()
}

fn render_inline_nodes<'a>(p: Palette, nodes: &'a [AdfNode], size: f32) -> Element<'a, Message> {
    let mut spans = Vec::new();
    collect_inline_spans(p, nodes, &mut spans, false);
    if spans.is_empty() {
        return text("").size(size).into();
    }
    rich_text(spans)
        .size(size)
        .on_link_click(Message::OpenUrl)
        .into()
}

fn collect_inline_spans<'a>(
    p: Palette,
    nodes: &'a [AdfNode],
    out: &mut Vec<iced::widget::text::Span<'a, String, Font>>,
    force_bold: bool,
) {
    for node in nodes {
        match node {
            AdfNode::Text { text: txt, marks } => {
                let mut is_bold = force_bold;
                let mut is_italic = false;
                let mut is_code = false;
                let mut is_strike = false;
                let mut is_underline = false;
                let mut link_href: Option<String> = None;

                for m in marks {
                    match m {
                        AdfMark::Strong => is_bold = true,
                        AdfMark::Em => is_italic = true,
                        AdfMark::Code => is_code = true,
                        AdfMark::Strike => is_strike = true,
                        AdfMark::Underline => is_underline = true,
                        AdfMark::Link { href } => link_href = Some(href.clone()),
                        AdfMark::TextColor { .. } => {}
                    }
                }

                let mut font = if is_code {
                    Font::MONOSPACE
                } else {
                    Font::DEFAULT
                };
                if is_bold {
                    font.weight = iced::font::Weight::Bold;
                }
                if is_italic {
                    font.style = iced::font::Style::Italic;
                }

                let mut s = span(txt.as_str()).font(font);
                if is_code {
                    s = s.background(p.bg_code).color(p.text_primary);
                } else if link_href.is_some() {
                    s = s.color(p.brand).underline(true);
                } else {
                    s = s.color(p.text_primary);
                }
                if is_strike {
                    s = s.strikethrough(true);
                }
                if is_underline {
                    s = s.underline(true);
                }
                if let Some(href) = link_href {
                    s = s.link(href);
                }
                out.push(s);
            }
            AdfNode::Mention { text: m } => {
                out.push(
                    span(m.as_str())
                        .color(p.brand)
                        .background(p.info_bg)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..Font::DEFAULT
                        }),
                );
            }
            AdfNode::Status { text: st, .. } => {
                out.push(
                    span(format!(" [{}] ", st.to_ascii_uppercase()))
                        .color(p.status_prog_fg)
                        .background(p.status_prog_bg)
                        .font(Font {
                            weight: iced::font::Weight::Bold,
                            ..Font::DEFAULT
                        }),
                );
            }
            AdfNode::InlineCard { url } => {
                out.push(
                    span(url.as_str())
                        .color(p.brand)
                        .underline(true)
                        .link(url.clone()),
                );
            }
            AdfNode::HardBreak => out.push(span("\n")),
            AdfNode::Emoji { short_name } => out.push(span(short_name.as_str())),
            AdfNode::Unknown { fallback_text, .. } => out.push(span(fallback_text.as_str())),
            _ => {}
        }
    }
}

#[allow(dead_code)]
fn _unused_color_ref(_: Color) {}
