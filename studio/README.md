# KalaSetu Studio by TPlusPlus

Studio is an optional, single-instance Rust service for managed project copies on Windows. Each deployment trusts one Gitea server and accepts private repositories in selected organizations. Artists sign in through Gitea. There is no Studio password or separate account.

## Prepare Gitea

1. Use Gitea 1.25 or newer with granular OAuth scopes. Create private repositories and grant teams **Code** read or write on specific repositories. Check direct collaborators, organization owners and any teams with all-repository access.
2. Pick a public HTTPS origin such as `https://studio.example.com`. Use a dedicated hostname without a subpath. Gitea must also be accessible over HTTPS at its own origin with a publicly trusted certificate.
3. In Gitea **Settings → Applications**, create a confidential OAuth2 application with the exact redirect URI `https://studio.example.com/callback`. Put its client ID and secret only on your server. Studio uses authorization code with PKCE and requests `read:user read:repository`. See [Gitea OAuth](https://docs.gitea.com/1.25/development/oauth2-provider) and [team permissions](https://docs.gitea.com/usage/access-control/permissions/).
4. Find the numeric Gitea IDs of trusted Studio administrators in Gitea's user administration screen. The allowlist uses immutable IDs, independent of Gitea admin privileges. An administrator sees all enrolled devices. Others see only their own. Organization restrictions apply to enrollment. Anyone with a valid account on this Gitea instance can sign in.

## Deploy

Install Docker Engine with the Compose plugin on a Linux server. From this directory run

```sh
umask 077
cp .env.example .env
openssl rand -hex 32
```

Set `STUDIO_KEY` to that fresh 64-character hex value. Fill in the origins without trailing slashes, OAuth credentials, comma-separated organization names and comma-separated administrator IDs. Keep `.env` private. Use a different key for each deployment. Never use the values from the automated test workflow.

```sh
docker compose config --quiet
docker compose up --build -d --wait
curl -fsS http://127.0.0.1:8787/health
docker compose ps
```

The service listens only on host loopback by default. Terminate TLS with a reverse proxy on that host. For example, a Caddy site block is

```caddy
studio.example.com {
    reverse_proxy 127.0.0.1:8787
}
```

Point DNS to the host, allow HTTPS and preserve the browser's Origin header. Avoid logging cookies, authorization headers, request bodies or callback query strings. Apply request limits at the proxy. Keep OAuth configuration and the public URL identical. The service uses secure cookies, so plain HTTP is only suitable for local health checks. Do not expose port 8787 directly.

Back up the named volume mounted at `/data` and the key separately. Stop the service for a consistent SQLite volume backup including WAL files. Protect backups like credentials. Gitea access and refresh tokens are encrypted with AES-256-GCM under this key. Session cookies expire after one hour and sessions disappear on restart. Signing out ends the web session. Enrolled devices keep checking in using their own Windows Credential Manager secrets.

For upgrades back up first, update the checkout and run `docker compose up --build -d --wait`. Use `docker compose stop` to stop safely. Keep the volume. Restoring an older database can restore previous policies or grants, so review offboarding state before reconnecting clients. Do not reuse a volume for another Gitea instance.

## Artist connection

1. Join the project normally in KalaSetu with your Gitea account. Use its HTTPS clone URL. Open the project you want managed.
2. Visit the Studio site. Sign in with Gitea and approve read access. Enter the exact `organization/repository` and a recognizable device name. Create a connection code.
3. In the desktop sidebar choose **Studio**. Enter the Studio HTTPS address and code within five minutes. Check the project and server in the Windows confirmation. The code works once. Creating a new code invalidates the previous unused one.
4. Use **Settings → Studio** to check access or review pending cleanup even when the project cannot open. Each checkout needs its own enrollment. Sign in on the site again if a Gitea grant has expired or been revoked.

## Operations and limitations

- Studio rechecks Gitea read and write permissions at enrollment and each active check-in. Clients poll about every two minutes while running. The desktop enforces the last successful lease using local time. Offline limits range from five minutes to seven days, defaulting to one day. A shorter limit applies at the next successful check-in. Network failures do not renew access.
- A Studio block applies to an enrolled copy. For a departure, review pending work and reservations first where possible, use **Offboard** in Studio, and separately revoke access through Gitea and your identity provider. Studio invalidates sessions, drops the user's stored OAuth grant, blocks new enrollment and requests cleanup. Re-enabling a user permits fresh enrollment. Existing blocked copies do not automatically reopen.
- A **cleanup request** pauses access. The artist must choose the enrolled folder and confirm locally. KalaSetu checks the enrollment marker, origin, changed and ignored files, stashes, worktrees and commits against locally recorded origin refs. Preserve all work and local backups before cleanup. Close editors. The client uses the Windows Recycle Bin, with no permanent-delete fallback. Declining keeps the copy blocked. Review pending devices separately. A recycled status is a client report and cannot prove erasure. Recycle Bin contents, backups, external copies, credentials and caches may remain.
- Studio does not encrypt checkouts, prevent direct filesystem or Git access, enforce enrollment on unmanaged clones or remotely wipe machines. Windows users control the local client, clock and files. Use managed endpoints or remote desktops for confidential content. The dashboard reports status entries, which may count rename paths separately. It cannot inventory all unpublished work. Use Gitea as the authority for every Git operation.
- The dashboard shows the latest 200 audit events, with the full history retained in SQLite. Events include user IDs, action, time and target. Restrict operator access and define your own retention policy. The log is not tamper-proof. No file contents or local folder paths are sent to Studio.

## Verification

Run `cargo test --locked` here. The tests use loopback HTTP and in-memory SQLite. The Studio Compose workflow also builds the Linux image and checks health, login and restart with dummy settings. Before rollout, try two disposable accounts and a private repository. Verify that an unassigned account cannot enroll, a reader cannot upload and a writer can. Block one device and check the other. Test offline expiry, declining cleanup, a dirty checkout and finally recycling a clean disposable checkout. Verify the device reports and audit trail after a restart.
