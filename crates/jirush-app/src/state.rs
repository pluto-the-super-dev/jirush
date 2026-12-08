use std::sync::Arc;
use std::time::Duration;

use iced::keyboard::{self, Key, key};
use iced::widget::text_editor;
use iced::{Subscription, Task, Theme, clipboard};
use jirush_core::adf::{AdfDocument, markdown_to_adf};
use jirush_core::api::JiraClient;
use jirush_core::auth::AuthManager;
use jirush_core::auth::keyring_store::{
    ApiTokenSecret, CredentialStore, OAuthTokens, OsKeyringStore, SecretBundle,
    load_oauth_app_secret, save_oauth_app_secret,
};
use jirush_core::auth::oauth::{OAuthConfig, run_broker_login, run_oauth_login};
use jirush_core::cache::LocalCache;
use jirush_core::config::{AppConfig, ThemePreference, resolve_oauth_client_secret};
use jirush_core::models::{
    AccountProfile, AuthKind, Board, BoardConfig, Comment, CreateIssueRequest, Issue, IssueType,
    JiraSite, JiraUser, Priority, Project, Sprint, StatusCategory, Transition, UpdateIssueRequest,
};
use jirush_core::reqwest;
use tokio::sync::watch;
use uuid::Uuid;

use crate::message::{Message, err_msg};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginTab {
    OAuth2,
    ApiToken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickFilter {
    Project,
    ForYou,
    Recent,
    AllOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceView {
    Board,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct ToastNotification {
    pub id: u64,
    pub kind: ToastKind,
    pub message: String,
    pub ticks_left: u8,
}

#[derive(Debug, Clone)]
pub struct PendingOAuthSitePicker {
    pub tokens: OAuthTokens,
    pub sites: Vec<JiraSite>,
    pub user: JiraUser,
    pub selected_index: usize,
}

#[derive(Debug, Clone)]
pub struct LoginState {
    pub tab: LoginTab,
    pub auth_broker_url: String,
    pub oauth_client_id: String,
    pub oauth_client_secret: String,
    pub oauth_port: String,
    pub show_more_options: bool,
    pub show_oauth_advanced: bool,
    pub is_waiting_oauth: bool,
    pub pending_site_picker: Option<PendingOAuthSitePicker>,

    pub api_site_url: String,
    pub api_email: String,
    pub api_token: String,
    pub show_api_token: bool,
    pub is_submitting: bool,
    pub error: Option<String>,
}

impl LoginState {
    pub fn from_config(cfg: &AppConfig, store: &dyn CredentialStore) -> Self {
        let mut client_secret = resolve_oauth_client_secret();
        if client_secret.is_empty()
            && let Some(saved) = load_oauth_app_secret(store)
        {
            client_secret = saved;
        }
        Self {
            tab: LoginTab::OAuth2,
            auth_broker_url: cfg.auth_broker_url.clone(),
            oauth_client_id: cfg.oauth_client_id.clone(),
            oauth_client_secret: client_secret,
            oauth_port: cfg.oauth_port.to_string(),
            show_more_options: false,
            show_oauth_advanced: false,
            is_waiting_oauth: false,
            pending_site_picker: None,
            api_site_url: String::new(),
            api_email: String::new(),
            api_token: String::new(),
            show_api_token: false,
            is_submitting: false,
            error: None,
        }
    }

    pub fn is_magic_login_ready(&self) -> bool {
        !self.auth_broker_url.trim().is_empty()
            || (!self.oauth_client_id.trim().is_empty()
                && !self.oauth_client_secret.trim().is_empty())
    }
}

#[derive(Debug)]
pub struct IssueDetailState {
    pub key: String,
    pub issue: Issue,
    pub transitions: Vec<Transition>,
    pub comments: Vec<Comment>,
    pub summary_draft: String,
    pub editing_description: bool,
    pub description_editor: text_editor::Content,
    pub comment_editor: text_editor::Content,
    pub assignee_query: String,
    pub assignable_users: Vec<JiraUser>,
    pub new_label_input: String,
    pub is_loading: bool,
    pub is_saving: bool,
}

impl IssueDetailState {
    pub fn from_issue(issue: Issue) -> Self {
        let desc_text = issue
            .description
            .as_ref()
            .map(AdfDocument::to_plain_text)
            .unwrap_or_default();
        Self {
            key: issue.key.clone(),
            summary_draft: issue.summary.clone(),
            issue,
            transitions: Vec::new(),
            comments: Vec::new(),
            editing_description: false,
            description_editor: text_editor::Content::with_text(&desc_text),
            comment_editor: text_editor::Content::new(),
            assignee_query: String::new(),
            assignable_users: Vec::new(),
            new_label_input: String::new(),
            is_loading: true,
            is_saving: false,
        }
    }
}

#[derive(Debug)]
pub struct CreateIssueModalState {
    pub project_key: String,
    pub issue_types: Vec<IssueType>,
    pub selected_issue_type_id: Option<String>,
    pub summary: String,
    pub description_editor: text_editor::Content,
    pub selected_priority_id: Option<String>,
    pub assignee_query: String,
    pub assignable_users: Vec<JiraUser>,
    pub selected_assignee_id: Option<String>,
    pub is_submitting: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum PaletteAction {
    OpenIssue(String),
    SelectProject(String),
    CreateIssue,
    SwitchToBoard,
    SwitchToList,
    Refresh,
    ToggleTheme,
    SignOut,
}

#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub action: PaletteAction,
}

#[derive(Debug, Clone)]
pub struct CommandPaletteState {
    pub query: String,
    pub selected_index: usize,
}

pub struct WorkspaceState {
    pub profile: AccountProfile,
    pub client: JiraClient,
    pub sidebar_open: bool,
    pub account_menu_open: bool,
    pub quick_filter: QuickFilter,
    pub view: WorkspaceView,

    pub projects: Vec<Project>,
    pub project_filter: String,
    pub selected_project_key: Option<String>,

    pub boards: Vec<Board>,
    pub selected_board_id: Option<u64>,
    pub board_config: Option<BoardConfig>,
    pub active_sprint: Option<Sprint>,
    pub board_issues: Vec<Issue>,
    pub board_search: String,
    pub only_my_issues: bool,
    pub board_priority_filter: String,

    pub priorities: Vec<Priority>,
    pub jql_input: String,
    pub list_issues: Vec<Issue>,
    pub next_page_token: Option<String>,
    pub is_last_page: bool,

    pub is_syncing: bool,
    pub detail: Option<IssueDetailState>,
    pub create_modal: Option<CreateIssueModalState>,
    pub command_palette: Option<CommandPaletteState>,
}

impl WorkspaceState {
    pub fn cache_namespace(&self) -> String {
        let site_key = self
            .profile
            .active_site()
            .map(JiraSite::cache_key)
            .unwrap_or_else(|| "default".into());
        format!("{}:{site_key}", self.profile.id)
    }

    pub fn active_project(&self) -> Option<&Project> {
        let key = self.selected_project_key.as_deref()?;
        self.projects.iter().find(|p| p.key == key)
    }

    pub fn active_board(&self) -> Option<&Board> {
        let id = self.selected_board_id?;
        self.boards.iter().find(|b| b.id == id)
    }

    pub fn filtered_board_issues(&self) -> Vec<&Issue> {
        let q = self.board_search.trim().to_ascii_lowercase();
        let my_acc_id = self.profile.account_id.as_deref();
        let prio_filter = self.board_priority_filter.as_str();

        self.board_issues
            .iter()
            .filter(|issue| {
                if !q.is_empty()
                    && !issue.key.to_ascii_lowercase().contains(&q)
                    && !issue.summary.to_ascii_lowercase().contains(&q)
                {
                    return false;
                }
                if self.only_my_issues {
                    let is_mine = issue
                        .assignee
                        .as_ref()
                        .zip(my_acc_id)
                        .is_some_and(|(a, id)| a.account_id == id);
                    if !is_mine {
                        return false;
                    }
                }
                if prio_filter != "All" {
                    let matches_prio = issue
                        .priority
                        .as_ref()
                        .is_some_and(|p| p.name.eq_ignore_ascii_case(prio_filter));
                    if !matches_prio {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    pub fn build_palette_items(&self, query: &str) -> Vec<PaletteItem> {
        let q = query.trim().to_ascii_lowercase();
        let mut items = Vec::new();

        // Actions
        let actions = [
            (
                "Create new issue",
                "Open issue creation dialog (C)",
                "ACTION",
                PaletteAction::CreateIssue,
            ),
            (
                "Switch to Board view",
                "Kanban / Sprint columns",
                "VIEW",
                PaletteAction::SwitchToBoard,
            ),
            (
                "Switch to List / JQL view",
                "Search and filter issues with JQL",
                "VIEW",
                PaletteAction::SwitchToList,
            ),
            (
                "Refresh workspace data",
                "Re-sync projects, boards, and issues (Ctrl+R)",
                "ACTION",
                PaletteAction::Refresh,
            ),
            (
                "Toggle Light / Dark theme",
                "Switch Atlassian Design System palette",
                "PREF",
                PaletteAction::ToggleTheme,
            ),
            (
                "Sign out",
                "Disconnect current Atlassian account",
                "AUTH",
                PaletteAction::SignOut,
            ),
        ];

        for (title, sub, badge, action) in actions {
            if q.is_empty()
                || title.to_ascii_lowercase().contains(&q)
                || sub.to_ascii_lowercase().contains(&q)
            {
                items.push(PaletteItem {
                    title: title.into(),
                    subtitle: sub.into(),
                    badge: badge.into(),
                    action,
                });
            }
        }

        // Projects
        for proj in &self.projects {
            if q.is_empty()
                || proj.key.to_ascii_lowercase().contains(&q)
                || proj.name.to_ascii_lowercase().contains(&q)
            {
                items.push(PaletteItem {
                    title: format!("{} ({})", proj.name, proj.key),
                    subtitle: format!("Switch to project {}", proj.key),
                    badge: "PROJECT".into(),
                    action: PaletteAction::SelectProject(proj.key.clone()),
                });
            }
        }

        // Issues (combine board_issues & list_issues without duplicates)
        let mut seen = std::collections::HashSet::new();
        for issue in self.board_issues.iter().chain(self.list_issues.iter()) {
            if !seen.insert(issue.key.clone()) {
                continue;
            }
            if q.is_empty()
                || issue.key.to_ascii_lowercase().contains(&q)
                || issue.summary.to_ascii_lowercase().contains(&q)
            {
                items.push(PaletteItem {
                    title: format!("{}  {}", issue.key, issue.summary),
                    subtitle: format!(
                        "{} • {}",
                        issue.status.name,
                        issue
                            .assignee
                            .as_ref()
                            .map(|a| a.display_name.as_str())
                            .unwrap_or("Unassigned")
                    ),
                    badge: issue.issue_type.name.to_ascii_uppercase(),
                    action: PaletteAction::OpenIssue(issue.key.clone()),
                });
            }
            if items.len() >= 25 {
                break;
            }
        }

        items
    }
}

pub enum Screen {
    Booting,
    Login(Box<LoginState>),
    Workspace(Box<WorkspaceState>),
}

pub struct AppState {
    pub config: AppConfig,
    pub store: Arc<dyn CredentialStore>,
    pub cache: Option<LocalCache>,
    pub http: reqwest::Client,
    pub screen: Screen,
    pub toasts: Vec<ToastNotification>,
    next_toast_id: u64,
    oauth_cancel_tx: Option<watch::Sender<bool>>,
}

impl AppState {
    pub fn new() -> (Self, Task<Message>) {
        let config = AppConfig::load_default().unwrap_or_default();
        let store: Arc<dyn CredentialStore> = Arc::new(OsKeyringStore::new());
        let cache = LocalCache::open_default().ok();
        let http = reqwest::Client::builder()
            .user_agent("Jirush/0.1.0 (Rust Native Desktop Client)")
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let state = Self {
            config: config.clone(),
            store: store.clone(),
            cache,
            http,
            screen: Screen::Booting,
            toasts: Vec::new(),
            next_toast_id: 1,
            oauth_cancel_tx: None,
        };

        let boot_task = Task::perform(
            async move {
                if let Some(acc) = config.active_account() {
                    match store.get_secret(&acc.id) {
                        Ok(Some(_)) => Ok(Some(acc.clone())),
                        Ok(None) => Ok(None),
                        Err(e) => Err(err_msg(e)),
                    }
                } else {
                    Ok(None)
                }
            },
            Message::BootFinished,
        );

        (state, boot_task)
    }

    pub fn title(&self) -> String {
        match &self.screen {
            Screen::Workspace(ws) => {
                if let Some(proj) = ws.active_project() {
                    format!("{} ({}) — Jirush", proj.name, proj.key)
                } else {
                    "Jirush — Jira Desktop".into()
                }
            }
            _ => "Jirush — Atlassian Jira Client".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        theme::iced_theme(self.config.theme)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let kb = keyboard::listen().map(Message::KeyboardEvent);
        if self.toasts.is_empty() {
            kb
        } else {
            Subscription::batch([
                kb,
                iced::time::every(Duration::from_secs(1)).map(|_| Message::TickToast),
            ])
        }
    }

    fn push_toast(&mut self, kind: ToastKind, message: impl Into<String>) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastNotification {
            id,
            kind,
            message: message.into(),
            ticks_left: 5,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    fn make_client_for(&self, profile: &AccountProfile) -> Option<JiraClient> {
        let site = profile.active_site()?.clone();
        let auth = Arc::new(AuthManager::new(
            profile.id.clone(),
            profile.auth_kind,
            self.store.clone(),
            self.http.clone(),
        ));
        Some(JiraClient::new(self.http.clone(), auth, site))
    }

    fn enter_workspace(&mut self, profile: AccountProfile) -> Task<Message> {
        let Some(client) = self.make_client_for(&profile) else {
            self.screen = Screen::Login(Box::new(LoginState::from_config(
                &self.config,
                self.store.as_ref(),
            )));
            self.push_toast(ToastKind::Error, "No Jira site attached to this account.");
            return Task::none();
        };

        let mut ws = WorkspaceState {
            profile: profile.clone(),
            client: client.clone(),
            sidebar_open: true,
            account_menu_open: false,
            quick_filter: QuickFilter::Project,
            view: WorkspaceView::Board,
            projects: Vec::new(),
            project_filter: String::new(),
            selected_project_key: self.config.last_project_key.clone(),
            boards: Vec::new(),
            selected_board_id: None,
            board_config: None,
            active_sprint: None,
            board_issues: Vec::new(),
            board_search: String::new(),
            only_my_issues: false,
            board_priority_filter: "All".into(),
            priorities: Vec::new(),
            jql_input: "ORDER BY updated DESC".into(),
            list_issues: Vec::new(),
            next_page_token: None,
            is_last_page: true,
            is_syncing: true,
            detail: None,
            create_modal: None,
            command_palette: None,
        };

        // Stale-while-revalidate: hydrate from redb immediately if available!
        let ns = ws.cache_namespace();
        if let Some(cache) = &self.cache
            && let Ok(Some(cached_projects)) = cache.load_projects(&ns)
            && !cached_projects.is_empty()
        {
            ws.projects = cached_projects;
            if ws.selected_project_key.is_none() {
                ws.selected_project_key = ws.projects.first().map(|p| p.key.clone());
            }
            if let Some(pkey) = &ws.selected_project_key
                && let Ok(Some(cached_boards)) = cache.load_boards(&ns, pkey)
            {
                ws.boards = cached_boards;
                ws.selected_board_id = ws.boards.first().map(|b| b.id);
                if let Some(bid) = ws.selected_board_id {
                    if let Ok(Some(cfg)) = cache.load_board_config(&ns, bid) {
                        ws.board_config = Some(cfg);
                    }
                    if let Ok(Some(issues)) = cache.load_query_issues(&ns, &format!("board:{bid}"))
                    {
                        ws.board_issues = issues;
                    }
                } else if let Ok(Some(issues)) =
                    cache.load_query_issues(&ns, &format!("proj:{pkey}"))
                {
                    ws.board_issues = issues;
                }
            }
        }

        self.screen = Screen::Workspace(Box::new(ws));

        let c1 = client.clone();
        let c2 = client;
        Task::batch([
            Task::perform(
                async move { c1.list_projects().await.map_err(err_msg) },
                Message::ProjectsLoaded,
            ),
            Task::perform(
                async move { c2.list_priorities().await.map_err(err_msg) },
                Message::PrioritiesLoaded,
            ),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::BootFinished(res) => match res {
                Ok(Some(profile)) => self.enter_workspace(profile),
                Ok(None) => {
                    self.screen = Screen::Login(Box::new(LoginState::from_config(
                        &self.config,
                        self.store.as_ref(),
                    )));
                    Task::none()
                }
                Err(e) => {
                    let mut login = LoginState::from_config(&self.config, self.store.as_ref());
                    login.error = Some(e);
                    self.screen = Screen::Login(Box::new(login));
                    Task::none()
                }
            },

            Message::SwitchLoginTab(tab) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.tab = tab;
                    login.show_more_options = true;
                    login.error = None;
                }
                Task::none()
            }
            Message::AuthBrokerUrlChanged(v) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.auth_broker_url = v;
                }
                Task::none()
            }
            Message::OAuthClientIdChanged(v) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.oauth_client_id = v;
                }
                Task::none()
            }
            Message::OAuthClientSecretChanged(v) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.oauth_client_secret = v;
                }
                Task::none()
            }
            Message::OAuthPortChanged(v) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.oauth_port = v;
                }
                Task::none()
            }
            Message::ToggleMoreLoginOptions => {
                if let Screen::Login(login) = &mut self.screen {
                    login.show_more_options = !login.show_more_options;
                }
                Task::none()
            }
            Message::ToggleOAuthAdvanced => {
                if let Screen::Login(login) = &mut self.screen {
                    login.show_oauth_advanced = !login.show_oauth_advanced;
                }
                Task::none()
            }
            Message::StartOAuthLogin => {
                let Screen::Login(login) = &mut self.screen else {
                    return Task::none();
                };
                let broker = login.auth_broker_url.trim().to_string();
                let cid = login.oauth_client_id.trim().to_string();
                let csec = login.oauth_client_secret.trim().to_string();
                let port = login.oauth_port.trim().parse::<u16>().unwrap_or(41820);

                if broker.is_empty() && (cid.is_empty() || csec.is_empty()) {
                    login.show_more_options = true;
                    login.show_oauth_advanced = true;
                    login.error = Some(
                        "Browser login needs an Auth Broker URL OR a one-time Atlassian OAuth Client ID + Secret (or use API Token below)."
                            .into(),
                    );
                    return Task::none();
                }

                login.is_waiting_oauth = true;
                login.error = None;
                self.config.auth_broker_url = broker.clone();
                self.config.oauth_client_id = cid.clone();
                self.config.oauth_port = port;
                let _ = self.config.save_default();
                if !csec.is_empty() {
                    let _ = save_oauth_app_secret(self.store.as_ref(), &csec);
                }

                let (tx, rx) = watch::channel(false);
                self.oauth_cancel_tx = Some(tx);
                let http = self.http.clone();

                Task::perform(
                    async move {
                        let (tokens, sites) = if !broker.is_empty() {
                            run_broker_login(&http, &broker, port, rx)
                                .await
                                .map_err(err_msg)?
                        } else {
                            let cfg = OAuthConfig::new(cid, csec, port);
                            run_oauth_login(&http, &cfg, rx).await.map_err(err_msg)?
                        };

                        if sites.is_empty() {
                            return Err(
                                "No accessible Jira Cloud sites found for this Atlassian account."
                                    .into(),
                            );
                        }
                        let temp_store =
                            Arc::new(jirush_core::auth::keyring_store::InMemoryStore::new());
                        let _ = temp_store.set_secret("tmp", &SecretBundle::OAuth(tokens.clone()));
                        let auth = Arc::new(AuthManager::new(
                            "tmp",
                            AuthKind::OAuth2,
                            temp_store,
                            http.clone(),
                        ));
                        let client = JiraClient::new(http, auth, sites[0].clone());
                        let user = client.get_myself().await.map_err(err_msg)?;
                        Ok((tokens, sites, user))
                    },
                    Message::OAuthCompleted,
                )
            }
            Message::CancelOAuthLogin => {
                if let Some(tx) = self.oauth_cancel_tx.take() {
                    let _ = tx.send(true);
                }
                if let Screen::Login(login) = &mut self.screen {
                    login.is_waiting_oauth = false;
                }
                Task::none()
            }
            Message::OAuthCompleted(res) => {
                self.oauth_cancel_tx = None;
                let focus_task = iced::window::oldest()
                    .then(|id| id.map(iced::window::gain_focus).unwrap_or_else(Task::none));

                match res {
                    Ok((tokens, sites, user)) => {
                        if sites.len() == 1 {
                            let ws_task = self.finalize_oauth_account(tokens, sites, 0, user);
                            return Task::batch([ws_task, focus_task]);
                        }
                        if let Screen::Login(login) = &mut self.screen {
                            login.is_waiting_oauth = false;
                            login.pending_site_picker = Some(PendingOAuthSitePicker {
                                tokens,
                                sites,
                                user,
                                selected_index: 0,
                            });
                        }
                        focus_task
                    }
                    Err(e) => {
                        if let Screen::Login(login) = &mut self.screen {
                            login.is_waiting_oauth = false;
                            login.error = Some(e);
                        }
                        focus_task
                    }
                }
            }
            Message::SelectPendingOAuthSite(idx) => {
                if let Screen::Login(login) = &mut self.screen
                    && let Some(picker) = &mut login.pending_site_picker
                {
                    picker.selected_index = idx;
                }
                Task::none()
            }
            Message::ConfirmPendingOAuthSite => {
                let picker = if let Screen::Login(login) = &mut self.screen {
                    login.pending_site_picker.take()
                } else {
                    None
                };
                if let Some(p) = picker {
                    self.finalize_oauth_account(p.tokens, p.sites, p.selected_index, p.user)
                } else {
                    Task::none()
                }
            }

            Message::ApiSiteUrlChanged(v) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.api_site_url = v;
                }
                Task::none()
            }
            Message::ApiEmailChanged(v) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.api_email = v;
                }
                Task::none()
            }
            Message::ApiTokenChanged(v) => {
                if let Screen::Login(login) = &mut self.screen {
                    login.api_token = v;
                }
                Task::none()
            }
            Message::ToggleShowApiToken => {
                if let Screen::Login(login) = &mut self.screen {
                    login.show_api_token = !login.show_api_token;
                }
                Task::none()
            }
            Message::SubmitApiTokenLogin => {
                let Screen::Login(login) = &mut self.screen else {
                    return Task::none();
                };
                let mut site_url = login.api_site_url.trim().to_string();
                let email = login.api_email.trim().to_string();
                let token = login.api_token.trim().to_string();

                if site_url.is_empty() || email.is_empty() || token.is_empty() {
                    login.error = Some("Site URL, Email, and API Token are all required.".into());
                    return Task::none();
                }
                if !site_url.starts_with("http://") && !site_url.starts_with("https://") {
                    site_url = format!("https://{site_url}");
                }
                site_url = site_url.trim_end_matches('/').to_string();

                login.is_submitting = true;
                login.error = None;

                let http = self.http.clone();
                let store = self.store.clone();
                let acc_id = Uuid::new_v4().to_string();

                Task::perform(
                    async move {
                        let temp_store =
                            Arc::new(jirush_core::auth::keyring_store::InMemoryStore::new());
                        let bundle = SecretBundle::ApiToken(ApiTokenSecret {
                            email: email.clone(),
                            api_token: token,
                        });
                        temp_store.set_secret(&acc_id, &bundle).map_err(err_msg)?;
                        let auth = Arc::new(AuthManager::new(
                            acc_id.clone(),
                            AuthKind::ApiToken,
                            temp_store,
                            http.clone(),
                        ));
                        let site_name = url::Url::parse(&site_url)
                            .ok()
                            .and_then(|u| u.host_str().map(ToString::to_string))
                            .unwrap_or_else(|| site_url.clone());
                        let site = JiraSite {
                            cloud_id: None,
                            name: site_name,
                            url: site_url,
                            avatar_url: None,
                        };
                        let client = JiraClient::new(http, auth, site.clone());
                        let me = client.get_myself().await.map_err(err_msg)?;
                        store.set_secret(&acc_id, &bundle).map_err(err_msg)?;

                        Ok(AccountProfile {
                            id: acc_id,
                            display_name: me.display_name,
                            email,
                            account_id: Some(me.account_id),
                            auth_kind: AuthKind::ApiToken,
                            sites: vec![site],
                            active_site_index: 0,
                        })
                    },
                    Message::ApiTokenCompleted,
                )
            }
            Message::ApiTokenCompleted(res) => match res {
                Ok(profile) => {
                    self.config.upsert_account(profile.clone());
                    let _ = self.config.save_default();
                    self.push_toast(
                        ToastKind::Success,
                        format!("Signed in as {}", profile.display_name),
                    );
                    self.enter_workspace(profile)
                }
                Err(e) => {
                    if let Screen::Login(login) = &mut self.screen {
                        login.is_submitting = false;
                        login.error = Some(e);
                    }
                    Task::none()
                }
            },

            // --- Global Chrome ---
            Message::ToggleSidebar => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.sidebar_open = !ws.sidebar_open;
                }
                Task::none()
            }
            Message::ToggleTheme => {
                self.config.theme = match self.config.theme {
                    ThemePreference::Light => ThemePreference::Dark,
                    ThemePreference::Dark => ThemePreference::Light,
                };
                let _ = self.config.save_default();
                Task::none()
            }
            Message::ToggleAccountMenu => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.account_menu_open = !ws.account_menu_open;
                }
                Task::none()
            }
            Message::SwitchSite(idx) => {
                let updated = if let Screen::Workspace(ws) = &mut self.screen {
                    ws.account_menu_open = false;
                    if idx < ws.profile.sites.len() {
                        ws.profile.active_site_index = idx;
                        let p = ws.profile.clone();
                        self.config.upsert_account(p.clone());
                        let _ = self.config.save_default();
                        Some(p)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(profile) = updated {
                    self.enter_workspace(profile)
                } else {
                    Task::none()
                }
            }
            Message::AddAnotherAccount => {
                self.screen = Screen::Login(Box::new(LoginState::from_config(
                    &self.config,
                    self.store.as_ref(),
                )));
                Task::none()
            }
            Message::LogoutCurrentAccount => {
                if let Screen::Workspace(ws) = &self.screen {
                    let acc_id = ws.profile.id.clone();
                    let ns = ws.cache_namespace();
                    let _ = self.store.delete_secret(&acc_id);
                    if let Some(cache) = &self.cache {
                        let _ = cache.clear_namespace(&ns);
                    }
                    self.config.remove_account(&acc_id);
                    self.config.last_project_key = None;
                    let _ = self.config.save_default();
                }
                if let Some(next_acc) = self.config.active_account().cloned() {
                    self.enter_workspace(next_acc)
                } else {
                    self.screen = Screen::Login(Box::new(LoginState::from_config(
                        &self.config,
                        self.store.as_ref(),
                    )));
                    Task::none()
                }
            }
            Message::RefreshWorkspace => {
                let Some((client, view, proj_key, board_id, jql)) =
                    (if let Screen::Workspace(ws) = &mut self.screen {
                        ws.is_syncing = true;
                        Some((
                            ws.client.clone(),
                            ws.view,
                            ws.selected_project_key.clone(),
                            ws.selected_board_id,
                            ws.jql_input.clone(),
                        ))
                    } else {
                        None
                    })
                else {
                    return Task::none();
                };

                let mut tasks = vec![Task::perform(
                    {
                        let c = client.clone();
                        async move { c.list_projects().await.map_err(err_msg) }
                    },
                    Message::ProjectsLoaded,
                )];
                if view == WorkspaceView::Board
                    && let Some(bid) = board_id
                {
                    tasks.push(Self::fetch_board_data_task(client, bid));
                } else if !jql.trim().is_empty() {
                    tasks.push(Self::fetch_jql_task(client, jql, None, false));
                } else if let Some(pk) = proj_key {
                    tasks.push(Self::fetch_jql_task(
                        client,
                        format!("project = \"{pk}\" ORDER BY updated DESC"),
                        None,
                        false,
                    ));
                }
                Task::batch(tasks)
            }

            // --- Projects & Boards ---
            Message::ProjectsLoaded(res) => {
                let mut follow_up = Task::none();
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.is_syncing = false;
                    match res {
                        Ok(projects) => {
                            if let Some(cache) = &self.cache {
                                let _ = cache.save_projects(&ws.cache_namespace(), &projects);
                            }
                            ws.projects = projects;
                            let current_valid = ws
                                .selected_project_key
                                .as_ref()
                                .is_some_and(|k| ws.projects.iter().any(|p| &p.key == k));
                            if !current_valid {
                                ws.selected_project_key =
                                    ws.projects.first().map(|p| p.key.clone());
                            }
                            if let Some(pk) = ws.selected_project_key.clone() {
                                self.config.last_project_key = Some(pk.clone());
                                let _ = self.config.save_default();
                                ws.jql_input = format!("project = \"{pk}\" ORDER BY updated DESC");
                                ws.is_syncing = true;
                                let client = ws.client.clone();
                                follow_up = Task::perform(
                                    async move {
                                        let result = client.list_boards(&pk).await.map_err(err_msg);
                                        Message::BoardsLoaded {
                                            project_key: pk,
                                            result,
                                        }
                                    },
                                    |m| m,
                                );
                            }
                        }
                        Err(e) => self.push_toast(ToastKind::Error, e),
                    }
                }
                follow_up
            }
            Message::PrioritiesLoaded(res) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Ok(prios) = res
                {
                    ws.priorities = prios;
                }
                Task::none()
            }
            Message::ProjectFilterChanged(v) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.project_filter = v;
                }
                Task::none()
            }
            Message::SelectProject(project_key) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.quick_filter = QuickFilter::Project;
                    ws.selected_project_key = Some(project_key.clone());
                    ws.selected_board_id = None;
                    ws.board_config = None;
                    ws.active_sprint = None;
                    ws.jql_input = format!("project = \"{project_key}\" ORDER BY updated DESC");
                    ws.is_syncing = true;
                    self.config.last_project_key = Some(project_key.clone());
                    let _ = self.config.save_default();

                    let ns = ws.cache_namespace();
                    if let Some(cache) = &self.cache {
                        if let Ok(Some(cached_boards)) = cache.load_boards(&ns, &project_key) {
                            ws.boards = cached_boards;
                            ws.selected_board_id = ws.boards.first().map(|b| b.id);
                        } else {
                            ws.boards.clear();
                        }
                        if let Some(bid) = ws.selected_board_id {
                            if let Ok(Some(cfg)) = cache.load_board_config(&ns, bid) {
                                ws.board_config = Some(cfg);
                            }
                            if let Ok(Some(issues)) =
                                cache.load_query_issues(&ns, &format!("board:{bid}"))
                            {
                                ws.board_issues = issues;
                            }
                        }
                    }

                    let client = ws.client.clone();
                    let pk = project_key.clone();
                    Task::perform(
                        async move {
                            let result = client.list_boards(&pk).await.map_err(err_msg);
                            Message::BoardsLoaded {
                                project_key: pk,
                                result,
                            }
                        },
                        |m| m,
                    )
                } else {
                    Task::none()
                }
            }
            Message::BoardsLoaded {
                project_key,
                result,
            } => {
                let mut follow_up = Task::none();
                if let Screen::Workspace(ws) = &mut self.screen {
                    if ws.selected_project_key.as_deref() != Some(project_key.as_str()) {
                        return Task::none();
                    }
                    match result {
                        Ok(boards) => {
                            if let Some(cache) = &self.cache {
                                let _ =
                                    cache.save_boards(&ws.cache_namespace(), &project_key, &boards);
                            }
                            ws.boards = boards;
                            ws.selected_board_id = ws.boards.first().map(|b| b.id);
                            if let Some(bid) = ws.selected_board_id {
                                follow_up = Self::fetch_board_data_task(ws.client.clone(), bid);
                            } else {
                                // Project has no Agile board (e.g. JSM / simple): gracefully load via JQL
                                ws.board_config = None;
                                ws.active_sprint = None;
                                let jql =
                                    format!("project = \"{project_key}\" ORDER BY updated DESC");
                                ws.jql_input = jql.clone();
                                follow_up =
                                    Self::fetch_jql_task(ws.client.clone(), jql, None, false);
                            }
                        }
                        Err(_) => {
                            // Agile scope might not be granted or project has no boards -> fallback cleanly to JQL!
                            ws.boards.clear();
                            ws.selected_board_id = None;
                            ws.board_config = None;
                            let jql = format!("project = \"{project_key}\" ORDER BY updated DESC");
                            ws.jql_input = jql.clone();
                            follow_up = Self::fetch_jql_task(ws.client.clone(), jql, None, false);
                        }
                    }
                }
                follow_up
            }
            Message::SelectBoard(board_id) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.selected_board_id = Some(board_id);
                    ws.view = WorkspaceView::Board;
                    ws.is_syncing = true;
                    let client = ws.client.clone();
                    return Self::fetch_board_data_task(client, board_id);
                }
                Task::none()
            }
            Message::BoardDataLoaded {
                board_id,
                config,
                sprint,
                issues,
            } => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    if ws.selected_board_id != Some(board_id) {
                        return Task::none();
                    }
                    ws.is_syncing = false;
                    let ns = ws.cache_namespace();
                    if let Some(cfg) = config {
                        if let Some(cache) = &self.cache {
                            let _ = cache.save_board_config(&ns, board_id, &cfg);
                        }
                        ws.board_config = Some(cfg);
                    }
                    ws.active_sprint = sprint;
                    match issues {
                        Ok(list) => {
                            if let Some(cache) = &self.cache {
                                let _ = cache.save_query_issues(
                                    &ns,
                                    &format!("board:{board_id}"),
                                    &list,
                                );
                            }
                            ws.board_issues = list.clone();
                            ws.list_issues = list;
                        }
                        Err(e) => self.push_toast(ToastKind::Error, e),
                    }
                }
                Task::none()
            }

            Message::SelectQuickFilter(qf) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.quick_filter = qf;
                    ws.view = WorkspaceView::List;
                    let jql = match qf {
                        QuickFilter::ForYou => {
                            "assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC".to_string()
                        }
                        QuickFilter::Recent => "ORDER BY updated DESC".to_string(),
                        QuickFilter::AllOpen => {
                            "resolution = Unresolved ORDER BY updated DESC".to_string()
                        }
                        QuickFilter::Project => {
                            if let Some(pk) = &ws.selected_project_key {
                                format!("project = \"{pk}\" ORDER BY updated DESC")
                            } else {
                                "ORDER BY updated DESC".to_string()
                            }
                        }
                    };
                    ws.jql_input = jql.clone();
                    ws.is_syncing = true;
                    let client = ws.client.clone();
                    return Self::fetch_jql_task(client, jql, None, false);
                }
                Task::none()
            }
            Message::SwitchWorkspaceView(view) => {
                let mut follow_up = Task::none();
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.view = view;
                    if view == WorkspaceView::List && ws.list_issues.is_empty() {
                        ws.is_syncing = true;
                        follow_up = Self::fetch_jql_task(
                            ws.client.clone(),
                            ws.jql_input.clone(),
                            None,
                            false,
                        );
                    }
                }
                follow_up
            }

            Message::BoardSearchChanged(v) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.board_search = v;
                }
                Task::none()
            }
            Message::ToggleOnlyMyIssues => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.only_my_issues = !ws.only_my_issues;
                }
                Task::none()
            }
            Message::BoardPriorityFilterChanged(v) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.board_priority_filter = v;
                }
                Task::none()
            }
            Message::JqlInputChanged(v) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.jql_input = v;
                }
                Task::none()
            }
            Message::RunJqlSearch => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.view = WorkspaceView::List;
                    ws.is_syncing = true;
                    return Self::fetch_jql_task(
                        ws.client.clone(),
                        ws.jql_input.clone(),
                        None,
                        false,
                    );
                }
                Task::none()
            }
            Message::LoadMoreJql => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(token) = ws.next_page_token.clone()
                {
                    ws.is_syncing = true;
                    return Self::fetch_jql_task(
                        ws.client.clone(),
                        ws.jql_input.clone(),
                        Some(token),
                        true,
                    );
                }
                Task::none()
            }
            Message::JqlPageLoaded { append, result } => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.is_syncing = false;
                    match result {
                        Ok(page) => {
                            let ns = ws.cache_namespace();
                            if let Some(cache) = &self.cache {
                                let _ = cache.save_issues(&ns, &page.issues);
                            }
                            if append {
                                ws.list_issues.extend(page.issues);
                            } else {
                                ws.list_issues = page.issues.clone();
                                // If project has no Agile board, also populate board_issues from JQL!
                                if ws.selected_board_id.is_none() {
                                    ws.board_issues = page.issues;
                                }
                            }
                            ws.next_page_token = page.next_page_token;
                            ws.is_last_page = page.is_last;
                        }
                        Err(e) => self.push_toast(ToastKind::Error, e),
                    }
                }
                Task::none()
            }

            // --- Issue Detail Panel ---
            Message::OpenIssue(key) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    let cached = ws
                        .board_issues
                        .iter()
                        .chain(ws.list_issues.iter())
                        .find(|i| i.key == key)
                        .cloned()
                        .or_else(|| {
                            self.cache.as_ref().and_then(|c| {
                                c.load_issue(&ws.cache_namespace(), &key).ok().flatten()
                            })
                        });

                    if let Some(issue) = cached {
                        ws.detail = Some(IssueDetailState::from_issue(issue));
                    } else {
                        ws.detail = Some(IssueDetailState {
                            key: key.clone(),
                            issue: Issue {
                                id: String::new(),
                                key: key.clone(),
                                summary: "Loading...".into(),
                                description: None,
                                status: jirush_core::models::IssueStatus {
                                    id: String::new(),
                                    name: "...".into(),
                                    category: StatusCategory::ToDo,
                                },
                                priority: None,
                                issue_type: jirush_core::models::IssueType {
                                    id: String::new(),
                                    name: "Task".into(),
                                    subtask: false,
                                },
                                assignee: None,
                                reporter: None,
                                labels: Vec::new(),
                                created: None,
                                updated: None,
                                project_key: None,
                                parent_key: None,
                                parent_summary: None,
                            },
                            transitions: Vec::new(),
                            comments: Vec::new(),
                            summary_draft: String::new(),
                            editing_description: false,
                            description_editor: text_editor::Content::new(),
                            comment_editor: text_editor::Content::new(),
                            assignee_query: String::new(),
                            assignable_users: Vec::new(),
                            new_label_input: String::new(),
                            is_loading: true,
                            is_saving: false,
                        });
                    }

                    let client = ws.client.clone();
                    let k = key.clone();
                    return Task::perform(
                        async move {
                            let (issue, transitions, comments) = tokio::join!(
                                client.get_issue(&k),
                                client.get_transitions(&k),
                                client.get_comments(&k)
                            );
                            Message::IssueDetailLoaded {
                                key: k,
                                issue: issue.map_err(err_msg),
                                transitions: transitions.map_err(err_msg),
                                comments: comments.map_err(err_msg),
                            }
                        },
                        |m| m,
                    );
                }
                Task::none()
            }
            Message::CloseIssueDetail => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.detail = None;
                }
                Task::none()
            }
            Message::IssueDetailLoaded {
                key,
                issue,
                transitions,
                comments,
            } => {
                let mut err_toast: Option<String> = None;
                let mut updated_issue: Option<Issue> = None;
                let mut ns_opt: Option<String> = None;
                if let Screen::Workspace(ws) = &mut self.screen {
                    let ns = ws.cache_namespace();
                    if let Some(detail) = &mut ws.detail
                        && detail.key == key
                    {
                        detail.is_loading = false;
                        match issue {
                            Ok(full) => {
                                detail.summary_draft = full.summary.clone();
                                let desc_txt = full
                                    .description
                                    .as_ref()
                                    .map(AdfDocument::to_plain_text)
                                    .unwrap_or_default();
                                if !detail.editing_description {
                                    detail.description_editor =
                                        text_editor::Content::with_text(&desc_txt);
                                }
                                detail.issue = full.clone();
                                updated_issue = Some(full);
                                ns_opt = Some(ns);
                            }
                            Err(e) => err_toast = Some(e),
                        }
                        if let Ok(tr) = transitions {
                            detail.transitions = tr;
                        }
                        if let Ok(cm) = comments {
                            detail.comments = cm;
                        }
                    }
                    if let (Some(full), Some(ns)) = (&updated_issue, &ns_opt) {
                        if let Some(cache) = &self.cache {
                            let _ = cache.save_issue(ns, full);
                        }
                        update_issue_in_lists(ws, full);
                    }
                }
                if let Some(e) = err_toast {
                    self.push_toast(ToastKind::Error, e);
                }
                Task::none()
            }
            Message::DetailSummaryChanged(s) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.summary_draft = s;
                }
                Task::none()
            }
            Message::SaveDetailSummary => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    let trimmed = d.summary_draft.trim().to_string();
                    if trimmed.is_empty() || trimmed == d.issue.summary {
                        return Task::none();
                    }
                    d.is_saving = true;
                    let key = d.key.clone();
                    let client = ws.client.clone();
                    return Task::perform(
                        async move {
                            client
                                .update_issue(
                                    &key,
                                    &UpdateIssueRequest {
                                        summary: Some(trimmed),
                                        ..Default::default()
                                    },
                                )
                                .await
                                .map_err(err_msg)?;
                            client.get_issue(&key).await.map_err(err_msg)
                        },
                        Message::IssueUpdated,
                    );
                }
                Task::none()
            }
            Message::ToggleEditDescription => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.editing_description = !d.editing_description;
                    if d.editing_description {
                        let txt = d
                            .issue
                            .description
                            .as_ref()
                            .map(AdfDocument::to_plain_text)
                            .unwrap_or_default();
                        d.description_editor = text_editor::Content::with_text(&txt);
                    }
                }
                Task::none()
            }
            Message::DetailDescriptionAction(action) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.description_editor.perform(action);
                }
                Task::none()
            }
            Message::SaveDetailDescription => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.is_saving = true;
                    let text = d.description_editor.text();
                    let adf = markdown_to_adf(&text);
                    let key = d.key.clone();
                    let client = ws.client.clone();
                    d.editing_description = false;
                    return Task::perform(
                        async move {
                            client
                                .update_issue(
                                    &key,
                                    &UpdateIssueRequest {
                                        description: Some(adf),
                                        ..Default::default()
                                    },
                                )
                                .await
                                .map_err(err_msg)?;
                            client.get_issue(&key).await.map_err(err_msg)
                        },
                        Message::IssueUpdated,
                    );
                }
                Task::none()
            }
            Message::TransitionIssue {
                issue_key,
                transition_id,
            } => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    let optimistic_issue = if let Some(d) = &mut ws.detail
                        && d.key == issue_key
                        && let Some(tr) = d.transitions.iter().find(|t| t.id == transition_id)
                    {
                        d.issue.status = tr.to.clone();
                        Some(d.issue.clone())
                    } else {
                        None
                    };
                    if let Some(opt) = optimistic_issue {
                        update_issue_in_lists(ws, &opt);
                    }
                    let client = ws.client.clone();
                    let key = issue_key.clone();
                    return Task::perform(
                        async move {
                            let result = match client.transition_issue(&key, &transition_id).await {
                                Ok(()) => client.get_issue(&key).await.map_err(err_msg),
                                Err(e) => Err(err_msg(e)),
                            };
                            Message::TransitionCompleted {
                                issue_key: key,
                                result,
                            }
                        },
                        |m| m,
                    );
                }
                Task::none()
            }
            Message::TransitionCompleted { issue_key, result } => {
                let mut follow_up = Task::none();
                let mut toast_msg: Option<(ToastKind, String)> = None;
                if let Screen::Workspace(ws) = &mut self.screen {
                    match result {
                        Ok(updated) => {
                            if let Some(cache) = &self.cache {
                                let _ = cache.save_issue(&ws.cache_namespace(), &updated);
                            }
                            update_issue_in_lists(ws, &updated);
                            if let Some(d) = &mut ws.detail
                                && d.key == issue_key
                            {
                                d.issue = updated;
                                let c = ws.client.clone();
                                let k = issue_key.clone();
                                toast_msg =
                                    Some((ToastKind::Success, format!("{k} status updated")));
                                follow_up = Task::perform(
                                    async move {
                                        let tr = c.get_transitions(&k).await.map_err(err_msg);
                                        let cm = c.get_comments(&k).await.map_err(err_msg);
                                        let iss = c.get_issue(&k).await.map_err(err_msg);
                                        Message::IssueDetailLoaded {
                                            key: k,
                                            issue: iss,
                                            transitions: tr,
                                            comments: cm,
                                        }
                                    },
                                    |m| m,
                                );
                            }
                        }
                        Err(e) => {
                            toast_msg = Some((ToastKind::Error, e));
                            let c = ws.client.clone();
                            follow_up = Task::perform(
                                async move { c.get_issue(&issue_key).await.map_err(err_msg) },
                                Message::IssueUpdated,
                            );
                        }
                    }
                }
                if let Some((kind, msg)) = toast_msg {
                    self.push_toast(kind, msg);
                }
                follow_up
            }
            Message::DetailPriorityChanged(prio_name) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(prio) = ws.priorities.iter().find(|p| p.name == prio_name).cloned()
                    && let Some(d) = &mut ws.detail
                {
                    d.is_saving = true;
                    let key = d.key.clone();
                    let client = ws.client.clone();
                    return Task::perform(
                        async move {
                            client
                                .update_issue(
                                    &key,
                                    &UpdateIssueRequest {
                                        priority_id: Some(prio.id),
                                        ..Default::default()
                                    },
                                )
                                .await
                                .map_err(err_msg)?;
                            client.get_issue(&key).await.map_err(err_msg)
                        },
                        Message::IssueUpdated,
                    );
                }
                Task::none()
            }
            Message::DetailAssigneeSearchChanged(q) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.assignee_query = q.clone();
                    let pkey = d
                        .issue
                        .project_key
                        .clone()
                        .or_else(|| ws.selected_project_key.clone())
                        .unwrap_or_default();
                    if pkey.is_empty() {
                        return Task::none();
                    }
                    let client = ws.client.clone();
                    return Task::perform(
                        async move {
                            client
                                .search_assignable_users(&pkey, &q)
                                .await
                                .map_err(err_msg)
                        },
                        Message::DetailAssigneesLoaded,
                    );
                }
                Task::none()
            }
            Message::DetailAssigneesLoaded(res) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                    && let Ok(users) = res
                {
                    d.assignable_users = users;
                }
                Task::none()
            }
            Message::DetailAssigneeSelected(account_id) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.is_saving = true;
                    let key = d.key.clone();
                    let client = ws.client.clone();
                    return Task::perform(
                        async move {
                            client
                                .update_issue(
                                    &key,
                                    &UpdateIssueRequest {
                                        assignee_account_id: Some(account_id),
                                        ..Default::default()
                                    },
                                )
                                .await
                                .map_err(err_msg)?;
                            client.get_issue(&key).await.map_err(err_msg)
                        },
                        Message::IssueUpdated,
                    );
                }
                Task::none()
            }
            Message::DetailNewLabelChanged(v) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.new_label_input = v;
                }
                Task::none()
            }
            Message::AddDetailLabel => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    let label = d.new_label_input.trim().replace(' ', "-");
                    if label.is_empty() {
                        return Task::none();
                    }
                    let mut labels = d.issue.labels.clone();
                    if !labels.contains(&label) {
                        labels.push(label);
                    }
                    d.new_label_input.clear();
                    d.is_saving = true;
                    let key = d.key.clone();
                    let client = ws.client.clone();
                    return Task::perform(
                        async move {
                            client
                                .update_issue(
                                    &key,
                                    &UpdateIssueRequest {
                                        labels: Some(labels),
                                        ..Default::default()
                                    },
                                )
                                .await
                                .map_err(err_msg)?;
                            client.get_issue(&key).await.map_err(err_msg)
                        },
                        Message::IssueUpdated,
                    );
                }
                Task::none()
            }
            Message::RemoveDetailLabel(target) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    let mut labels = d.issue.labels.clone();
                    labels.retain(|l| l != &target);
                    d.is_saving = true;
                    let key = d.key.clone();
                    let client = ws.client.clone();
                    return Task::perform(
                        async move {
                            client
                                .update_issue(
                                    &key,
                                    &UpdateIssueRequest {
                                        labels: Some(labels),
                                        ..Default::default()
                                    },
                                )
                                .await
                                .map_err(err_msg)?;
                            client.get_issue(&key).await.map_err(err_msg)
                        },
                        Message::IssueUpdated,
                    );
                }
                Task::none()
            }
            Message::IssueUpdated(res) => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    if let Some(d) = &mut ws.detail {
                        d.is_saving = false;
                    }
                    match res {
                        Ok(updated) => {
                            if let Some(cache) = &self.cache {
                                let _ = cache.save_issue(&ws.cache_namespace(), &updated);
                            }
                            update_issue_in_lists(ws, &updated);
                            if let Some(d) = &mut ws.detail
                                && d.key == updated.key
                            {
                                d.summary_draft = updated.summary.clone();
                                d.issue = updated;
                            }
                            self.push_toast(ToastKind::Success, "Issue saved");
                        }
                        Err(e) => self.push_toast(ToastKind::Error, e),
                    }
                }
                Task::none()
            }
            Message::CommentEditorAction(action) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.comment_editor.perform(action);
                }
                Task::none()
            }
            Message::SubmitComment => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    let raw = d.comment_editor.text();
                    if raw.trim().is_empty() {
                        return Task::none();
                    }
                    d.is_saving = true;
                    let adf = markdown_to_adf(&raw);
                    let key = d.key.clone();
                    let client = ws.client.clone();
                    d.comment_editor = text_editor::Content::new();
                    return Task::perform(
                        async move { client.add_comment(&key, &adf).await.map_err(err_msg) },
                        Message::CommentAdded,
                    );
                }
                Task::none()
            }
            Message::CommentAdded(res) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(d) = &mut ws.detail
                {
                    d.is_saving = false;
                    match res {
                        Ok(comment) => {
                            d.comments.insert(0, comment);
                            self.push_toast(ToastKind::Success, "Comment posted");
                        }
                        Err(e) => self.push_toast(ToastKind::Error, e),
                    }
                }
                Task::none()
            }
            Message::CopyIssueKey(key) => {
                self.push_toast(ToastKind::Info, format!("Copied {key}"));
                clipboard::write(key)
            }
            Message::OpenUrl(url) => {
                if let Err(e) = open::that(&url) {
                    self.push_toast(ToastKind::Error, format!("Cannot open URL: {e}"));
                }
                Task::none()
            }

            // --- Create Issue Modal ---
            Message::OpenCreateIssueModal => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    let pkey = ws
                        .selected_project_key
                        .clone()
                        .or_else(|| ws.projects.first().map(|p| p.key.clone()))
                        .unwrap_or_default();
                    let default_prio = ws
                        .priorities
                        .iter()
                        .find(|p| p.name.eq_ignore_ascii_case("Medium"))
                        .or_else(|| ws.priorities.first())
                        .map(|p| p.id.clone());

                    ws.create_modal = Some(CreateIssueModalState {
                        project_key: pkey.clone(),
                        issue_types: Vec::new(),
                        selected_issue_type_id: None,
                        summary: String::new(),
                        description_editor: text_editor::Content::new(),
                        selected_priority_id: default_prio,
                        assignee_query: String::new(),
                        assignable_users: Vec::new(),
                        selected_assignee_id: ws.profile.account_id.clone(),
                        is_submitting: false,
                        error: None,
                    });

                    if !pkey.is_empty() {
                        let c1 = ws.client.clone();
                        let c2 = ws.client.clone();
                        let pk1 = pkey.clone();
                        let pk2 = pkey;
                        return Task::batch([
                            Task::perform(
                                async move { c1.get_create_issue_types(&pk1).await.map_err(err_msg) },
                                Message::CreateIssueTypesLoaded,
                            ),
                            Task::perform(
                                async move {
                                    c2.search_assignable_users(&pk2, "").await.map_err(err_msg)
                                },
                                Message::CreateAssigneesLoaded,
                            ),
                        ]);
                    }
                }
                Task::none()
            }
            Message::CloseCreateIssueModal => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.create_modal = None;
                }
                Task::none()
            }
            Message::CreateProjectSelected(pkey) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                {
                    m.project_key = pkey.clone();
                    m.issue_types.clear();
                    m.selected_issue_type_id = None;
                    let c1 = ws.client.clone();
                    let c2 = ws.client.clone();
                    let pk2 = pkey.clone();
                    return Task::batch([
                        Task::perform(
                            async move { c1.get_create_issue_types(&pkey).await.map_err(err_msg) },
                            Message::CreateIssueTypesLoaded,
                        ),
                        Task::perform(
                            async move { c2.search_assignable_users(&pk2, "").await.map_err(err_msg) },
                            Message::CreateAssigneesLoaded,
                        ),
                    ]);
                }
                Task::none()
            }
            Message::CreateIssueTypesLoaded(res) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                {
                    match res {
                        Ok(types) => {
                            let non_subtask: Vec<IssueType> =
                                types.into_iter().filter(|t| !t.subtask).collect();
                            m.selected_issue_type_id = non_subtask.first().map(|t| t.id.clone());
                            m.issue_types = non_subtask;
                        }
                        Err(e) => m.error = Some(e),
                    }
                }
                Task::none()
            }
            Message::CreateIssueTypeSelected(name) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                    && let Some(t) = m.issue_types.iter().find(|it| it.name == name)
                {
                    m.selected_issue_type_id = Some(t.id.clone());
                }
                Task::none()
            }
            Message::CreateSummaryChanged(s) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                {
                    m.summary = s;
                }
                Task::none()
            }
            Message::CreateDescriptionAction(a) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                {
                    m.description_editor.perform(a);
                }
                Task::none()
            }
            Message::CreatePrioritySelected(name) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(p) = ws.priorities.iter().find(|pr| pr.name == name)
                    && let Some(m) = &mut ws.create_modal
                {
                    m.selected_priority_id = Some(p.id.clone());
                }
                Task::none()
            }
            Message::CreateAssigneeSearchChanged(q) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                {
                    m.assignee_query = q.clone();
                    let pkey = m.project_key.clone();
                    let client = ws.client.clone();
                    return Task::perform(
                        async move {
                            client
                                .search_assignable_users(&pkey, &q)
                                .await
                                .map_err(err_msg)
                        },
                        Message::CreateAssigneesLoaded,
                    );
                }
                Task::none()
            }
            Message::CreateAssigneesLoaded(res) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                    && let Ok(users) = res
                {
                    m.assignable_users = users;
                }
                Task::none()
            }
            Message::CreateAssigneeSelected(id) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                {
                    m.selected_assignee_id = id;
                }
                Task::none()
            }
            Message::SubmitCreateIssue => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(m) = &mut ws.create_modal
                {
                    let summary = m.summary.trim().to_string();
                    if summary.is_empty() {
                        m.error = Some("Summary is required.".into());
                        return Task::none();
                    }
                    let Some(type_id) = m.selected_issue_type_id.clone() else {
                        m.error = Some("Please select an Issue Type.".into());
                        return Task::none();
                    };
                    m.is_submitting = true;
                    m.error = None;
                    let desc_text = m.description_editor.text();
                    let description = if desc_text.trim().is_empty() {
                        None
                    } else {
                        Some(markdown_to_adf(&desc_text))
                    };
                    let req = CreateIssueRequest {
                        project_key: m.project_key.clone(),
                        issue_type_id: type_id,
                        summary,
                        description,
                        priority_id: m.selected_priority_id.clone(),
                        assignee_account_id: m.selected_assignee_id.clone(),
                        labels: Vec::new(),
                    };
                    let client = ws.client.clone();
                    return Task::perform(
                        async move { client.create_issue(&req).await.map_err(err_msg) },
                        Message::CreateIssueCompleted,
                    );
                }
                Task::none()
            }
            Message::CreateIssueCompleted(res) => match res {
                Ok(key) => {
                    if let Screen::Workspace(ws) = &mut self.screen {
                        ws.create_modal = None;
                    }
                    self.push_toast(ToastKind::Success, format!("Created issue {key}"));
                    Task::batch([
                        self.update(Message::RefreshWorkspace),
                        self.update(Message::OpenIssue(key)),
                    ])
                }
                Err(e) => {
                    if let Screen::Workspace(ws) = &mut self.screen
                        && let Some(m) = &mut ws.create_modal
                    {
                        m.is_submitting = false;
                        m.error = Some(e);
                    }
                    Task::none()
                }
            },

            // --- Command Palette ---
            Message::OpenCommandPalette => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.command_palette = Some(CommandPaletteState {
                        query: String::new(),
                        selected_index: 0,
                    });
                }
                Task::none()
            }
            Message::CloseCommandPalette => {
                if let Screen::Workspace(ws) = &mut self.screen {
                    ws.command_palette = None;
                }
                Task::none()
            }
            Message::CommandPaletteQueryChanged(q) => {
                if let Screen::Workspace(ws) = &mut self.screen
                    && let Some(cp) = &mut ws.command_palette
                {
                    cp.query = q;
                    cp.selected_index = 0;
                }
                Task::none()
            }
            Message::ExecuteCommandPaletteIndex(idx) => {
                let action = if let Screen::Workspace(ws) = &mut self.screen {
                    if let Some(cp) = ws.command_palette.take() {
                        ws.build_palette_items(&cp.query)
                            .get(idx)
                            .map(|item| item.action.clone())
                    } else {
                        None
                    }
                } else {
                    None
                };

                if let Some(act) = action {
                    match act {
                        PaletteAction::OpenIssue(k) => self.update(Message::OpenIssue(k)),
                        PaletteAction::SelectProject(pk) => self.update(Message::SelectProject(pk)),
                        PaletteAction::CreateIssue => self.update(Message::OpenCreateIssueModal),
                        PaletteAction::SwitchToBoard => {
                            self.update(Message::SwitchWorkspaceView(WorkspaceView::Board))
                        }
                        PaletteAction::SwitchToList => {
                            self.update(Message::SwitchWorkspaceView(WorkspaceView::List))
                        }
                        PaletteAction::Refresh => self.update(Message::RefreshWorkspace),
                        PaletteAction::ToggleTheme => self.update(Message::ToggleTheme),
                        PaletteAction::SignOut => self.update(Message::LogoutCurrentAccount),
                    }
                } else {
                    Task::none()
                }
            }

            // --- Keyboard & Toasts ---
            Message::KeyboardEvent(event) => self.handle_keyboard(event),
            Message::TickToast => {
                self.toasts.retain_mut(|t| {
                    t.ticks_left = t.ticks_left.saturating_sub(1);
                    t.ticks_left > 0
                });
                Task::none()
            }
            Message::DismissToast(id) => {
                self.toasts.retain(|t| t.id != id);
                Task::none()
            }
            Message::NoOp => Task::none(),
        }
    }

    fn handle_keyboard(&mut self, event: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed { key, modifiers, .. } = event else {
            return Task::none();
        };

        let cmd_or_ctrl = modifiers.command() || modifiers.control();

        if cmd_or_ctrl && let Key::Character(c) = &key {
            let ch = c.to_ascii_lowercase();
            if ch == "k" {
                if let Screen::Workspace(ws) = &self.screen {
                    if ws.command_palette.is_some() {
                        return self.update(Message::CloseCommandPalette);
                    }
                    return self.update(Message::OpenCommandPalette);
                }
            } else if ch == "r" {
                return self.update(Message::RefreshWorkspace);
            }
        }

        if let Key::Named(named) = key {
            match named {
                key::Named::Escape => {
                    if let Screen::Workspace(ws) = &mut self.screen {
                        if ws.command_palette.is_some() {
                            ws.command_palette = None;
                            return Task::none();
                        }
                        if ws.create_modal.is_some() {
                            ws.create_modal = None;
                            return Task::none();
                        }
                        if ws.account_menu_open {
                            ws.account_menu_open = false;
                            return Task::none();
                        }
                        if ws.detail.is_some() {
                            ws.detail = None;
                            return Task::none();
                        }
                    }
                }
                key::Named::ArrowDown => {
                    if let Screen::Workspace(ws) = &mut self.screen {
                        let count = ws
                            .command_palette
                            .as_ref()
                            .map(|cp| ws.build_palette_items(&cp.query).len())
                            .unwrap_or(0);
                        if count > 0
                            && let Some(cp) = &mut ws.command_palette
                        {
                            cp.selected_index = (cp.selected_index + 1) % count;
                        }
                    }
                }
                key::Named::ArrowUp => {
                    if let Screen::Workspace(ws) = &mut self.screen {
                        let count = ws
                            .command_palette
                            .as_ref()
                            .map(|cp| ws.build_palette_items(&cp.query).len())
                            .unwrap_or(0);
                        if count > 0
                            && let Some(cp) = &mut ws.command_palette
                        {
                            cp.selected_index = cp
                                .selected_index
                                .checked_sub(1)
                                .unwrap_or(count.saturating_sub(1));
                        }
                    }
                }
                key::Named::Enter => {
                    let selected_idx = if let Screen::Workspace(ws) = &self.screen {
                        ws.command_palette.as_ref().map(|cp| cp.selected_index)
                    } else {
                        None
                    };
                    if let Some(idx) = selected_idx {
                        return self.update(Message::ExecuteCommandPaletteIndex(idx));
                    }
                }
                _ => {}
            }
        }

        // Single-key shortcuts when no input/modal is open (ignored key events reach keyboard::listen)
        if !cmd_or_ctrl
            && !modifiers.alt()
            && let Key::Character(c) = key
            && c.eq_ignore_ascii_case("c")
            && let Screen::Workspace(ws) = &self.screen
            && ws.command_palette.is_none()
            && ws.create_modal.is_none()
        {
            return self.update(Message::OpenCreateIssueModal);
        }

        Task::none()
    }

    fn finalize_oauth_account(
        &mut self,
        tokens: OAuthTokens,
        sites: Vec<JiraSite>,
        selected_index: usize,
        user: JiraUser,
    ) -> Task<Message> {
        let acc_id = Uuid::new_v4().to_string();
        let bundle = SecretBundle::OAuth(tokens);
        if let Err(e) = self.store.set_secret(&acc_id, &bundle) {
            if let Screen::Login(login) = &mut self.screen {
                login.is_waiting_oauth = false;
                login.error = Some(err_msg(e));
            }
            return Task::none();
        }

        let profile = AccountProfile {
            id: acc_id,
            display_name: user.display_name.clone(),
            email: user
                .email_address
                .unwrap_or_else(|| "Atlassian OAuth".into()),
            account_id: Some(user.account_id),
            auth_kind: AuthKind::OAuth2,
            sites,
            active_site_index: selected_index,
        };
        self.config.upsert_account(profile.clone());
        let _ = self.config.save_default();
        self.push_toast(
            ToastKind::Success,
            format!("Signed in via Atlassian as {}", profile.display_name),
        );
        self.enter_workspace(profile)
    }

    fn fetch_board_data_task(client: JiraClient, board_id: u64) -> Task<Message> {
        Task::perform(
            async move {
                let (cfg_res, sprints_res) = tokio::join!(
                    client.get_board_config(board_id),
                    client.list_active_sprints(board_id)
                );
                let config = cfg_res.ok();
                let sprint = sprints_res.ok().and_then(|mut s| {
                    if s.is_empty() {
                        None
                    } else {
                        Some(s.remove(0))
                    }
                });

                let issues = if let Some(sp) = &sprint {
                    client.get_sprint_issues(sp.id).await.map_err(err_msg)
                } else {
                    client.get_board_issues(board_id).await.map_err(err_msg)
                };

                Message::BoardDataLoaded {
                    board_id,
                    config,
                    sprint,
                    issues,
                }
            },
            |m| m,
        )
    }

    fn fetch_jql_task(
        client: JiraClient,
        jql: String,
        next_page_token: Option<String>,
        append: bool,
    ) -> Task<Message> {
        Task::perform(
            async move {
                let result = client
                    .search_jql(&jql, next_page_token.as_deref(), 50)
                    .await
                    .map_err(err_msg);
                Message::JqlPageLoaded { append, result }
            },
            |m| m,
        )
    }
}

fn update_issue_in_lists(ws: &mut WorkspaceState, updated: &Issue) {
    for item in &mut ws.board_issues {
        if item.key == updated.key {
            *item = updated.clone();
        }
    }
    for item in &mut ws.list_issues {
        if item.key == updated.key {
            *item = updated.clone();
        }
    }
}
