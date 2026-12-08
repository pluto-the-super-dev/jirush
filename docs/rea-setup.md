# REA (`morluto/rea`) Skill Setup in Jirush

The `reverse-engineer-anything` skill from [`morluto/rea`](https://github.com/morluto/rea) is installed locally in this workspace under:

- `.agents/skills/reverse-engineer-anything/SKILL.md`
- `.agents/skills/reverse-engineer-anything/references/`

## How It Works Here

- **Jirush Architecture**: Jirush targets the official **Jira Cloud REST API v3** (`POST /rest/api/3/search/jql`, `/rest/api/3/issue`, etc.), **Jira Software Agile REST API v1**, and **Atlassian OAuth 2.0 (3LO)** rather than undocumented private endpoints.
- **Evidence-First Workflows**: Whenever you want to inspect shipped artifacts, HAR network captures, Electron/web bundles, or compiled binaries (for example comparing Jira web behavior or verifying packaged Jirush release binaries), follow `.agents/skills/reverse-engineer-anything/SKILL.md` or use the `craft-anything` MCP tools.

## Optional: Enabling the `rea-agents` MCP Server

This machine currently has **Node.js `v22.19.0`**, while the latest `rea-agents` MCP CLI requires **Node.js `>=22.23.4`** (or `>=24.22.1`).

If you want to run the live `rea-agents` MCP server later:

1. Upgrade Node.js to `22.23.4+` or `24.22.1+` (LTS).
2. From a trusted directory outside the project, run:
   ```bash
   npx rea-agents@latest setup
   ```
3. Restart your coding agent to load the registered MCP server.
