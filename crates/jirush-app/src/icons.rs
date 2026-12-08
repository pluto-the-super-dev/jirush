use iced::widget::{image, svg};

pub const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icon-256.png");

pub fn jirush_logo_image() -> image::Handle {
    image::Handle::from_bytes(APP_ICON_PNG)
}

const TYPE_BUG_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <rect width="16" height="16" rx="3" fill="#E5493A"/>
  <circle cx="8" cy="8" r="3.2" fill="#FFFFFF"/>
</svg>"##;

const TYPE_STORY_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <rect width="16" height="16" rx="3" fill="#63BA3C"/>
  <path d="M5 4h6v8.5L8 10.2 5 12.5V4Z" fill="#FFFFFF"/>
</svg>"##;

const TYPE_TASK_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <rect width="16" height="16" rx="3" fill="#4BADE8"/>
  <path d="M4.5 8.2 7 10.7 11.8 5.5" stroke="#FFFFFF" stroke-width="1.9" fill="none" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const TYPE_EPIC_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <rect width="16" height="16" rx="3" fill="#904EE2"/>
  <path d="M9.2 3.2 4.8 8.7h3.1l-1.1 4.1 4.4-5.5H8.1l1.1-4.1Z" fill="#FFFFFF"/>
</svg>"##;

const TYPE_SUBTASK_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <rect width="16" height="16" rx="3" fill="#4BADE8"/>
  <rect x="4" y="4" width="3.5" height="3.5" rx="0.8" fill="#FFFFFF"/>
  <rect x="8.5" y="8.5" width="3.5" height="3.5" rx="0.8" fill="#FFFFFF"/>
  <path d="M5.7 7.5v2.7h2.8" stroke="#FFFFFF" stroke-width="1.3" fill="none"/>
</svg>"##;

const PRIO_HIGHEST_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <path d="M3.5 8.5 8 4l4.5 4.5M3.5 12.5 8 8l4.5 4.5" stroke="#E5493A" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const PRIO_HIGH_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <path d="M3.5 10.5 8 5.5l4.5 5" stroke="#E5493A" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const PRIO_MEDIUM_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <path d="M3.5 6.2h9M3.5 9.8h9" stroke="#E97F33" stroke-width="2" stroke-linecap="round"/>
</svg>"##;

const PRIO_LOW_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <path d="M3.5 5.5 8 10.5l4.5-5" stroke="#2684FF" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

const PRIO_LOWEST_SVG: &[u8] = br##"<svg viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg">
  <path d="M3.5 3.5 8 8l4.5-4.5M3.5 7.5 8 12l4.5-4.5" stroke="#2684FF" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##;

pub fn issue_type_icon(name: &str) -> svg::Handle {
    match name.to_ascii_lowercase().as_str() {
        "bug" => svg::Handle::from_memory(TYPE_BUG_SVG),
        "story" => svg::Handle::from_memory(TYPE_STORY_SVG),
        "epic" => svg::Handle::from_memory(TYPE_EPIC_SVG),
        "sub-task" | "subtask" => svg::Handle::from_memory(TYPE_SUBTASK_SVG),
        _ => svg::Handle::from_memory(TYPE_TASK_SVG),
    }
}

pub fn priority_icon(name: &str) -> svg::Handle {
    match name.to_ascii_lowercase().as_str() {
        "highest" | "blocker" | "critical" => svg::Handle::from_memory(PRIO_HIGHEST_SVG),
        "high" => svg::Handle::from_memory(PRIO_HIGH_SVG),
        "low" => svg::Handle::from_memory(PRIO_LOW_SVG),
        "lowest" => svg::Handle::from_memory(PRIO_LOWEST_SVG),
        _ => svg::Handle::from_memory(PRIO_MEDIUM_SVG),
    }
}
