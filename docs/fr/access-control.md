# Contrôle d'accès des serveurs

Le serveur d'articles et le serveur de projets partagent un même modèle d'accès : les
utilisateurs se connectent avec un compte local ou avec un annuaire (Active Directory,
OpenLDAP ou un autre serveur LDAP), et ce qu'ils peuvent faire vient de **rôles** qui leur
sont donnés, à eux ou à leurs **groupes**, par des **attributions**, par projet (serveur de
projets) ou par fabricant (serveur d'articles).

- Règles et leur évaluation : `openecraft_parts::access` (partagé avec les clients)
- Annuaires et fichier de paramètres : `openecraft-auth` (`directory.rs`, `config.rs`)
- Droits et rôles intégrés : `openecraft_core::collab::{ProjectRight, ProjectRole}` et
  `openecraft_parts::portal::{PartsRight, Role}`

## Connexions mémorisées au serveur de projets

Dans le volet **Serveur de projets** de l'éditeur, **Rester connecté** est un réglage
explicite et facultatif pour le serveur et le compte sélectionnés. Sous Windows, seul le
jeton de session du compte va dans le Gestionnaire d'identification de Windows. Les mots de
passe ne sont jamais conservés. Les paramètres de l'application ne contiennent que les
métadonnées du serveur/du compte et le choix explicite, indépendamment pour chaque compte,
de sorte qu'une autre fenêtre de l'éditeur ne peut pas désactiver la connexion d'un autre
compte. L'identité complète du serveur comprend le schéma, l'hôte, le port effectif et le
chemin de base ; les identifiants ne passent jamais à un autre serveur. HTTP et HTTPS
restent distincts, et cette fonction ne modifie ni ne chiffre le transport existant.

Au démarrage, `GET /api/v1/session` valide le jeton de compte mémorisé et renvoie
`CurrentAccount { user, access }`, avec les droits actuels et sans jeton ni mot de passe.
Les jetons racine, l'accès anonyme et les jetons de compte invalides ou expirés sont refusés avec
401. Cette requête ne renouvelle pas le jeton et ne touche pas aux verrous de pages. La
session de compte expire actuellement 30 jours après la connexion ; la session de projet
distincte, inactive après 90 secondes, n'est pas concernée. Les serveurs plus anciens sans
ce point d'accès demandent une connexion manuelle ; leur 404 ne supprime pas un identifiant
mémorisé peut-être valide. Les échecs de connexion au serveur conservent aussi le choix
explicite pour un nouvel essai ultérieur.

Si un jeton de compte expire pendant qu'un projet partagé est ouvert, se reconnecter avec
le même serveur et le même compte poursuit ce projet par le processus de récupération de
session. Les modifications non enregistrées et l'historique d'annulation restent
disponibles ; la connexion ne les marque pas comme enregistrées et ne remplace pas le
projet par une nouvelle copie.

**Se déconnecter** retire l'identifiant mémorisé et demande au serveur de révoquer le
jeton de compte une fois que les enregistrements et les fermetures de projets en attente
ont reçu leur réponse.
**Changer d'utilisateur…** libère la session de projet et efface le nom d'utilisateur
sélectionné, mais garde la connexion mémorisée de ce compte pour y revenir. Un projet
partagé ouvert et son historique d'annulation restent comme copie de récupération locale, y
compris les modifications non enregistrées. La déconnexion locale fonctionne hors ligne ;
le volet signale à part si la session du serveur n'a pas pu être terminée ou si le stockage
protégé n'a pas pu être modifié.
Les opérations du système d'exploitation s'exécutent dans l'ordre, y compris la suppression
après un enregistrement déjà en cours ; la fermeture normale de l'application attend leurs
résultats. Les réponses d'une sélection précédente de serveur/de compte ne rétablissent
jamais son identité et ne remplacent jamais le projet ouvert.
Une confirmation d'enregistrement retardée appartient toujours au même projet conservé
pendant la réauthentification ; elle fait avancer la révision enregistrée sans changer la
nouvelle connexion.
La révocation en arrière-plan ne désactive pas la connexion suivante pendant l'attente d'un
serveur.

Le nettoyage d'un jeton invalide compare le jeton rejeté avant de le supprimer. Il n'écrit
jamais un nouveau refus : une autre fenêtre peut déjà avoir mémorisé une connexion plus
récente. Les connexions par annuaire gardent leur choix explicite sous le nom de compte
confirmé par le serveur, y compris lorsque le nom saisi était qualifié par un domaine ou
était un nom d'utilisateur principal.

Le navigateur, macOS et Linux n'offrent actuellement qu'une connexion limitée à la session.
Leur case à cocher est désactivée avec une explication ; il n'y a pas de repli par
jeton/mot de passe dans le stockage local, IndexedDB, les paramètres ordinaires ou les
fichiers de projet. La prise en charge de Windows réutilise le service d'identifiants
existant du système d'exploitation, utilisé aussi pour les PAT EPLAN, avec un espace de
noms séparé. Ces fonctions de session/de plateforme ne modifient ni les commandes de projet
ni l'API des plugins.

Le contrôle isolé en conditions réelles est `scripts/test-project-sign-in.ps1`
(PowerShell 7, Windows). Il utilise un serveur de projets jetable en boucle locale, des
comptes synthétiques, son propre dossier de métadonnées et des clés d'identifiants uniques,
que le test retire ensuite.

## Connexions mémorisées au serveur d'articles

Le volet des articles de l'éditeur et le gestionnaire d'articles ont **Mémoriser la
connexion** à côté des champs de connexion (activé par défaut, Windows seulement). Après une
connexion réussie, le jeton de session du serveur d'articles va dans le Gestionnaire
d'identification de Windows sous le schéma, l'hôte, le port et le chemin du serveur (HTTP et
HTTPS restent distincts ; jamais le mot de passe). **Se déconnecter** le retire, tout comme
une connexion avec la case décochée.

- L'éditeur contrôle la connexion à l'ouverture du portail de données et le gestionnaire
  d'articles à son démarrage : sans jeton saisi, ils utilisent la connexion mémorisée. Une
  connexion que le serveur refuse (la session a pris fin, `401`) est retirée et le contrôle
  continue sans elle.
- La ligne de commande et le serveur MCP utilisent la connexion mémorisée du serveur auquel
  ils s'adressent lorsque ni `--token` ni `OPENECRAFT_TOKEN` n'en donne une, pour la lecture
  comme pour les modifications. Ils ne la mémorisent ni ne la retirent jamais.
- Le navigateur ne garde les connexions que pour la session (aucun jeton dans le stockage
  local) ; derrière Cloudflare Access, son propre cookie garde l'utilisateur connecté.

Code : `openecraft_client::credentials` (`*_sign_in` de `CredentialStore`), le client
de `openecraft-ui` et `cli/src/parts_server.rs`.

## Cloudflare Access (serveur d'articles)

Le serveur d'articles peut fonctionner derrière une application [Cloudflare Access](https://developers.cloudflare.com/cloudflare-one/access-controls/),
qui connecte les utilisateurs avec Entra ID ou un autre fournisseur d'identité. Access
envoie chaque requête qu'il laisse passer avec son jeton signé dans `Cf-Access-Jwt-Assertion`
et retire l'en-tête `Authorization` des clients qui se sont connectés avec l'OAuth géré
d'Access, de sorte que le serveur prend l'utilisateur de ce jeton :

```json
"cloudflare_access": {
  "id": "cf",
  "team_domain": "yourteam.cloudflareaccess.com",
  "audience": ["<Application Audience (AUD) tag>"],
  "groups_claim": "groups"
}
```

| Clé | Signification |
| --- | --- |
| `id` | fournisseur des comptes et qualificatif de leurs groupes (`cf:Engineering`) ; `cf` par défaut |
| `team_domain` | domaine d'équipe de Cloudflare Zero Trust ; le `iss` du jeton |
| `audience` | étiquettes AUD de la ou des applications Access |
| `groups_claim` | revendication sous `custom` contenant les groupes (une revendication OIDC ou un attribut SAML configuré dans l'application Access) ; vide : pas de groupes |
| `title` | affiché pour le fournisseur (*Cloudflare Access* par défaut) |

- Le serveur contrôle le jeton : signature RS256 avec les clés publiques de l'équipe
  (`https://<team_domain>/cdn-cgi/access/certs`, récupérées de nouveau au plus toutes les
  30 secondes lorsqu'un jeton nomme une clé inconnue), émetteur, audience, `type` `app`,
  `exp` et `nbf` (60 secondes d'écart d'horloge). Une requête dont le jeton échoue est
  refusée avec `401` ; l'en-tête `Cf-Access-Authenticated-User-Email` n'est jamais tenu
  pour fiable.
- L'utilisateur est l'adresse e-mail du jeton (en minuscules), pour un jeton de service son
  identifiant client (`common_name`). La première requête crée le compte (fournisseur `cf`,
  rôle lecteur, pas de mot de passe) ; les requêtes suivantes actualisent ses groupes depuis
  le jeton. Les administrateurs donnent des rôles et des attributions comme aux autres
  utilisateurs, par exemple le rôle `editor` à l'utilisateur `anna@example.com` ou des
  attributions au groupe `cf:Engineering`. Un nom qui appartient à un compte local ou
  d'annuaire est refusé.
- Access ne garde les groupes dans le jeton que s'ils sont configurés comme revendication,
  et coupe les revendications personnalisées à environ 1 Ko : pour de nombreux groupes,
  préférez les groupes du serveur.
- Une session ou le jeton administrateur du serveur l'emporte toujours lorsqu'un client en
  envoie un : sur le réseau local, les clients atteignent le serveur directement et se
  connectent comme avant. Un serveur atteint seulement par Access écoute sur `127.0.0.1`,
  de sorte que personne d'autre ne lui envoie de jetons.
- Derrière cloudflared, chaque requête vient de `127.0.0.1` : démarrez chacun des serveurs avec
  `--trusted-proxy 127.0.0.1` (`trusted_proxies` dans le fichier de configuration) pour que
  les connexions échouées soient comptées pour le client de `CF-Connecting-IP` (ou la
  dernière adresse de `X-Forwarded-For`).
- Les pages web d'autres sites ne peuvent rien modifier pour un utilisateur d'Access :
  leurs requêtes (`Sec-Fetch-Site` ou `Origin` d'une autre origine) sont refusées, afin
  que le cookie d'Access n'agisse pas pour l'utilisateur. Un proxy qui réécrit `Host`
  (`httpHostHeader` de cloudflared, `proxy_set_header Host` de nginx) doit être un proxy
  de confiance : son `X-Forwarded-Host` nomme alors l'hôte demandé par le navigateur.
  Tant que `cloudflare_access` est
  défini, personne n'enregistre de nom avec `@` : les adresses e-mail sont réservées aux
  utilisateurs d'Access.
- Le serveur de projets prend le même `cloudflare_access` dans ses réglages d'accès. Ses
  utilisateurs d'Access reçoivent un compte sans rôle intégré, comme les utilisateurs
  d'un annuaire : seules des attributions (p. ex. au groupe `cf:Engineering`) leur
  ouvrent des projets. Sa page web et un éditeur web sur le même hôte utilisent la
  connexion du navigateur. L'éditeur de bureau propose *Se connecter avec Cloudflare
  Access* dans les réglages du serveur de projets quand Access le demande, puis envoie
  le jeton d'Access avec chaque requête (renouvelé à temps, gardé pour cet utilisateur
  Windows) ; sur le réseau local, il atteint le serveur directement avec la connexion
  propre au serveur.
- **Connexion avec Cloudflare Access** (éditeur, gestionnaire d'articles,
  `parts_sign_in_access`) : OpenECraft lit les métadonnées OAuth publiées par Access
  (`/.well-known/oauth-protected-resource`, `/.well-known/oauth-authorization-server`),
  s'enregistre comme client avec une redirection vers un port de `127.0.0.1`, ouvre la
  page de connexion dans le navigateur web (PKCE S256) et échange la réponse contre un
  jeton d'accès et un jeton d'actualisation. Ils sont conservés dans le Gestionnaire
  d'identification Windows sous l'hôte, le port et le chemin du serveur (HTTPS seulement)
  et renouvelés peu avant l'expiration du jeton d'accès ; un renouvellement refusé
  supprime la connexion. Chaque requête envoie le jeton d'accès comme
  `Authorization: Bearer`, qu'Access remplace par son jeton de l'utilisateur.
  **Se déconnecter** et `parts_sign_out_access` la suppriment. Code :
  `openecraft_client::access`.

### Exemple : parts.example.com avec Entra ID

Le serveur d'articles fonctionne sur un hôte Linux à côté de cloudflared, qui lui transmet
`https://parts.example.com`. Les utilisateurs se connectent avec leurs comptes Microsoft 365.

1. **Fournisseur d'identité.** Dans Cloudflare One, sous *Settings › Authentication*,
   ajoutez [Microsoft Entra ID](https://developers.cloudflare.com/cloudflare-one/integrations/identity-providers/entra-id/)
   (un enregistrement d'application dans Entra avec l'URL de redirection
   `https://<team>.cloudflareaccess.com/cdn-cgi/access/callback`). Pour les groupes du
   jeton, activez *Support groups* et ajoutez `groups` sous *OIDC claims*. Le jeton porte
   alors les identifiants d'objet des groupes (`cf:3f2a…`), sauf si Entra est réglé pour
   envoyer les noms.
2. **Tunnel.** Créez un [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/)
   sur l'hôte avec un nom d'hôte public `parts.example.com` → `http://127.0.0.1:8090`,
   soit dans le tableau de bord, soit dans le
   [fichier de configuration](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/local-management/configuration-file/)
   d'un tunnel géré localement :

   ```yaml
   # /etc/cloudflared/config.yml
   tunnel: <tunnel id>
   credentials-file: /etc/cloudflared/<tunnel id>.json
   ingress:
     - hostname: parts.example.com
       service: http://127.0.0.1:8090
     - service: http_status:404
   ```

   Un même nom d'hôte peut porter plusieurs services : une règle avec
   `path: ^/parts(/|$)` placée avant les autres envoie `https://example.com/parts` au
   serveur, qui tourne alors avec `base_path = "/parts"` ; les clients utilisent
   l'adresse avec le chemin.
3. **Application Access.** Ajoutez une
   [application auto-hébergée](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/self-hosted-public-app/)
   pour `parts.example.com` avec Entra ID comme méthode de connexion et une politique
   *Allow* pour les utilisateurs ou les groupes Entra qui peuvent utiliser le serveur
   d'articles. Copiez l'*Application Audience (AUD) tag* de l'application depuis sa vue
   d'ensemble.
4. **Clients autres que les navigateurs.** Activez l'[OAuth géré](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/managed-oauth/)
   dans les paramètres avancés de l'application, avec *Allow loopback clients*. L'éditeur
   et le gestionnaire d'articles affichent alors **Se connecter avec Cloudflare Access**
   quand Access demande une connexion, et la ligne de commande et MCP ont l'outil
   `parts_sign_in_access` : le navigateur web ouvre la connexion avec Entra ID, et la
   connexion est enregistrée pour l'utilisateur Windows dans le Gestionnaire
   d'identification, partagée par tous (voir ci-dessous). Les autres clients MCP se
   connectent eux-mêmes avec OAuth. Les scripts peuvent utiliser un
   [jeton de service](https://developers.cloudflare.com/cloudflare-one/access-controls/service-credentials/service-tokens/)
   avec une politique *Service Auth* : ils envoient `CF-Access-Client-Id` et
   `CF-Access-Client-Secret`, et l'utilisateur du serveur est l'identifiant client du
   jeton.
5. **Serveur d'articles.** Atteint seulement par Access, il écoute sur l'adresse de boucle
   locale (pour l'éditeur sur le réseau local aussi, liez `0.0.0.0:8090` : ces clients se
   connectent avec les comptes propres du serveur, et le serveur en avertit). Il fait
   confiance à l'adresse de client de cloudflared :

   ```toml
   # parts-server.toml
   bind = "127.0.0.1:8090"
   data = "/var/lib/openecraft-parts-server/parts-db.sqlite"
   access = "/var/lib/openecraft-parts-server/parts-db.access.json"
   trusted_proxies = ["127.0.0.1"]
   ```

   et le fichier des paramètres d'accès nomme l'application Access :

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

   La forme de `grants` et les autres clés du fichier sont décrites dans
   [Le fichier de paramètres](#le-fichier-de-paramètres). Redémarrez le serveur ; le
   journal affiche
   `sign-in with Cloudflare Access (https://yourteam.cloudflareaccess.com, users as cf:…)`.
6. **Contrôle.** Ouvrez `https://parts.example.com` dans un navigateur et connectez-vous
   avec Entra ID : le serveur journalise `jane@example.com signed in with Cloudflare Access`
   à la première requête, et *Administration › Utilisateurs* liste le compte avec le
   fournisseur `cf`.

Comment les jetons Access sont contrôlés :
[Validate JWTs](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/validating-json/)
et [Application token](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/application-token/).

Code : `openecraft_auth::cloudflare` (contrôle du jeton) et `parts-server/src/cloudflare.rs`
(comptes).

## Droits et rôles intégrés

Serveur de projets (la portée d'une attribution est un nom de projet) :

| Droit | Permet |
| --- | --- |
| `view` | voir le projet dans la liste, l'ouvrir en lecture seule |
| `review` | enregistrer des notes de révision (commentaires, annotations, approbations) sans verrous |
| `edit_pages` | verrouiller et modifier des pages |
| `edit_project` | verrouiller et modifier les données du projet (liste des pages, appareils, articles, paramètres) |
| `create` | créer des projets (la portée est le nouveau nom) |
| `delete` | supprimer un projet que personne n'a ouvert |
| `manage_access` | modifier les attributions sur le projet |
| `administer` | utilisateurs, rôles et toutes les attributions (seulement par des attributions sur `*`) |

| Rôle | Droits |
| --- | --- |
| `viewer` | view |
| `reviewer` | view, review |
| `editor` | view, review, edit_pages, edit_project, create |
| `manager` | editor + delete, manage_access |
| `admin` | tout |

Un utilisateur connecté qui crée un projet en devient le `manager` (une attribution sur le
nouveau projet) : les propriétaires de projets gèrent ainsi qui travaille sur leurs projets.

Serveur d'articles (la portée d'une attribution est un fabricant, ou un catalogue comme `catalog:<id>`) :

| Droit | Permet |
| --- | --- |
| `read` | parcourir, rechercher, télécharger des fichiers, favoris (tout le serveur) |
| `edit_parts` | créer et modifier des articles et leurs fichiers, importer |
| `delete_parts` | supprimer des articles |
| `edit_catalogs` | créer, modifier et supprimer des catalogues |
| `administer` | utilisateurs, rôles et attributions (tout le serveur) |

Rôles intégrés : `reader` (read), `manufacturer` et `editor` (read, edit_parts,
delete_parts, edit_catalogs), `admin` (tout). Le rôle propre d'un compte fonctionne toujours
comme auparavant : un utilisateur fabricant n'a le rôle de fabricant que sur son fabricant.

Les droits sur un article ou un catalogue sont ceux sur son fabricant réunis à ceux sur son
catalogue (`catalog:siemens`) : une attribution sur un catalogue permet à des utilisateurs
et à des groupes de modifier le catalogue et ses articles quel que soit leur fabricant, et
une attribution de refus sur l'un ou l'autre retire le droit. Les administrateurs règlent
les attributions d'un catalogue dans *Administration › Catalogues › Autorisations* (`GET` /
`PUT /api/v1/catalogs/{id}/grants`) ; la lecture reste un droit de tout le serveur.

## Comment les droits sont résolus

1. Le rôle intégré du compte (serveur de projets : sur ses projets ; aucun pour les
   utilisateurs venus d'un annuaire).
2. Chaque attribution de la politique dont le sujet correspond à l'utilisateur
   (`{"user": "anna"}`) ou à l'un de ses groupes (`{"group": "corp:Engineering"}` d'un
   annuaire, `{"group": "Wiring"}` défini sur le serveur d'articles). Les noms et les
   portées acceptent les caractères génériques `*` et `?` et ne tiennent pas compte de la
   casse ; `{"user": "*"}` désigne tout utilisateur connecté.
3. Le rôle des requêtes anonymes (`anonymous`), que les utilisateurs connectés ont aussi.
4. **Les attributions de refus l'emportent :** les droits d'une attribution avec
   `"deny": true` sont retirés sur sa portée, quoi que donnent les autres attributions.

Les droits à l'échelle du serveur (`administer`, et `read` sur le serveur d'articles) ne
viennent que d'attributions sur `*`. Le jeton du serveur (`--token`) garde un accès complet.

## Droits par opération

L'éditeur, la ligne de commande et MCP vérifient chaque modification par rapport aux droits de l'utilisateur sur le
projet ouvert, pas seulement les routes du serveur : une modification d'une page demande *Modifier les pages*, une
modification des données du projet *Modifier les données du projet*. Cinq droits par fonction protègent les commandes
de leur domaine : *Modifier la bibliothèque* (`edit_library` : symboles, macros, schémas, cartouches), *Modifier les
articles* (`edit_parts`), *Générer* (`generate` : définitions de rapports, pages générées), *Diffuser* (`release` :
protection, marquage des révisions, verrouillage des pages, circuit d'approbation) et *Export* (`export`). Les lecteurs et les réviseurs ont *Export*, les éditeurs
tous sauf *Diffuser*, les chefs de projet et les administrateurs tous. Une modification refusée laisse le projet tel
qu'il était et nomme le droit manquant (type d'erreur `refused`). Un projet ouvert depuis un fichier garde tous les
droits ; la ligne de commande et MCP prennent les droits d'un rôle avec `--as-role viewer` (il n'ajoute jamais de
droits).

Tout ce qui quitte le projet demande *Export* : exports, impressions, aperçus, rapports écrits dans un fichier, liens de
partage, copies et modèles du projet, fichiers déposés dans le coffre et bibliothèques publiées sur le serveur
d'articles, dans l'éditeur, en ligne de commande et dans MCP de la même façon. L'éditeur grise les commandes dont le
droit manque et nomme ce droit dans leur infobulle.

La ligne de commande et MCP ouvrent un projet partagé avec les droits que le serveur de projets y accorde :

```bash
openecraft-cli --project-server http://127.0.0.1:8091 --project-token <token> --project "Plant 1" list_pages
```

`OPENECRAFT_PROJECT_SERVER` et `OPENECRAFT_PROJECT_TOKEN` indiquent aussi le serveur et le jeton, également pour l'outil
MCP `open_shared_project`. `--as-role` ne fait que retirer à ce que le serveur accorde. Les modifications ne sont pas
renvoyées au serveur : une commande qui modifie le projet partagé échoue, et `save_project` avec un chemin écrit une
copie.

Ces vérifications informent l'utilisateur tôt ; c'est le serveur de projets qui refuse. Il vérifie les droits sur le
projet (voir, réviser, modifier les pages, modifier les données du projet) à chaque requête, quoi que fasse le
programme. Il ne connaît pas les droits par fonction : ils découlent des droits sur le projet (qui gère l'accès les a
tous, qui modifie les pages ou les données a ceux d'un éditeur, tous les autres *Export*). Il ne peut pas non plus
empêcher ce que quelqu'un fait d'un projet qu'il peut voir : un export, une impression ou une copie vient de la copie
sur son ordinateur.

## Le fichier de paramètres

`access.json` dans le répertoire de données du serveur de projets, `<data>.access.json` à
côté de la base de données d'articles (tous deux modifiables avec `--access <file>`). Un
fichier manquant signifie : pas d'annuaires, pas de rôles définis ni d'attributions ; sur le
serveur d'articles, les requêtes anonymes peuvent lire (`"anonymous": "reader"`). Les
administrateurs modifient les rôles, les attributions et `anonymous` par l'API
(`GET|PUT /api/v1/access`), qui réécrit le fichier, et les annuaires par
`/api/v1/directories` (`GET`, `PUT|DELETE /{id}`, `POST /{id}/test`). Les pages web le font
aussi : celle du serveur d'articles (*Administration › Droits d'accès*, qui les exporte et
les restaure aussi) et celle du serveur de projets lorsqu'il fonctionne avec `--web`
(*Administration › Droits d'accès* et *Annuaires*).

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

Sur le serveur d'articles, `"registration": true` permet aux utilisateurs de s'inscrire
eux-mêmes comme lecteurs (activé dans *Administration › Droits d'accès* ; l'option de
démarrage `--registration` a la priorité, voir [docs/parts-server.md](parts-server.md)) ;
leurs comptes attendent l'approbation d'un administrateur, sauf si
`"registration_approval": false`.
`"dashboard": false` masque le tableau de bord de la page web (*Administration ›
Vue d'ensemble* ; l'option de démarrage `--dashboard` a la priorité).

### Groupes

Le serveur d'articles garde des groupes d'utilisateurs dans `groups` (*Administration ›
Groupes*, `GET /api/v1/groups`, `PUT` / `DELETE /api/v1/groups/{name}`) :

```json
"groups": [{ "name": "Wiring", "description": "Panel shop", "members": ["anna", "bob"] }]
```

Les membres sont des noms d'utilisateur, des utilisateurs locaux comme des utilisateurs
d'un annuaire (par le nom avec lequel ils se connectent). Les attributions à
`{"group": "Wiring"}` s'appliquent aux membres à côté des groupes de leur annuaire ; les
noms de groupe ne peuvent pas contenir `:`, qui sépare les groupes d'annuaire.
Les groupes d'un utilisateur (*Utilisateurs*, `groups` de `PUT /api/v1/users/{name}`) sont
des appartenances : les enregistrer ajoute l'utilisateur aux groupes nommés (les nouveaux
noms deviennent des groupes) et le retire des autres. Les groupes que des comptes locaux
nommaient auparavant sont transformés en groupes du serveur au démarrage. Supprimer un
groupe supprime les attributions qui lui sont faites, supprimer un utilisateur ses
appartenances ; les noms de membres ne peuvent pas être inscrits, et une modification qui
ne laisserait personne pour gérer les utilisateurs est refusée.

### Annuaires

Les administrateurs configurent aussi les annuaires dans *Administration › Annuaires* (`GET
/api/v1/directories`, `PUT` / `DELETE /api/v1/directories/{id}`), qui ne montre aucun mot
de passe (un mot de passe vide garde celui qui est stocké) et teste les réglages : *Tester*
se connecte et s'authentifie avec le compte de service ; avec un nom d'utilisateur et un mot
de passe, il connecte l'utilisateur et montre ses groupes
(`POST /api/v1/directories/{id}/test`).

| Clé | Signification |
| --- | --- |
| `id` | nom court ; les groupes apparaissent comme `id:group`, les utilisateurs de l'annuaire le montrent |
| `kind` | `active_directory` (par défaut) ou `ldap` |
| `url` | `ldap://…` ou `ldaps://…` ; `starttls` met à niveau `ldap://` |
| `insecure_tls` | accepter n'importe quel certificat (tests seulement) ; sinon le magasin d'autorités de certification du système est utilisé |
| `bind_dn`, `bind_password` / `bind_password_env` | compte de service pour rechercher les utilisateurs |
| `user_bind` | sans compte de service : nom de liaison de l'utilisateur, `{user}@corp.example` ou `uid={user},ou=…` |
| `base_dn` | où les utilisateurs sont recherchés |
| `user_filter` | par défaut `(&(objectClass=user)(sAMAccountName={user}))` / `(&(objectClass=person)(uid={user}))` |
| `name_attribute` | nom du compte, par défaut `sAMAccountName` / `uid` |
| `nested_groups` | Active Directory : aussi les groupes de groupes (`LDAP_MATCHING_RULE_IN_CHAIN`) |
| `group_filter`, `group_base_dn` | rechercher les groupes (`{dn}`, `{user}`) au lieu de lire `memberOf` |
| `allowed_groups` | seuls les membres de ces groupes peuvent se connecter (vide : tout le monde) |
| `timeout_secs` | délai de connexion et de requête (10 par défaut) |

La connexion essaie d'abord les comptes locaux ; un nom sans compte local va aux annuaires
dans l'ordre (ou seulement à celui nommé dans le `provider` de la requête). Le premier
annuaire qui connaît l'utilisateur vérifie le mot de passe (une liaison en tant
qu'utilisateur ; les mots de passe vides sont refusés avant que l'annuaire soit interrogé)
et renvoie les groupes. Le serveur garde un compte pour l'utilisateur d'annuaire (pas de
mot de passe ; groupes actualisés à chaque connexion), de sorte que les administrateurs le
voient dans la liste des utilisateurs et que les jetons de session fonctionnent comme pour
les utilisateurs locaux.
Un nom qui appartient déjà à un compte local ne peut pas se connecter par un annuaire.

Les mots de passe des comptes locaux ont besoin d'au moins 8 caractères. Après 5 connexions
échouées d'un nom d'utilisateur (local ou d'annuaire) depuis une adresse de client, chaque
tentative suivante de ce nom depuis cette adresse attend, 1 s d'abord et deux fois plus
longtemps après chaque nouvel échec, jusqu'à 5 minutes ; après 30 connexions échouées d'un
client avec n'importe quels noms, ses tentatives attendent de la même façon. Les serveurs
répondent `429 Too Many Requests` pendant ce temps. D'autres ne peuvent pas bloquer un
utilisateur de cette façon ; une connexion réussie oublie les échecs du nom (non ceux du
client), et les échecs sont oubliés après une heure. Un nom sans compte met autant de temps
à être refusé qu'un mot de passe erroné, de sorte que les réponses ne disent pas quels noms
existent.
Les erreurs des deux serveurs arrivent comme `{"error": "…"}`, aussi pour les routes
inconnues et les requêtes qui ne s'analysent pas.

Une session (le jeton d'une connexion) prend fin à la déconnexion, lorsque le mot de passe
est modifié et 30 jours après la connexion ; un utilisateur en garde 20 au plus. Les
sessions stockées par des versions antérieures n'ont pas de début et comptent comme
terminées : leurs utilisateurs se connectent une fois de plus. Les requêtes qui modifient
quelque chose sont contrôlées avant la lecture de leur corps, de sorte que des appelants
inconnus ne peuvent pas faire lire de grands corps à un serveur ; la connexion (et la
recherche du serveur d'articles) acceptent 64 kB au plus.

Les deux serveurs envoient `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`,
`Referrer-Policy: no-referrer` et une politique de sécurité du contenu avec chaque réponse.
Les fichiers d'utilisateurs et d'accès (`users.json`, `access.json`, une base de données
d'articles JSON) sont écrits lisibles par leur seul propriétaire (Unix). Préférez
`bind_password_env` à `bind_password` (les serveurs avertissent d'un mot de passe dans le
fichier) et `OPENECRAFT_TOKEN` / `OPENECRAFT_PROJECT_TOKEN` ou le fichier de configuration
à `--token`, que les autres utilisateurs de la machine voient dans la liste des processus.
Aucun des deux serveurs ne parle TLS : placez un proxy inverse avec HTTPS devant un serveur
accessible par le réseau.

Les valeurs sont échappées pour les filtres et les DN LDAP. Gardez le compte de service en
lecture seule.

## Clients

- Éditeur, *Outils › Serveur de projets…* : montre les droits sur le projet ouvert ; les
  lecteurs et les réviseurs ne peuvent pas le modifier, les chefs de projet y modifient les
  attributions dans la section *Accès au projet*.
- Gestionnaire d'articles : l'éditeur d'utilisateurs montre l'annuaire et les groupes d'un
  utilisateur et modifie les groupes du serveur dont l'utilisateur est membre.
- Ligne de commande / MCP : `parts_access` (règle aussi `anonymous`), `parts_grant` (avec
  `deny`, ou `revoke` pour retirer des attributions), `parts_role` (définir, modifier,
  `delete`), `parts_registration` (`enabled`, `approval`), `parts_user_approve` et
  `parts_user_save` avec `groups`.
