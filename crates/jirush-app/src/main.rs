mod icons;
mod message;
mod state;
mod theme;
mod views;

use iced::{Size, window};
use jirush_core::auth::deeplink::{register_protocol_handler, try_forward_deeplink_arg};
use jirush_core::config::AppConfig;
use state::AppState;

pub fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let port = AppConfig::load_default()
        .map(|c| c.oauth_port)
        .unwrap_or(41820);
    if try_forward_deeplink_arg(port) {
        return Ok(());
    }
    register_protocol_handler();

    iced::application(AppState::new, AppState::update, views::view)
        .title(AppState::title)
        .theme(AppState::theme)
        .subscription(AppState::subscription)
        .window(window::Settings {
            size: Size::new(1360.0, 860.0),
            min_size: Some(Size::new(980.0, 640.0)),
            icon: window::icon::from_file_data(icons::APP_ICON_PNG, None).ok(),
            ..window::Settings::default()
        })
        .centered()
        .run()
}
