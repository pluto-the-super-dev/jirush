# Jirush Auth Broker (Zero-Key 1-Click Magic Browser Login)

Deploying this tiny Cloudflare Worker lets any Jirush user sign in with **1 click ("Continue with Atlassian")** without ever seeing or entering a `Client ID`, `Client Secret`, or `API Token`.

## 3-Step Free Deploy

1. In [Atlassian Developer Console](https://developer.atlassian.com/console/myapps/), set your OAuth 2.0 callback URL to:
   ```text
   https://<your-worker>.workers.dev/callback
   ```
2. Set secrets and deploy from `auth-broker/`:
   ```bash
   cd auth-broker
   npx wrangler secret put ATLASSIAN_CLIENT_ID
   npx wrangler secret put ATLASSIAN_CLIENT_SECRET
   npx wrangler deploy
   ```
3. Put the deployed URL into `.env` (or compile-time env `JIRUSH_AUTH_BROKER_URL`):
   ```env
   JIRUSH_AUTH_BROKER_URL=https://<your-worker>.workers.dev
   ```
   After that, clicking **Continue with Atlassian** in Jirush immediately opens the browser and returns straight into the Jirush desktop window via `jirush://` + loopback fallback!
