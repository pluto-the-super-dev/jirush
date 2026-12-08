use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Root Atlassian Document Format (ADF) document (v1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdfDocument {
    pub version: u32,
    #[serde(rename = "type")]
    pub doc_type: String,
    #[serde(default)]
    pub content: Vec<AdfNode>,
}

impl Default for AdfDocument {
    fn default() -> Self {
        Self {
            version: 1,
            doc_type: "doc".to_string(),
            content: Vec::new(),
        }
    }
}

/// Inline text marks supported in ADF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdfMark {
    Strong,
    Em,
    Code,
    Strike,
    Underline,
    Link { href: String },
    TextColor { color: String },
}

/// Typed AST nodes for Atlassian Document Format (ADF).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdfNode {
    Paragraph {
        content: Vec<AdfNode>,
    },
    Heading {
        level: u8,
        content: Vec<AdfNode>,
    },
    BulletList {
        items: Vec<AdfNode>,
    },
    OrderedList {
        order: u32,
        items: Vec<AdfNode>,
    },
    ListItem {
        content: Vec<AdfNode>,
    },
    CodeBlock {
        language: Option<String>,
        text: String,
    },
    Blockquote {
        content: Vec<AdfNode>,
    },
    Panel {
        panel_type: String,
        content: Vec<AdfNode>,
    },
    Rule,
    Table {
        rows: Vec<AdfNode>,
    },
    TableRow {
        cells: Vec<AdfNode>,
    },
    TableCell {
        is_header: bool,
        content: Vec<AdfNode>,
    },
    MediaPlaceholder {
        label: String,
    },
    Text {
        text: String,
        marks: Vec<AdfMark>,
    },
    Mention {
        text: String,
    },
    Status {
        text: String,
        color: String,
    },
    InlineCard {
        url: String,
    },
    HardBreak,
    Emoji {
        short_name: String,
    },
    Unknown {
        node_type: String,
        fallback_text: String,
    },
}

impl AdfDocument {
    /// Resilience-first parser from raw Jira v3 JSON into a typed `AdfDocument`.
    /// Unknown or future Jira ADF node types are never rejected.
    pub fn from_json(value: &Value) -> Self {
        if let Some(s) = value.as_str() {
            return markdown_to_adf(s);
        }

        let version = value.get("version").and_then(Value::as_u64).unwrap_or(1) as u32;
        let doc_type = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("doc")
            .to_string();
        let content = value
            .get("content")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().map(parse_node).collect())
            .unwrap_or_default();

        Self {
            version,
            doc_type,
            content,
        }
    }

    /// Serializes this `AdfDocument` to valid Jira Cloud REST API v3 ADF JSON.
    pub fn to_json(&self) -> Value {
        json!({
            "version": self.version,
            "type": self.doc_type,
            "content": self.content.iter().map(node_to_json).collect::<Vec<_>>(),
        })
    }

    /// Extracts readable plain text / markdown-like preview from this document.
    pub fn to_plain_text(&self) -> String {
        let mut out = Vec::new();
        for node in &self.content {
            let text = node_to_plain_text(node);
            if !text.trim().is_empty() {
                out.push(text);
            }
        }
        out.join("\n\n")
    }

    pub fn is_empty(&self) -> bool {
        self.content.is_empty() || self.to_plain_text().trim().is_empty()
    }
}

fn parse_children(value: &Value) -> Vec<AdfNode> {
    value
        .get("content")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().map(parse_node).collect())
        .unwrap_or_default()
}

fn parse_marks(value: &Value) -> Vec<AdfMark> {
    let Some(marks) = value.get("marks").and_then(Value::as_array) else {
        return Vec::new();
    };

    marks
        .iter()
        .filter_map(|m| {
            let kind = m.get("type").and_then(Value::as_str)?;
            match kind {
                "strong" => Some(AdfMark::Strong),
                "em" => Some(AdfMark::Em),
                "code" => Some(AdfMark::Code),
                "strike" => Some(AdfMark::Strike),
                "underline" => Some(AdfMark::Underline),
                "link" => {
                    let href = m
                        .get("attrs")
                        .and_then(|a| a.get("href"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Some(AdfMark::Link { href })
                }
                "textColor" => {
                    let color = m
                        .get("attrs")
                        .and_then(|a| a.get("color"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Some(AdfMark::TextColor { color })
                }
                _ => None,
            }
        })
        .collect()
}

fn parse_node(value: &Value) -> AdfNode {
    let node_type = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown");

    match node_type {
        "paragraph" => AdfNode::Paragraph {
            content: parse_children(value),
        },
        "heading" => {
            let level = value
                .get("attrs")
                .and_then(|a| a.get("level"))
                .and_then(Value::as_u64)
                .unwrap_or(2)
                .clamp(1, 6) as u8;
            AdfNode::Heading {
                level,
                content: parse_children(value),
            }
        }
        "bulletList" => AdfNode::BulletList {
            items: parse_children(value),
        },
        "orderedList" => {
            let order = value
                .get("attrs")
                .and_then(|a| a.get("order"))
                .and_then(Value::as_u64)
                .unwrap_or(1) as u32;
            AdfNode::OrderedList {
                order,
                items: parse_children(value),
            }
        }
        "listItem" => AdfNode::ListItem {
            content: parse_children(value),
        },
        "codeBlock" => {
            let language = value
                .get("attrs")
                .and_then(|a| a.get("language"))
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let text = collect_raw_text(value);
            AdfNode::CodeBlock { language, text }
        }
        "blockquote" => AdfNode::Blockquote {
            content: parse_children(value),
        },
        "panel" => {
            let panel_type = value
                .get("attrs")
                .and_then(|a| a.get("panelType"))
                .and_then(Value::as_str)
                .unwrap_or("info")
                .to_string();
            AdfNode::Panel {
                panel_type,
                content: parse_children(value),
            }
        }
        "rule" => AdfNode::Rule,
        "table" => AdfNode::Table {
            rows: parse_children(value),
        },
        "tableRow" => AdfNode::TableRow {
            cells: parse_children(value),
        },
        "tableHeader" => AdfNode::TableCell {
            is_header: true,
            content: parse_children(value),
        },
        "tableCell" => AdfNode::TableCell {
            is_header: false,
            content: parse_children(value),
        },
        "mediaSingle" | "mediaGroup" | "media" => {
            let label = value
                .get("attrs")
                .and_then(|a| a.get("alt").or_else(|| a.get("id")))
                .and_then(Value::as_str)
                .map(|s| format!("Attachment: {s}"))
                .unwrap_or_else(|| "Embedded Media / Attachment".to_string());
            AdfNode::MediaPlaceholder { label }
        }
        "text" => AdfNode::Text {
            text: value
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            marks: parse_marks(value),
        },
        "mention" => {
            let text = value
                .get("attrs")
                .and_then(|a| a.get("text"))
                .and_then(Value::as_str)
                .unwrap_or("@user")
                .to_string();
            AdfNode::Mention { text }
        }
        "status" => {
            let attrs = value.get("attrs");
            let text = attrs
                .and_then(|a| a.get("text"))
                .and_then(Value::as_str)
                .unwrap_or("STATUS")
                .to_string();
            let color = attrs
                .and_then(|a| a.get("color"))
                .and_then(Value::as_str)
                .unwrap_or("neutral")
                .to_string();
            AdfNode::Status { text, color }
        }
        "inlineCard" => {
            let url = value
                .get("attrs")
                .and_then(|a| a.get("url"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            AdfNode::InlineCard { url }
        }
        "hardBreak" => AdfNode::HardBreak,
        "emoji" => {
            let short_name = value
                .get("attrs")
                .and_then(|a| a.get("text").or_else(|| a.get("shortName")))
                .and_then(Value::as_str)
                .unwrap_or(":emoji:")
                .to_string();
            AdfNode::Emoji { short_name }
        }
        other => AdfNode::Unknown {
            node_type: other.to_string(),
            fallback_text: collect_raw_text(value),
        },
    }
}

fn collect_raw_text(value: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(t) = value.get("text").and_then(Value::as_str) {
        parts.push(t.to_string());
    }
    if let Some(arr) = value.get("content").and_then(Value::as_array) {
        for item in arr {
            let sub = collect_raw_text(item);
            if !sub.is_empty() {
                parts.push(sub);
            }
        }
    }
    if let Some(attrs) = value.get("attrs") {
        if let Some(url) = attrs.get("url").and_then(Value::as_str) {
            parts.push(url.to_string());
        } else if let Some(text) = attrs.get("text").and_then(Value::as_str) {
            parts.push(text.to_string());
        }
    }
    parts.join("")
}

fn node_to_plain_text(node: &AdfNode) -> String {
    match node {
        AdfNode::Paragraph { content } | AdfNode::Heading { content, .. } => {
            content.iter().map(node_to_plain_text).collect::<String>()
        }
        AdfNode::BulletList { items } => items
            .iter()
            .map(|item| format!("- {}", node_to_plain_text(item)))
            .collect::<Vec<_>>()
            .join("\n"),
        AdfNode::OrderedList { order, items } => items
            .iter()
            .enumerate()
            .map(|(i, item)| format!("{}. {}", order + i as u32, node_to_plain_text(item)))
            .collect::<Vec<_>>()
            .join("\n"),
        AdfNode::ListItem { content } => content
            .iter()
            .map(node_to_plain_text)
            .collect::<Vec<_>>()
            .join(" "),
        AdfNode::CodeBlock { language, text } => {
            let lang = language.as_deref().unwrap_or("");
            format!("```{lang}\n{text}\n```")
        }
        AdfNode::Blockquote { content } => content
            .iter()
            .map(|c| format!("> {}", node_to_plain_text(c)))
            .collect::<Vec<_>>()
            .join("\n"),
        AdfNode::Panel {
            panel_type,
            content,
        } => {
            let inner = content
                .iter()
                .map(node_to_plain_text)
                .collect::<Vec<_>>()
                .join("\n");
            format!("[{}] {}", panel_type.to_uppercase(), inner)
        }
        AdfNode::Rule => "---".to_string(),
        AdfNode::Table { rows } => rows
            .iter()
            .map(node_to_plain_text)
            .collect::<Vec<_>>()
            .join("\n"),
        AdfNode::TableRow { cells } => cells
            .iter()
            .map(node_to_plain_text)
            .collect::<Vec<_>>()
            .join(" | "),
        AdfNode::TableCell { content, .. } => content
            .iter()
            .map(node_to_plain_text)
            .collect::<Vec<_>>()
            .join(" "),
        AdfNode::MediaPlaceholder { label } => format!("[{label}]"),
        AdfNode::Text { text, .. } => text.clone(),
        AdfNode::Mention { text } => text.clone(),
        AdfNode::Status { text, .. } => format!("[{text}]"),
        AdfNode::InlineCard { url } => url.clone(),
        AdfNode::HardBreak => "\n".to_string(),
        AdfNode::Emoji { short_name } => short_name.clone(),
        AdfNode::Unknown { fallback_text, .. } => fallback_text.clone(),
    }
}

fn mark_to_json(mark: &AdfMark) -> Value {
    match mark {
        AdfMark::Strong => json!({ "type": "strong" }),
        AdfMark::Em => json!({ "type": "em" }),
        AdfMark::Code => json!({ "type": "code" }),
        AdfMark::Strike => json!({ "type": "strike" }),
        AdfMark::Underline => json!({ "type": "underline" }),
        AdfMark::Link { href } => json!({ "type": "link", "attrs": { "href": href } }),
        AdfMark::TextColor { color } => json!({ "type": "textColor", "attrs": { "color": color } }),
    }
}

fn node_to_json(node: &AdfNode) -> Value {
    match node {
        AdfNode::Paragraph { content } => json!({
            "type": "paragraph",
            "content": content.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::Heading { level, content } => json!({
            "type": "heading",
            "attrs": { "level": level },
            "content": content.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::BulletList { items } => json!({
            "type": "bulletList",
            "content": items.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::OrderedList { order, items } => json!({
            "type": "orderedList",
            "attrs": { "order": order },
            "content": items.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::ListItem { content } => json!({
            "type": "listItem",
            "content": content.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::CodeBlock { language, text } => {
            let mut obj = json!({
                "type": "codeBlock",
                "content": [{ "type": "text", "text": text }]
            });
            if let Some(lang) = language
                && !lang.is_empty()
            {
                obj["attrs"] = json!({ "language": lang });
            }
            obj
        }
        AdfNode::Blockquote { content } => json!({
            "type": "blockquote",
            "content": content.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::Panel {
            panel_type,
            content,
        } => json!({
            "type": "panel",
            "attrs": { "panelType": panel_type },
            "content": content.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::Rule => json!({ "type": "rule" }),
        AdfNode::Table { rows } => json!({
            "type": "table",
            "content": rows.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::TableRow { cells } => json!({
            "type": "tableRow",
            "content": cells.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::TableCell { is_header, content } => json!({
            "type": if *is_header { "tableHeader" } else { "tableCell" },
            "content": content.iter().map(node_to_json).collect::<Vec<_>>()
        }),
        AdfNode::MediaPlaceholder { label } => json!({
            "type": "paragraph",
            "content": [{ "type": "text", "text": format!("[{label}]") }]
        }),
        AdfNode::Text { text, marks } => {
            if marks.is_empty() {
                json!({ "type": "text", "text": text })
            } else {
                json!({
                    "type": "text",
                    "text": text,
                    "marks": marks.iter().map(mark_to_json).collect::<Vec<_>>()
                })
            }
        }
        AdfNode::Mention { text } => json!({
            "type": "mention",
            "attrs": { "id": "unknown", "text": text }
        }),
        AdfNode::Status { text, color } => json!({
            "type": "status",
            "attrs": { "text": text, "color": color }
        }),
        AdfNode::InlineCard { url } => json!({
            "type": "inlineCard",
            "attrs": { "url": url }
        }),
        AdfNode::HardBreak => json!({ "type": "hardBreak" }),
        AdfNode::Emoji { short_name } => json!({
            "type": "emoji",
            "attrs": { "shortName": short_name, "text": short_name }
        }),
        AdfNode::Unknown { fallback_text, .. } => json!({
            "type": "text",
            "text": fallback_text
        }),
    }
}

/// Converts Markdown / plain text into a valid Jira REST API v3 `AdfDocument`.
pub fn markdown_to_adf(input: &str) -> AdfDocument {
    let lines: Vec<&str> = input.lines().collect();
    let mut nodes = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block ```lang
        if let Some(rest) = trimmed.strip_prefix("```") {
            let lang = rest.trim().to_string();
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            nodes.push(AdfNode::CodeBlock {
                language: if lang.is_empty() { None } else { Some(lang) },
                text: code_lines.join("\n"),
            });
            continue;
        }

        // Horizontal rule
        if trimmed == "---" || trimmed == "***" {
            nodes.push(AdfNode::Rule);
            i += 1;
            continue;
        }

        // Headings # to ######
        let hash_count = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hash_count) && trimmed.as_bytes().get(hash_count) == Some(&b' ') {
            let text = trimmed[hash_count + 1..].trim();
            nodes.push(AdfNode::Heading {
                level: hash_count as u8,
                content: parse_inline_markdown(text),
            });
            i += 1;
            continue;
        }

        // Blockquote >
        if trimmed.starts_with("> ") {
            let mut quote_paragraphs = Vec::new();
            while i < lines.len() {
                let q = lines[i].trim();
                if let Some(body) = q.strip_prefix("> ") {
                    quote_paragraphs.push(AdfNode::Paragraph {
                        content: parse_inline_markdown(body),
                    });
                    i += 1;
                } else {
                    break;
                }
            }
            nodes.push(AdfNode::Blockquote {
                content: quote_paragraphs,
            });
            continue;
        }

        // Bullet list - or *
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            let mut items = Vec::new();
            while i < lines.len() {
                let b = lines[i].trim();
                if let Some(body) = b.strip_prefix("- ").or_else(|| b.strip_prefix("* ")) {
                    items.push(AdfNode::ListItem {
                        content: vec![AdfNode::Paragraph {
                            content: parse_inline_markdown(body),
                        }],
                    });
                    i += 1;
                } else {
                    break;
                }
            }
            nodes.push(AdfNode::BulletList { items });
            continue;
        }

        // Ordered list 1.
        if let Some(first_order) = parse_ordered_prefix(trimmed) {
            let mut items = Vec::new();
            let start_order = first_order.0;
            while i < lines.len() {
                let o = lines[i].trim();
                if let Some((_, body)) = parse_ordered_prefix(o) {
                    items.push(AdfNode::ListItem {
                        content: vec![AdfNode::Paragraph {
                            content: parse_inline_markdown(body),
                        }],
                    });
                    i += 1;
                } else {
                    break;
                }
            }
            nodes.push(AdfNode::OrderedList {
                order: start_order,
                items,
            });
            continue;
        }

        // Paragraph (collect consecutive non-special lines)
        let mut para_lines = Vec::new();
        while i < lines.len() {
            let cur = lines[i].trim();
            if cur.is_empty()
                || cur.starts_with("```")
                || cur.starts_with("> ")
                || cur.starts_with("- ")
                || cur.starts_with("* ")
                || cur == "---"
                || cur == "***"
                || parse_ordered_prefix(cur).is_some()
                || (cur.starts_with('#') && cur.contains(' '))
            {
                break;
            }
            para_lines.push(lines[i]);
            i += 1;
        }
        let joined = para_lines.join(" ");
        nodes.push(AdfNode::Paragraph {
            content: parse_inline_markdown(&joined),
        });
    }

    AdfDocument {
        version: 1,
        doc_type: "doc".to_string(),
        content: nodes,
    }
}

fn parse_ordered_prefix(s: &str) -> Option<(u32, &str)> {
    let dot_idx = s.find(". ")?;
    let num_part = &s[..dot_idx];
    if num_part.is_empty() || !num_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num = num_part.parse::<u32>().ok()?;
    Some((num, s[dot_idx + 2..].trim()))
}

/// Parses inline markdown (`**bold**`, `*italic*`, `` `code` ``, `[label](url)`) into ADF text nodes.
fn parse_inline_markdown(input: &str) -> Vec<AdfNode> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    let flush_buf = |buf: &mut String, out: &mut Vec<AdfNode>| {
        if !buf.is_empty() {
            out.push(AdfNode::Text {
                text: std::mem::take(buf),
                marks: Vec::new(),
            });
        }
    };

    while i < chars.len() {
        // Inline code `...`
        if chars[i] == '`'
            && let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '`')
        {
            flush_buf(&mut buf, &mut out);
            let code_text: String = chars[i + 1..i + 1 + end_rel].iter().collect();
            out.push(AdfNode::Text {
                text: code_text,
                marks: vec![AdfMark::Code],
            });
            i = i + 1 + end_rel + 1;
            continue;
        }

        // Bold **...**
        if i + 1 < chars.len()
            && chars[i] == '*'
            && chars[i + 1] == '*'
            && let Some(end_rel) = find_double_char(&chars[i + 2..], '*')
            && end_rel > 0
        {
            flush_buf(&mut buf, &mut out);
            let inner: String = chars[i + 2..i + 2 + end_rel].iter().collect();
            out.push(AdfNode::Text {
                text: inner,
                marks: vec![AdfMark::Strong],
            });
            i = i + 2 + end_rel + 2;
            continue;
        }

        // Italic *...*
        if chars[i] == '*'
            && let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '*')
            && end_rel > 0
        {
            flush_buf(&mut buf, &mut out);
            let inner: String = chars[i + 1..i + 1 + end_rel].iter().collect();
            out.push(AdfNode::Text {
                text: inner,
                marks: vec![AdfMark::Em],
            });
            i = i + 1 + end_rel + 1;
            continue;
        }

        // Link [label](url)
        if chars[i] == '['
            && let Some(close_bracket) = chars[i + 1..].iter().position(|&c| c == ']')
            && chars.get(i + 1 + close_bracket + 1) == Some(&'(')
            && let Some(close_paren) = chars[i + 1 + close_bracket + 2..]
                .iter()
                .position(|&c| c == ')')
        {
            flush_buf(&mut buf, &mut out);
            let label: String = chars[i + 1..i + 1 + close_bracket].iter().collect();
            let href: String = chars
                [i + 1 + close_bracket + 2..i + 1 + close_bracket + 2 + close_paren]
                .iter()
                .collect();
            out.push(AdfNode::Text {
                text: label,
                marks: vec![AdfMark::Link { href }],
            });
            i = i + 1 + close_bracket + 2 + close_paren + 1;
            continue;
        }

        buf.push(chars[i]);
        i += 1;
    }

    flush_buf(&mut buf, &mut out);

    if out.is_empty() {
        out.push(AdfNode::Text {
            text: String::new(),
            marks: Vec::new(),
        });
    }
    out
}

fn find_double_char(slice: &[char], target: char) -> Option<usize> {
    (0..slice.len().saturating_sub(1)).find(|&idx| slice[idx] == target && slice[idx + 1] == target)
}
