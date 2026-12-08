export interface Env {
  ATLASSIAN_CLIENT_ID: string;
  ATLASSIAN_CLIENT_SECRET: string;
}

const SCOPES = [
  "read:jira-work",
  "write:jira-work",
  "read:jira-user",
  "read:board-scope:jira-software",
  "read:sprint:jira-software",
  "offline_access",
].join(" ");

function toBase64Url(input: string): string {
  const bytes = new TextEncoder().encode(input);
  let binary = "";
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromBase64Url(b64: string): string {
  const padded = b64.replace(/-/g, "+").replace(/_/g, "/") + "==".slice(0, (4 - (b64.length % 4)) % 4);
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return new TextDecoder().decode(bytes);
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (request.method === "GET" && url.pathname === "/login") {
      const clientState = url.searchParams.get("state") ?? "";
      const port = url.searchParams.get("port") ?? "41820";
      const scheme = url.searchParams.get("scheme") ?? "jirush";
      const packedState = toBase64Url(JSON.stringify({ state: clientState, port, scheme }));

      const authUrl = new URL("https://auth.atlassian.com/authorize");
      authUrl.searchParams.set("audience", "api.atlassian.com");
      authUrl.searchParams.set("client_id", env.ATLASSIAN_CLIENT_ID);
      authUrl.searchParams.set("scope", SCOPES);
      authUrl.searchParams.set("redirect_uri", `${url.origin}/callback`);
      authUrl.searchParams.set("state", packedState);
      authUrl.searchParams.set("response_type", "code");
      authUrl.searchParams.set("prompt", "consent");

      return Response.redirect(authUrl.toString(), 302);
    }

    if (request.method === "GET" && url.pathname === "/callback") {
      const code = url.searchParams.get("code");
      const packedState = url.searchParams.get("state") ?? "";
      const err = url.searchParams.get("error_description") || url.searchParams.get("error");

      if (err || !code) {
        return new Response(renderHtml(false, err ?? "Missing authorization code.", "", ""), {
          status: 400,
          headers: { "Content-Type": "text/html; charset=utf-8" },
        });
      }

      let meta = { state: "", port: "41820", scheme: "jirush" };
      try {
        meta = JSON.parse(fromBase64Url(packedState));
      } catch {
        return new Response(renderHtml(false, "Invalid state.", "", ""), {
          status: 400,
          headers: { "Content-Type": "text/html; charset=utf-8" },
        });
      }

      const tokenRes = await fetch("https://auth.atlassian.com/oauth/token", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          grant_type: "authorization_code",
          client_id: env.ATLASSIAN_CLIENT_ID,
          client_secret: env.ATLASSIAN_CLIENT_SECRET,
          code,
          redirect_uri: `${url.origin}/callback`,
        }),
      });

      if (!tokenRes.ok) {
        const txt = await tokenRes.text();
        return new Response(renderHtml(false, `Token exchange failed: ${txt}`, "", ""), {
          status: 502,
          headers: { "Content-Type": "text/html; charset=utf-8" },
        });
      }

      const tokens = (await tokenRes.json()) as {
        access_token: string;
        refresh_token?: string;
        expires_in?: number;
      };

      const payloadB64 = toBase64Url(
        JSON.stringify({
          access_token: tokens.access_token,
          refresh_token: tokens.refresh_token ?? "",
          expires_in: tokens.expires_in ?? 3600,
        }),
      );

      const deepLink = `${meta.scheme}://auth/callback?payload=${encodeURIComponent(payloadB64)}&state=${encodeURIComponent(meta.state)}`;
      const localFallback = `http://127.0.0.1:${meta.port}/broker-callback?payload=${encodeURIComponent(payloadB64)}&state=${encodeURIComponent(meta.state)}`;

      return new Response(
        renderHtml(true, "You are signed in! Returning to Jirush...", deepLink, localFallback),
        { headers: { "Content-Type": "text/html; charset=utf-8" } },
      );
    }

    if (request.method === "POST" && url.pathname === "/refresh") {
      const body = (await request.json()) as { refresh_token?: string };
      if (!body.refresh_token) {
        return Response.json({ error: "missing refresh_token" }, { status: 400 });
      }

      const tokenRes = await fetch("https://auth.atlassian.com/oauth/token", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          grant_type: "refresh_token",
          client_id: env.ATLASSIAN_CLIENT_ID,
          client_secret: env.ATLASSIAN_CLIENT_SECRET,
          refresh_token: body.refresh_token,
        }),
      });

      const txt = await tokenRes.text();
      return new Response(txt, {
        status: tokenRes.status,
        headers: { "Content-Type": "application/json" },
      });
    }

    return new Response("Jirush Auth Broker OK", { status: 200 });
  },
};

function renderHtml(ok: boolean, message: string, deepLink: string, localFallback: string): string {
  const badgeBg = ok ? "#DCFFF1" : "#FFECEB";
  const badgeFg = ok ? "#216E4E" : "#AE2E24";
  const badgeText = ok ? "CONNECTED" : "FAILED";
  const script = ok
    ? `<script>
(function(){
  fetch(${JSON.stringify(localFallback)}, { mode: "no-cors" }).catch(function(){});
  setTimeout(function(){ window.location.href = ${JSON.stringify(deepLink)}; }, 120);
})();
</script>`
    : "";
  const buttons = ok
    ? `<a class="btn" href="${deepLink}">Open Jirush App</a>
       <div style="margin-top:12px"><a class="sub" href="${localFallback}">Or use local callback fallback</a></div>`
    : "";

  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Jirush — Atlassian Auth</title>
<style>
body{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;background:#F7F8F9;color:#172B4D;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;}
.card{background:#fff;border:1px solid #DCDFE4;border-radius:8px;padding:32px;max-width:420px;text-align:center;box-shadow:0 4px 12px rgba(9,30,66,.08);}
.badge{display:inline-block;padding:3px 8px;border-radius:3px;font-size:11px;font-weight:700;background:${badgeBg};color:${badgeFg};margin-bottom:16px;}
h1{font-size:20px;margin:0 0 10px;}
p{font-size:14px;color:#44546F;line-height:1.5;margin:0 0 18px;}
.btn{display:inline-block;background:#0C66E4;color:#fff;text-decoration:none;font-weight:600;font-size:14px;padding:10px 18px;border-radius:4px;}
.btn:hover{background:#0055CC;}
.sub{font-size:12px;color:#0C66E4;text-decoration:none;}
</style>${script}</head><body><div class="card"><span class="badge">${badgeText}</span><h1>Jirush Desktop</h1><p>${message}</p>${buttons}</div></body></html>`;
}
