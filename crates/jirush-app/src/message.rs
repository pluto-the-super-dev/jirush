use iced::keyboard;
use iced::widget::text_editor;
use jirush_core::auth::keyring_store::OAuthTokens;
use jirush_core::error::JirushError;
use jirush_core::models::{
    AccountProfile, Board, BoardConfig, Comment, Issue, IssueType, JiraSite, JiraUser, Priority,
    Project, SearchPage, Sprint, Transition,
};

use crate::state::{LoginTab, QuickFilter, WorkspaceView};

#[derive(Debug, Clone)]
pub enum Message {
    // Boot & Auth
    BootFinished(Result<Option<AccountProfile>, String>),
    SwitchLoginTab(LoginTab),
    AuthBrokerUrlChanged(String),
    OAuthClientIdChanged(String),
    OAuthClientSecretChanged(String),
    OAuthPortChanged(String),
    ToggleMoreLoginOptions,
    ToggleOAuthAdvanced,
    StartOAuthLogin,
    CancelOAuthLogin,
    OAuthCompleted(Result<(OAuthTokens, Vec<JiraSite>, JiraUser), String>),
    SelectPendingOAuthSite(usize),
    ConfirmPendingOAuthSite,

    ApiSiteUrlChanged(String),
    ApiEmailChanged(String),
    ApiTokenChanged(String),
    ToggleShowApiToken,
    SubmitApiTokenLogin,
    ApiTokenCompleted(Result<AccountProfile, String>),

    // Global Chrome & Navigation
    ToggleSidebar,
    ToggleTheme,
    SwitchSite(usize),
    ToggleAccountMenu,
    AddAnotherAccount,
    LogoutCurrentAccount,
    RefreshWorkspace,

    // Workspace Data Loading
    ProjectsLoaded(Result<Vec<Project>, String>),
    PrioritiesLoaded(Result<Vec<Priority>, String>),
    SelectProject(String),
    ProjectFilterChanged(String),
    SelectQuickFilter(QuickFilter),
    SwitchWorkspaceView(WorkspaceView),

    BoardsLoaded {
        project_key: String,
        result: Result<Vec<Board>, String>,
    },
    SelectBoard(u64),
    BoardDataLoaded {
        board_id: u64,
        config: Option<BoardConfig>,
        sprint: Option<Sprint>,
        issues: Result<Vec<Issue>, String>,
    },

    // Search & JQL
    BoardSearchChanged(String),
    ToggleOnlyMyIssues,
    BoardPriorityFilterChanged(String),
    JqlInputChanged(String),
    RunJqlSearch,
    LoadMoreJql,
    JqlPageLoaded {
        append: bool,
        result: Result<SearchPage, String>,
    },

    // Issue Detail Panel
    OpenIssue(String),
    CloseIssueDetail,
    IssueDetailLoaded {
        key: String,
        issue: Result<Issue, String>,
        transitions: Result<Vec<Transition>, String>,
        comments: Result<Vec<Comment>, String>,
    },
    DetailSummaryChanged(String),
    SaveDetailSummary,
    ToggleEditDescription,
    DetailDescriptionAction(text_editor::Action),
    SaveDetailDescription,
    TransitionIssue {
        issue_key: String,
        transition_id: String,
    },
    TransitionCompleted {
        issue_key: String,
        result: Result<Issue, String>,
    },
    DetailPriorityChanged(String),
    DetailAssigneeSearchChanged(String),
    DetailAssigneesLoaded(Result<Vec<JiraUser>, String>),
    DetailAssigneeSelected(Option<String>),
    DetailNewLabelChanged(String),
    AddDetailLabel,
    RemoveDetailLabel(String),
    IssueUpdated(Result<Issue, String>),
    CommentEditorAction(text_editor::Action),
    SubmitComment,
    CommentAdded(Result<Comment, String>),
    CopyIssueKey(String),
    OpenUrl(String),

    // Create Issue Modal
    OpenCreateIssueModal,
    CloseCreateIssueModal,
    CreateProjectSelected(String),
    CreateIssueTypesLoaded(Result<Vec<IssueType>, String>),
    CreateIssueTypeSelected(String),
    CreateSummaryChanged(String),
    CreateDescriptionAction(text_editor::Action),
    CreatePrioritySelected(String),
    CreateAssigneeSearchChanged(String),
    CreateAssigneesLoaded(Result<Vec<JiraUser>, String>),
    CreateAssigneeSelected(Option<String>),
    SubmitCreateIssue,
    CreateIssueCompleted(Result<String, String>),

    // Command Palette
    OpenCommandPalette,
    CloseCommandPalette,
    CommandPaletteQueryChanged(String),
    ExecuteCommandPaletteIndex(usize),

    // Keyboard & Timers
    KeyboardEvent(keyboard::Event),
    TickToast,
    DismissToast(u64),
    NoOp,
}

pub fn err_msg(e: JirushError) -> String {
    e.user_message()
}
