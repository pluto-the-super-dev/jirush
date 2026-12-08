<div align="center">
  <img src="assets/jirush-logo.png" alt="Jirush Logo" width="96" />
  <h1>Jirush</h1>
  <p>A fast, native, cross-platform <strong>Atlassian Jira Desktop Client</strong> for <strong>Windows, Linux, and macOS</strong> built in <strong>100% pure Rust</strong> (<code>iced 0.14</code> + <code>wgpu</code> / <code>tiny-skia</code>, <code>reqwest</code>, <code>keyring</code>, <code>redb</code>).</p>
</div>

Designed to mirror the modern **Jira Cloud Web (Atlassian Design System)** layout and workflows with instant local caching, zero Electron/Chromium overhead, and secure OS keychain session storage.

## Key Features

- **Cross-Platform Pure Rust**: Native binaries for Windows, Linux, and macOS (`wgpu` GPU rendering with `tiny-skia` software fallback).
- **Dual Atlassian Authentication**:
  - **OAuth 2.0 (3LO Browser Login)**: Local loopback callback (`http://127.0.0.1:41820/callback`), multi-site Cloud selection, and **single-flight rotating refresh token** protection.
  - **API Token (Quick Connect)**: Immediate login using Site URL, Email, and Atlassian API Token (`id.atlassian.com`).
  - Credentials are stored in your native OS keychain (Windows Credential Manager, macOS Keychain, Linux Secret Service).
- **Official Jira Cloud REST API v3 & Agile API v1**:
  - Uses `POST /rest/api/3/search/jql` with cursor `nextPageToken` pagination.
  - Supports Boards & Active Sprints (with automatic `statusCategory` Kanban fallback for projects without Agile boards).
- **New Jira Web UI Experience**:
  - Global top bar (`+ Create`, `Ctrl+K` Command Palette, Site Switcher, Light/Dark ADS theme toggle, Account menu).
  - Collapsible project sidebar (`For you`, `Recent`, `All open issues`, project filter, Board / List switcher).
  - Horizontal Kanban / Active Sprint board and high-density JQL Issue List table.
  - Seamless right-hand **Issue Detail Split Panel** with native **Atlassian Document Format (ADF)** rendering, Markdown -> ADF editing & comments, live status transitions, assignee search, priority, and labels.
- **Instant Local Cache (`redb`)**: Stale-while-revalidate startup with zero C/SQLite dependencies.

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` / `Cmd+K` | Open Command Palette (search issues, projects, actions) |
| `C` | Open Create Issue modal |
| `Ctrl+R` / `Cmd+R` | Refresh projects, boards, and issues |
| `Esc` | Close active modal, menu, or Issue Detail panel |

## Running Locally

### Windows (PowerShell)

If you are using the `x86_64-pc-windows-gnu` toolchain without Visual Studio/MinGW globally on `PATH`, use the helper script:

```powershell
.\scripts\run-windows.ps1 -Debug
# or release build:
.\scripts\run-windows.ps1
```

### Linux (Ubuntu/Debian)

Install runtime/build dev headers for Wayland/X11/Secret Service:

```bash
sudo apt-get install -y pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libdbus-1-dev libvulkan-dev
cargo run --release -p jirush-app
```

### macOS

```bash
cargo run --release -p jirush-app
```

## 1-Click Magic Browser Login (`jirush://` + Loopback Fallback)

Jirush supports **1-click browser login** without making users re-enter API keys or OAuth secrets:

1. **Zero-Key Auth Broker (Recommended for Teams/Distribution)**:
   - Deploy the included Cloudflare Worker in [`auth-broker/`](auth-broker/README.md) (free tier).
   - Set `JIRUSH_AUTH_BROKER_URL=https://<your-worker>.workers.dev` in `.env` (see [`.env.example`](.env.example)) or once in **More sign-in options -> Browser Auth Setup**.
   - Clicking **Continue with Atlassian** opens your browser, authenticates via Atlassian OAuth 2.0, and automatically returns focus to Jirush via `jirush://` custom URL scheme + local loopback fallback.
2. **One-Time Direct OAuth 2.0 (3LO)**:
   - Create an **OAuth 2.0 integration** at [Atlassian Developer Console](https://developer.atlassian.com/console/myapps/) with callback URL `http://127.0.0.1:41820/callback` and permissions `read:jira-work`, `write:jira-work`, `read:jira-user`, `read:board-scope:jira-software`, `read:sprint:jira-software`.
   - Put `JIRUSH_OAUTH_CLIENT_ID` & `JIRUSH_OAUTH_CLIENT_SECRET` in `.env` (or paste once in **Browser Auth Setup** — Jirush saves the secret securely in your OS Keychain so future logins are 1 click!).
3. **API Token (No OAuth App Setup)**:
   - Expand **More sign-in options -> API Token** to connect immediately with Site URL + Email + API Token.

## REA (`morluto/rea`) Skill

The `reverse-engineer-anything` skill from `morluto/rea` is installed in `.agents/skills/reverse-engineer-anything/`. See [`docs/rea-setup.md`](docs/rea-setup.md) for usage and optional MCP setup notes.
