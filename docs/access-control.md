# Access control of the servers

The parts server and the project server share one access model: users sign in with a
local account or with a directory (Active Directory, OpenLDAP or another LDAP server),
and what they may do comes from **roles** given to them or their **groups** by
**grants**, per project (project server) or per manufacturer (parts server).

- Rules and their evaluation: `openecraft_parts::access` (shared with the clients)
- Directories and the settings file: `openecraft-auth` (`directory.rs`, `config.rs`)
- Rights and built-in roles: `openecraft_core::collab::{ProjectRight, ProjectRole}` and
  `openecraft_parts::portal::{PartsRight, Role}`

## Remembered project-server sign-ins

In the editor's **Project server** pane, **Keep me signed in** is an explicit,
optional setting for the selected server and account. On Windows, only the account
session token goes into Windows Credential Manager. Passwords are never persisted.
App settings contain only server/account metadata and the opt-in, independently
per account so another editor window cannot disable a different account's sign-in.
The complete server identity includes scheme, host, effective port and base path;
credentials never move to another server. HTTP and HTTPS remain distinct, and this
feature does not change or encrypt the existing transport.

On startup, `GET /api/v1/session` validates the remembered account token and returns
`CurrentAccount { user, access }`, with current rights and no token or password.
Root tokens, anonymous access, invalid and expired account tokens are refused with
401. This request does not renew the token or touch page locks. The account session
currently expires 30 days after sign-in; the separate 90-second idle project session
is unaffected. Older servers without this endpoint require manual sign-in; their
404 does not delete a possibly valid remembered credential. Connection failures
also retain the opt-in for a later retry.

If an account token expires while a shared project is open, signing in again with
the same server and account continues that project through the session recovery
flow. Unsaved edits and undo history remain available; signing in does not mark
them as saved or replace the project with a fresh copy.

**Sign out** removes the remembered credential and asks the server to revoke the
account token after outstanding saves and project closes have been answered.
**Change user** releases the project session and clears the selected user name,
but keeps that account's remembered sign-in for switching back. An open shared
project and its undo history remain as a local recovery copy, including
unsaved changes. Local sign-out works offline; the pane reports separately if the
server session could not be ended or protected storage could not be changed.
OS operations run in order, including deletion after an already-running save;
normal application closing waits for their results. Replies from a previous
server/account selection never restore its identity or replace the open project.
A delayed save confirmation still belongs to the same retained project during
reauthentication; it advances the saved revision without changing the new sign-in.
Background revocation does not disable the next sign-in while waiting for a server.

Invalid-token cleanup compares the rejected token before deleting it. It never
writes a new opt-out: another window may already have remembered a newer sign-in.
Directory logins keep their opt-in under the account name confirmed by the server,
including when the typed name was domain-qualified or a user principal name.

The browser, macOS and Linux currently offer session-only sign-in. Their checkbox
is disabled with an explanation; there is no token/password fallback in local
storage, IndexedDB, ordinary settings or project files. Windows support reuses the
existing OS credential backend also used for EPLAN PATs, with a separate namespace.
These session/platform functions do not change project commands or the plugin API.

The isolated live check is `scripts/test-project-sign-in.ps1` (PowerShell 7,
Windows). It uses a disposable loopback project server, synthetic accounts, its
own metadata folder and unique credential keys, which the test removes afterwards.

## Remembered parts-server sign-ins

The parts pane of the editor and the parts manager have **Remember sign-in** next to
the sign-in fields (on by default, Windows only). After a successful sign-in the
session token of the parts server goes into Windows Credential Manager under the
server's scheme, host, port and path (HTTP and HTTPS stay apart; never the password).
**Sign out** removes it, as does signing in with the box cleared.

- The editor checks the connection when the data portal opens and the parts manager
  at its start: without a token typed in, they use the saved sign-in. A sign-in the
  server refuses (the session ended, `401`) is removed and the check goes on without it.
- The command line and the MCP server use the saved sign-in of the server they talk to
  when neither `--token` nor `OPENECRAFT_TOKEN` gives one, for reading and for changes.
  They never save or remove it.
- The browser keeps sign-ins for the session only (no token in local storage); behind
  Cloudflare Access its own cookie keeps the user signed in.

Code: `openecraft_client::credentials` (`*_sign_in` of `CredentialStore`), the client
of `openecraft-ui` and `cli/src/parts_server.rs`.

## Cloudflare Access (parts server)

The parts server can run behind a [Cloudflare Access](https://developers.cloudflare.com/cloudflare-one/access-controls/)
application, which signs users in with Entra ID or another identity provider. Access
sends every request it lets through with its signed token in `Cf-Access-Jwt-Assertion`
and removes the `Authorization` header of clients that signed in with Access's managed
OAuth, so the server takes the user from that token:

```json
"cloudflare_access": {
  "id": "cf",
  "team_domain": "yourteam.cloudflareaccess.com",
  "audience": ["<Application Audience (AUD) tag>"],
  "groups_claim": "groups"
}
```

| Key | Meaning |
| --- | --- |
| `id` | provider of the accounts and qualifier of their groups (`cf:Engineering`); default `cf` |
| `team_domain` | team domain of Cloudflare Zero Trust; the token's `iss` |
| `audience` | AUD tags of the Access application(s) |
| `groups_claim` | claim under `custom` with the groups (an OIDC claim or SAML attribute configured in the Access application); empty: no groups |
| `title` | shown for the provider (default *Cloudflare Access*) |

- The server checks the token: RS256 signature with the public keys of the team
  (`https://<team_domain>/cdn-cgi/access/certs`, fetched again at most every 30 seconds
  when a token names an unknown key), issuer, audience, `type` `app`, `exp` and `nbf`
  (60 seconds of clock difference). A request with a token that fails is refused with
  `401`; the header `Cf-Access-Authenticated-User-Email` is never trusted.
- The user is the token's email (lower case), for a service token its client id
  (`common_name`). The first request creates the account (provider `cf`, role reader,
  no password); later requests update its groups from the token. Administrators give
  roles and grants as to other users, e.g. the role `editor` to the user
  `anna@example.com` or grants to the group `cf:Engineering`. A name that belongs to a local or directory account
  is refused.
- Access keeps the groups in the token only when they are configured as a claim, and
  cuts the custom claims at about 1 KB: for many groups prefer groups of the server.
- A session or the administrator token of the server still wins when a client sends
  one: on the local network clients reach the server directly and sign in as before.
  A server reached only through Access listens on `127.0.0.1`, so that nobody else
  sends it tokens.
- Behind cloudflared every request comes from `127.0.0.1`: start either server with
  `--trusted-proxy 127.0.0.1` (`trusted_proxies` in the configuration file) so that
  failed sign-ins are counted for the client in `CF-Connecting-IP` (or the last address
  of `X-Forwarded-For`).
- Web pages of other sites cannot change anything for a user of Access: their requests
  (`Sec-Fetch-Site` or `Origin` of another origin) are refused, so that the cookie of
  Access does not act for the user. A proxy that rewrites `Host` (cloudflared's
  `httpHostHeader`, nginx `proxy_set_header Host`) has to be a trusted proxy: its
  `X-Forwarded-Host` then names the host the browser asked for. While `cloudflare_access` is set, nobody registers a
  name with `@`: email addresses are kept for the users of Access.
- The project server takes the same `cloudflare_access` in its access settings. Its
  users of Access get an account without a built-in role, like users of a directory, so
  only grants (e.g. to the group `cf:Engineering`) open projects to them. Its web page
  and a web editor on the same host use the sign-in of the web browser. The desktop
  editor offers *Sign in with Cloudflare Access* in the project server settings when
  Access asks for it and then sends the token of Access with every request (renewed
  in time, kept for this Windows user); on the local network it reaches the server
  directly with the server's own sign-in.
- **Sign-in with Cloudflare Access** (editor, parts manager, `parts_sign_in_access`):
  OpenECraft reads the OAuth metadata Access publishes
  (`/.well-known/oauth-protected-resource`, `/.well-known/oauth-authorization-server`),
  registers itself as a client with a redirect to a port of `127.0.0.1`, opens the
  sign-in page in the web browser (PKCE S256) and exchanges the answer for an access
  token and a refresh token. They are kept in Windows Credential Manager under the
  server's host, port and path (HTTPS only) and renewed shortly before the access token
  expires; a refused renewal removes the sign-in. Every request sends the access token
  as `Authorization: Bearer`, which Access replaces with its token of the user. **Sign
  out** and `parts_sign_out_access` remove it. Code: `openecraft_client::access`.

### Example: parts.example.com with Entra ID

The parts server runs on a Linux host next to cloudflared, which forwards
`https://parts.example.com` to it. Users sign in with their Microsoft 365 accounts.

1. **Identity provider.** In Cloudflare One, under *Settings › Authentication*, add
   [Microsoft Entra ID](https://developers.cloudflare.com/cloudflare-one/integrations/identity-providers/entra-id/)
   (an app registration in Entra with the redirect URL
   `https://<team>.cloudflareaccess.com/cdn-cgi/access/callback`). For groups of the
   token, turn on *Support groups* and add `groups` under *OIDC claims*. The token then
   carries group object ids (`cf:3f2a…`), unless Entra is set to send names.
2. **Tunnel.** Create a [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/)
   on the host with a public hostname `parts.example.com` → `http://127.0.0.1:8090`,
   either in the dashboard or in the
   [configuration file](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/local-management/configuration-file/)
   of a locally managed tunnel:

   ```yaml
   # /etc/cloudflared/config.yml
   tunnel: <tunnel id>
   credentials-file: /etc/cloudflared/<tunnel id>.json
   ingress:
     - hostname: parts.example.com
       service: http://127.0.0.1:8090
     - service: http_status:404
   ```

   One hostname can carry several services: a rule with `path: ^/parts(/|$)` before the
   others sends `https://example.com/parts` to the server, which then runs with
   `base_path = "/parts"`; the clients use the address with the path.
3. **Access application.** Add a
   [self-hosted application](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/self-hosted-public-app/)
   for `parts.example.com` with Entra ID as login method and a policy *Allow* for the
   users or Entra groups who may use the parts server. Copy the application's
   *Application Audience (AUD) tag* from its overview.
4. **Clients other than browsers.** Turn on
   [Managed OAuth](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/managed-oauth/)
   in the application's advanced settings, with *Allow loopback clients*. The editor and
   the parts manager then show **Sign in with Cloudflare Access** when Access asks for a
   sign-in, and the command line and MCP have the tool `parts_sign_in_access`: the web
   browser opens the sign-in with Entra ID, and the sign-in is saved for the Windows user
   in Credential Manager, shared by all of them (see below). Other MCP clients sign in
   with OAuth on their own. Scripts can use a
   [service token](https://developers.cloudflare.com/cloudflare-one/access-controls/service-credentials/service-tokens/)
   with a policy *Service Auth*: they send `CF-Access-Client-Id` and
   `CF-Access-Client-Secret`, and the server's user is the token's client id.
5. **Parts server.** Reached only through Access it listens on the loopback address
   (for the editor on the local network as well, bind `0.0.0.0:8090`: those clients
   sign in with the server's own accounts, and the server warns about it). It trusts
   cloudflared's client address:

   ```toml
   # parts-server.toml
   bind = "127.0.0.1:8090"
   data = "/var/lib/openecraft-parts-server/parts-db.sqlite"
   access = "/var/lib/openecraft-parts-server/parts-db.access.json"
   trusted_proxies = ["127.0.0.1"]
   ```

   and the access settings file names the Access application:

   ```json
   {
     "cloudflare_access": {
       "id": "cf",
       "title": "Microsoft 365",
       "team_domain": "yourteam.cloudflareaccess.com",
       "audience": ["<Application Audience (AUD) tag>"],
       "groups_claim": "groups"
     },
     "grants": [
       { "subject": { "user": "jane@example.com" }, "role": "admin", "scope": "*" },
       { "subject": { "group": "cf:<object id of an Entra group>" }, "role": "editor", "scope": "*" }
     ]
   }
   ```

   The shape of `grants` and the other keys of the file are described in
   [The settings file](#the-settings-file). Restart the server; the log shows
   `sign-in with Cloudflare Access (https://yourteam.cloudflareaccess.com, users as cf:…)`.
6. **Check.** Open `https://parts.example.com` in a browser and sign in with Entra ID:
   the server logs `jane@example.com signed in with Cloudflare Access` at the first
   request, and *Administration › Users* lists the account with provider `cf`.

How Access tokens are checked:
[Validate JWTs](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/validating-json/)
and [Application token](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/application-token/).

Code: `openecraft_auth::cloudflare` (token check) and `parts-server/src/cloudflare.rs`
(accounts).

## Rights and built-in roles

Project server (the scope of a grant is a project name):

| Right | Allows |
| --- | --- |
| `view` | see the project in the list, open it read-only |
| `review` | save review records (comments, markup, approvals) without locks |
| `edit_pages` | lock and change pages |
| `edit_project` | lock and change the project data (page list, devices, parts, settings) |
| `create` | create projects (the scope is the new name) |
| `delete` | delete a project nobody has open |
| `manage_access` | change the grants on the project |
| `administer` | users, roles and all grants (only from grants on `*`) |

| Role | Rights |
| --- | --- |
| `viewer` | view |
| `reviewer` | view, review |
| `editor` | view, review, edit_pages, edit_project, create |
| `manager` | editor + delete, manage_access |
| `admin` | everything |

A signed-in user who creates a project becomes its `manager` (a grant on the new
project), so project owners manage who works on their projects.

Parts server (the scope of a grant is a manufacturer, or one catalog as `catalog:<id>`):

| Right | Allows |
| --- | --- |
| `read` | browse, search, download files, favorites (whole server) |
| `edit_parts` | create and change parts and their files, import |
| `delete_parts` | delete parts |
| `edit_catalogs` | create, change and delete catalogs |
| `administer` | users, roles and grants (whole server) |

Built-in roles: `reader` (read), `manufacturer` and `editor` (read, edit_parts,
delete_parts, edit_catalogs), `admin` (everything). An account's own role still works
as before: a manufacturer user has the manufacturer role on their manufacturer only.

The rights on a part or a catalog are those on its manufacturer together with those on
its catalog (`catalog:siemens`): a grant on a catalog lets users and groups change the
catalog and its parts whatever their manufacturer, and a deny grant on either takes
the right away. Administrators set the grants of a catalog in *Administration ›
Catalogs › Permissions* (`GET` / `PUT /api/v1/catalogs/{id}/grants`); reading stays a
right of the whole server.

## How rights are resolved

1. The account's built-in role (project server: on its projects; none for users that
   came from a directory).
2. Every grant of the policy whose subject matches the user (`{"user": "anna"}`) or one
   of their groups (`{"group": "corp:Engineering"}` of a directory, `{"group":
   "Wiring"}` defined on the parts server). Names and scopes take `*` and `?` wildcards
   and are case insensitive; `{"user": "*"}` is every signed-in user.
3. The role of anonymous requests (`anonymous`), which signed-in users have as well.
4. **Deny grants win:** rights of a grant with `"deny": true` are taken away on its
   scope, whatever the other grants give.

Server-wide rights (`administer`, and `read` on the parts server) only come from
grants on `*`. The server token (`--token`) keeps full access.

## Rights per operation

The editor, the command line and MCP check every change against the rights of the user on the open project, not only
the server's routes: a change of a page needs *Edit pages*, a change of the project data *Edit project data*. Five
rights per function guard the commands of their area: *Edit the library* (`edit_library`: symbols, macros, schemes,
title blocks), *Edit parts* (`edit_parts`), *Generate* (`generate`: report definitions, generated pages), *Release*
(`release`: protection, revision marking, page locks, approval workflow) and *Export* (`export`). Viewers and reviewers have *Export*, editors all but
*Release*, project managers and administrators all. A refused change leaves the project as it was and says which right
is missing (error kind `refused`). A project opened from a file keeps every right; the command line and MCP take the
rights of a role with `--as-role viewer` (it never adds rights).

Everything that leaves the project needs *Export*: exports, prints, previews, reports written to a file, share links,
copies and templates of the project, files put into the vault and libraries published on the parts server, in the
editor, on the command line and in MCP alike. The editor greys out the commands whose right is missing and names the
right in their tooltip.

The command line and MCP open a shared project with the rights the project server grants on it:

```bash
openecraft-cli --project-server http://127.0.0.1:8091 --project-token <token> --project "Plant 1" list_pages
```

`OPENECRAFT_PROJECT_SERVER` and `OPENECRAFT_PROJECT_TOKEN` name the server and the token too, also for the MCP tool
`open_shared_project`. `--as-role` only takes away from what the server grants. Changes are not sent back to the server:
a command that changes the shared project fails, and `save_project` with a path writes a copy.

These checks tell the user early; the project server is what refuses. It checks the rights on the project (view, review,
edit pages, edit project data) with every request, whatever the client does. It does not know the rights per function:
they follow from the rights on the project (who manages its access has all, who edits its pages or data those of an
editor, everybody else *Export*). Nor can it prevent what somebody makes of a project they may view: an export, a print
or a copy comes from the copy on their computer.

## The settings file

`access.json` in the project server's data directory, `<data>.access.json` next to the
parts database (both changeable with `--access <file>`). A missing file means: no
directories, no defined roles or grants; on the parts server anonymous requests may
read (`"anonymous": "reader"`). Administrators change roles, grants and `anonymous`
through the API (`GET|PUT /api/v1/access`), which rewrites the file, and the directories
through `/api/v1/directories` (`GET`, `PUT|DELETE /{id}`, `POST /{id}/test`). The web
pages do so too: the parts server's (*Administration › Access rights*, which also
exports and restores them) and the project server's when it runs with `--web`
(*Administration › Access rights* and *Directories*).

```json
{
  "directories": [
    {
      "id": "corp",
      "title": "Corporate AD",
      "kind": "active_directory",
      "url": "ldaps://dc1.corp.example",
      "base_dn": "DC=corp,DC=example",
      "bind_dn": "CN=svc-openecraft,OU=Service,DC=corp,DC=example",
      "bind_password_env": "OPENECRAFT_LDAP_PASSWORD",
      "nested_groups": true,
      "allowed_groups": ["OpenECraft *"]
    },
    {
      "id": "lab",
      "kind": "ldap",
      "url": "ldap://ldap.lab.example",
      "starttls": true,
      "user_bind": "uid={user},ou=people,dc=lab,dc=example",
      "base_dn": "ou=people,dc=lab,dc=example",
      "group_filter": "(&(objectClass=groupOfNames)(member={dn}))",
      "group_base_dn": "ou=groups,dc=lab,dc=example"
    }
  ],
  "anonymous": "",
  "roles": [
    { "name": "checker", "description": "Checks drawings", "rights": ["view", "review"] }
  ],
  "grants": [
    { "subject": { "group": "corp:Engineering" }, "role": "editor", "scope": "Plant*" },
    { "subject": { "group": "corp:Quality" }, "role": "checker", "scope": "*" },
    { "subject": { "group": "corp:Contractors" }, "role": "viewer", "scope": "Secret*", "deny": true },
    { "subject": { "group": "corp:OpenECraft Admins" }, "role": "admin", "scope": "*" }
  ]
}
```

On the parts server `"registration": true` lets users register themselves as readers
(switched in *Administration › Access rights*; the start option `--registration`
overrides it, see [docs/parts-server.md](parts-server.md)); their accounts wait for the
approval of an administrator unless `"registration_approval": false`.
`"dashboard": false` hides the dashboard of the web page (*Administration ›
Overview*; the start option `--dashboard` overrides it).

### Groups

The parts server keeps groups of users in `groups` (*Administration › Groups*, `GET
/api/v1/groups`, `PUT` / `DELETE /api/v1/groups/{name}`):

```json
"groups": [{ "name": "Wiring", "description": "Panel shop", "members": ["anna", "bob"] }]
```

Members are user names, local users and users of a directory alike (by the name they
sign in with). Grants to `{"group": "Wiring"}` apply to the members next to the groups
of their directory; group names cannot hold `:`, which separates the directory groups.
The groups of a user (*Users*, `groups` of `PUT /api/v1/users/{name}`) are memberships:
saving them adds the user to the named groups (new names become groups) and removes
them from the others. Groups that local accounts named before are turned into groups of
the server at startup. Deleting a group deletes the grants to it, deleting a user their
memberships; names of members cannot be registered, and a change that would leave
nobody who manages users is refused.

### Directories

Administrators set the directories up in *Administration › Directories* too (`GET
/api/v1/directories`, `PUT` / `DELETE /api/v1/directories/{id}`), which shows no
password (an empty password keeps the stored one) and tests the settings: *Test*
connects and binds with the service account, with a user name and password it signs the
user in and shows their groups (`POST /api/v1/directories/{id}/test`).

| Key | Meaning |
| --- | --- |
| `id` | short name; groups appear as `id:group`, users of the directory show it |
| `kind` | `active_directory` (default) or `ldap` |
| `url` | `ldap://…` or `ldaps://…`; `starttls` upgrades `ldap://` |
| `insecure_tls` | accept any certificate (tests only); otherwise the system's CA store is used |
| `bind_dn`, `bind_password` / `bind_password_env` | service account to look users up |
| `user_bind` | without service account: bind name of the user, `{user}@corp.example` or `uid={user},ou=…` |
| `base_dn` | where users are searched |
| `user_filter` | default `(&(objectClass=user)(sAMAccountName={user}))` / `(&(objectClass=person)(uid={user}))` |
| `name_attribute` | account name, default `sAMAccountName` / `uid` |
| `nested_groups` | Active Directory: also groups of groups (`LDAP_MATCHING_RULE_IN_CHAIN`) |
| `group_filter`, `group_base_dn` | search the groups (`{dn}`, `{user}`) instead of reading `memberOf` |
| `allowed_groups` | only members of these groups may sign in (empty: everybody) |
| `timeout_secs` | connection and request timeout (default 10) |

Sign-in tries the local accounts first; a name without local account goes to the
directories in order (or only to the one named in the request's `provider`). The first
directory that knows the user checks the password (a bind as the user; empty passwords
are refused before the directory is asked) and returns the groups. The server keeps an
account for the directory user (no password; groups refreshed at every sign-in), so
administrators see them in the user list and session tokens work as for local users.
A name that already belongs to a local account cannot sign in through a directory.

Passwords of local accounts need at least 8 characters. After 5 failed sign-ins of a
user name (local or directory) from one client address every further attempt of that
name from there waits, 1 s at first and twice as long after every further failure, up
to 5 minutes; after 30 failed sign-ins of a client with any names its attempts wait
the same way. The servers answer `429 Too Many Requests` meanwhile. Others cannot lock
a user out this way; a successful sign-in forgets the failures of the name (not those
of the client), and failures are forgotten after an hour. A name without account takes
as long to refuse as a wrong password, so the answers do not tell which names exist.
Errors of both servers come as `{"error": "…"}`, also for unknown routes and requests
that do not parse.

A session (the token of a sign-in) ends at sign-out, when the password is changed and
30 days after the sign-in; a user keeps at most 20. Sessions stored by earlier versions
have no start and count as ended: their users sign in once more. Requests that change
something are checked before their body is read, so unknown callers cannot make a
server read large bodies; sign-in (and the parts server's search) take at most 64 kB.

Both servers send `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`,
`Referrer-Policy: no-referrer` and a content security policy with every answer. The
user and access files (`users.json`, `access.json`, a JSON parts database) are written
readable for their owner only (Unix). Prefer `bind_password_env` to `bind_password`
(the servers warn about a password in the file) and `OPENECRAFT_TOKEN` /
`OPENECRAFT_PROJECT_TOKEN` or the configuration file to `--token`, which other users of
the machine see in the list of processes. Neither server speaks TLS: put a reverse proxy
with HTTPS in front of a server that is reached over the network.

Values are escaped for LDAP filters and DNs. Keep the service account read-only.

## Clients

- Editor, *Tools › Project server…*: shows the rights on the open project; viewers and
  reviewers cannot change it, project managers edit the grants on it in the *Project
  access* section.
- Parts manager: the user editor shows the directory and groups of a user and edits the
  groups of the server the user is a member of.
- Command line / MCP: `parts_access` (also sets `anonymous`), `parts_grant` (with
  `deny`, or `revoke` to remove grants), `parts_role` (define, change, `delete`),
  `parts_registration` (`enabled`, `approval`), `parts_user_approve` and
  `parts_user_save` with `groups`.
