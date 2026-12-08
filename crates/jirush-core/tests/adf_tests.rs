use jirush_core::adf::{AdfDocument, AdfMark, AdfNode, markdown_to_adf};
use serde_json::json;

#[test]
fn parses_rich_adf_and_unknown_nodes_resiliently() {
    let raw = json!({
        "version": 1,
        "type": "doc",
        "content": [
            {
                "type": "heading",
                "attrs": { "level": 2 },
                "content": [{ "type": "text", "text": "Overview" }]
            },
            {
                "type": "paragraph",
                "content": [
                    { "type": "text", "text": "Hello " },
                    { "type": "text", "text": "Jira", "marks": [{ "type": "strong" }, { "type": "link", "attrs": { "href": "https://atlassian.com" } }] },
                    { "type": "mention", "attrs": { "id": "u1", "text": "@Adit" } },
                    { "type": "status", "attrs": { "text": "READY", "color": "green" } }
                ]
            },
            {
                "type": "panel",
                "attrs": { "panelType": "info" },
                "content": [
                    { "type": "paragraph", "content": [{ "type": "text", "text": "Important note" }] }
                ]
            },
            {
                "type": "codeBlock",
                "attrs": { "language": "rust" },
                "content": [{ "type": "text", "text": "fn main() {}" }]
            },
            {
                "type": "futureExperimentalWidget",
                "content": [{ "type": "text", "text": "Fallback works" }]
            }
        ]
    });

    let doc = AdfDocument::from_json(&raw);
    assert_eq!(doc.version, 1);
    assert_eq!(doc.content.len(), 5);

    match &doc.content[1] {
        AdfNode::Paragraph { content } => {
            assert_eq!(content.len(), 4);
            match &content[1] {
                AdfNode::Text { text, marks } => {
                    assert_eq!(text, "Jira");
                    assert!(marks.contains(&AdfMark::Strong));
                    assert!(marks.contains(&AdfMark::Link {
                        href: "https://atlassian.com".to_string()
                    }));
                }
                other => panic!("unexpected node: {other:?}"),
            }
        }
        other => panic!("unexpected node: {other:?}"),
    }

    match &doc.content[4] {
        AdfNode::Unknown {
            node_type,
            fallback_text,
        } => {
            assert_eq!(node_type, "futureExperimentalWidget");
            assert_eq!(fallback_text, "Fallback works");
        }
        other => panic!("expected Unknown node, got {other:?}"),
    }

    let plain = doc.to_plain_text();
    assert!(plain.contains("Overview"));
    assert!(plain.contains("fn main() {}"));
    assert!(plain.contains("Fallback works"));
}

#[test]
fn markdown_to_adf_roundtrip() {
    let md = "# Title\n\nSome **bold**, *italic*, `code`, and [link](https://example.com).\n\n- Item A\n- Item B\n\n1. First\n2. Second\n\n```rust\nlet x = 42;\n```\n\n> Quoted line";
    let adf = markdown_to_adf(md);
    let json_val = adf.to_json();
    let reparsed = AdfDocument::from_json(&json_val);

    assert_eq!(reparsed.version, 1);
    assert_eq!(reparsed.doc_type, "doc");
    assert_eq!(reparsed.content.len(), 6);
    let text = reparsed.to_plain_text();
    assert!(text.contains("Title"));
    assert!(text.contains("Item A"));
    assert!(text.contains("let x = 42;"));
    assert!(text.contains("Quoted line"));
}
