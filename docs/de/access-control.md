# Zugriffskontrolle der Server

Der Artikelserver und der Projektserver teilen sich ein Zugriffsmodell: Benutzer melden
sich mit einem lokalen Konto oder mit einem Verzeichnisdienst an (Active Directory,
OpenLDAP oder ein anderer LDAP-Server), und was sie dürfen, ergibt sich aus **Rollen**,
die ihnen oder ihren **Gruppen** durch **Zuweisungen** gegeben werden, je Projekt
(Projektserver) oder je Hersteller (Artikelserver).

- Regeln und ihre Auswertung: `openecraft_parts::access` (gemeinsam mit den Clients)
- Verzeichnisdienste und die Einstellungsdatei: `openecraft-auth` (`directory.rs`,
  `config.rs`)
- Rechte und eingebaute Rollen: `openecraft_core::collab::{ProjectRight, ProjectRole}` und
  `openecraft_parts::portal::{PartsRight, Role}`

## Gespeicherte Anmeldungen am Projektserver

Im Bereich **Projektserver** des Editors ist **Angemeldet bleiben** eine ausdrückliche,
optionale Einstellung für den gewählten Server und das gewählte Konto. Unter Windows
gelangt nur das Sitzungstoken des Kontos in die Windows-Anmeldeinformationsverwaltung.
Passwörter werden nie dauerhaft gespeichert. Die Einstellungen der Anwendung enthalten
nur Metadaten zu Server und Konto sowie die Zustimmung, unabhängig je Konto, sodass ein
anderes Editorfenster die Anmeldung eines anderen Kontos nicht abschalten kann. Die
vollständige Serveridentität umfasst Schema, Host, wirksamen Port und Basispfad;
Anmeldedaten wandern nie zu einem anderen Server. HTTP und HTTPS bleiben verschieden,
und diese Funktion ändert oder verschlüsselt den bestehenden Transport nicht.

Beim Start prüft `GET /api/v1/session` das gespeicherte Kontotoken und liefert
`CurrentAccount { user, access }`, mit den aktuellen Rechten und ohne Token oder
Passwort. Root-Token, anonymer Zugriff, ungültige und abgelaufene Kontotoken erhalten
401. Diese Anfrage erneuert das Token nicht und berührt keine Seitensperren.
Die Kontositzung läuft derzeit 30 Tage nach der Anmeldung ab; die davon getrennte
Projektsitzung mit 90 Sekunden Leerlauf bleibt unberührt. Ältere Server ohne diesen
Endpunkt erfordern eine Anmeldung von Hand; ihr 404 löscht keine möglicherweise gültigen
gespeicherten Anmeldedaten. Auch Verbindungsfehler behalten die Zustimmung für einen
späteren neuen Versuch.

Läuft ein Kontotoken ab, während ein gemeinsames Projekt geöffnet ist, setzt eine
erneute Anmeldung mit demselben Server und Konto dieses Projekt über den Ablauf der
Sitzungswiederherstellung fort. Nicht gespeicherte Änderungen und der
Rückgängig-Verlauf bleiben verfügbar; die Anmeldung markiert sie nicht als gespeichert
und ersetzt das Projekt nicht durch eine frische Kopie.

**Abmelden** entfernt die gespeicherten Anmeldedaten und bittet den Server, das
Kontotoken zu widerrufen, nachdem ausstehende Speicherungen und das Schließen von
Projekten beantwortet wurden. **Benutzer wechseln** gibt die Projektsitzung frei und
leert den gewählten Benutzernamen, behält aber die gespeicherte Anmeldung dieses Kontos
für das Zurückwechseln. Ein geöffnetes gemeinsames Projekt und sein Rückgängig-Verlauf
bleiben als lokale Wiederherstellungskopie erhalten, einschließlich nicht gespeicherter
Änderungen. Das lokale Abmelden funktioniert offline; der Bereich meldet gesondert, wenn
die Serversitzung nicht beendet oder der geschützte Speicher nicht geändert werden
konnte. Vorgänge des Betriebssystems laufen der Reihe nach, einschließlich des Löschens
nach einer bereits laufenden Speicherung; das normale Schließen der Anwendung wartet auf
ihre Ergebnisse. Antworten einer früheren Auswahl von Server und Konto stellen nie deren
Identität wieder her und ersetzen nie das geöffnete Projekt. Eine verzögerte
Speicherbestätigung gehört während der erneuten Anmeldung weiterhin zum selben
beibehaltenen Projekt; sie setzt die gespeicherte Revision weiter, ohne die neue
Anmeldung zu ändern. Der Widerruf im Hintergrund sperrt die nächste Anmeldung nicht,
während auf einen Server gewartet wird.

Das Aufräumen ungültiger Token vergleicht das abgelehnte Token, bevor es gelöscht wird.
Es schreibt nie eine neue Ablehnung: Ein anderes Fenster kann bereits eine neuere
Anmeldung gespeichert haben. Anmeldungen über Verzeichnisdienste behalten ihre
Zustimmung unter dem vom Server bestätigten Kontonamen, auch wenn der eingegebene Name
mit Domäne qualifiziert oder ein Benutzerprinzipalname war.

Der Browser, macOS und Linux bieten derzeit nur die Anmeldung für die Sitzung. Ihr
Kontrollkästchen ist mit einer Erklärung deaktiviert; es gibt keinen Rückfall auf Token
oder Passwort im lokalen Speicher, in IndexedDB, in gewöhnlichen Einstellungen oder in
Projektdateien. Die Windows-Unterstützung verwendet das vorhandene
Anmeldedaten-Backend des Betriebssystems, das auch für EPLAN-PATs genutzt wird, mit
einem eigenen Namensraum. Diese Sitzungs- und Plattformfunktionen ändern weder
Projektbefehle noch die Plugin-API.

Die isolierte Live-Prüfung ist `scripts/test-project-sign-in.ps1` (PowerShell 7,
Windows). Sie verwendet einen Wegwerf-Projektserver auf der Loopback-Adresse,
synthetische Konten, einen eigenen Metadatenordner und eindeutige Schlüssel für
Anmeldedaten, die der Test anschließend entfernt.

## Gespeicherte Anmeldungen am Artikelserver

Der Artikelbereich des Editors und die Artikelverwaltung haben neben den Anmeldefeldern
**Anmeldung speichern** (standardmäßig an, nur unter Windows). Nach einer erfolgreichen
Anmeldung gelangt das Sitzungstoken des Artikelservers unter Schema, Host, Port und Pfad
des Servers in die Windows-Anmeldeinformationsverwaltung (HTTP und HTTPS bleiben
getrennt; nie das Passwort). **Abmelden** entfernt es, ebenso eine Anmeldung mit
geleertem Kontrollkästchen.

- Der Editor prüft die Verbindung beim Öffnen des Data Portal, die Artikelverwaltung bei
  ihrem Start: Ist kein Token eingegeben, verwenden sie die gespeicherte Anmeldung. Eine
  Anmeldung, die der Server ablehnt (die Sitzung ist beendet, `401`), wird entfernt, und
  die Prüfung geht ohne sie weiter.
- Die Kommandozeile und der MCP-Server verwenden die gespeicherte Anmeldung des Servers,
  mit dem sie sprechen, wenn weder `--token` noch `OPENECRAFT_TOKEN` eines angibt, zum
  Lesen und für Änderungen. Sie speichern oder entfernen sie nie.
- Der Browser behält Anmeldungen nur für die Sitzung (kein Token im lokalen Speicher);
  hinter Cloudflare Access hält dessen eigenes Cookie den Benutzer angemeldet.

Code: `openecraft_client::credentials` (`*_sign_in` von `CredentialStore`), der Client
von `openecraft-ui` und `cli/src/parts_server.rs`.

## Cloudflare Access (Artikelserver)

Der Artikelserver kann hinter einer [Cloudflare-Access](https://developers.cloudflare.com/cloudflare-one/access-controls/)-Anwendung
laufen, die Benutzer mit Entra ID oder einem anderen Identitätsanbieter anmeldet. Access
sendet jede Anfrage, die es durchlässt, mit seinem signierten Token in
`Cf-Access-Jwt-Assertion` und entfernt den `Authorization`-Header von Clients, die sich
mit dem verwalteten OAuth von Access angemeldet haben; deshalb entnimmt der Server den
Benutzer diesem Token:

```json
"cloudflare_access": {
  "id": "cf",
  "team_domain": "yourteam.cloudflareaccess.com",
  "audience": ["<Application Audience (AUD) tag>"],
  "groups_claim": "groups"
}
```

| Schlüssel | Bedeutung |
| --- | --- |
| `id` | Anbieter der Konten und Präfix ihrer Gruppen (`cf:Engineering`); Standard `cf` |
| `team_domain` | Team-Domäne von Cloudflare Zero Trust; das `iss` des Tokens |
| `audience` | AUD-Tags der Access-Anwendung(en) |
| `groups_claim` | Claim unter `custom` mit den Gruppen (ein OIDC-Claim oder SAML-Attribut, in der Access-Anwendung eingerichtet); leer: keine Gruppen |
| `title` | wird für den Anbieter angezeigt (Standard *Cloudflare Access*) |

- Der Server prüft das Token: RS256-Signatur mit den öffentlichen Schlüsseln des Teams
  (`https://<team_domain>/cdn-cgi/access/certs`, höchstens alle 30 Sekunden neu
  abgerufen, wenn ein Token einen unbekannten Schlüssel nennt), Aussteller, Zielgruppe,
  `type` `app`, `exp` und `nbf` (60 Sekunden Uhrenabweichung). Eine Anfrage mit einem
  Token, das die Prüfung nicht besteht, wird mit `401` abgewiesen; dem Header
  `Cf-Access-Authenticated-User-Email` wird nie vertraut.
- Der Benutzer ist die E-Mail-Adresse des Tokens (in Kleinbuchstaben), bei einem
  Diensttoken dessen Client-ID (`common_name`). Die erste Anfrage legt das Konto an
  (Anbieter `cf`, Rolle Leser, kein Passwort); spätere Anfragen aktualisieren seine
  Gruppen aus dem Token. Administratoren vergeben Rollen und Zuweisungen wie bei anderen
  Benutzern, z. B. die Rolle `editor` an den Benutzer `anna@example.com` oder
  Zuweisungen an die Gruppe `cf:Engineering`. Ein Name, der einem lokalen Konto oder
  einem Konto eines Verzeichnisdienstes gehört, wird abgewiesen.
- Access behält die Gruppen im Token nur, wenn sie als Claim eingerichtet sind, und
  kürzt die eigenen Claims auf etwa 1 KB: Für viele Gruppen sind Gruppen des Servers
  vorzuziehen.
- Eine Sitzung oder das Administratortoken des Servers hat weiterhin Vorrang, wenn ein
  Client eines sendet: Im lokalen Netz erreichen Clients den Server direkt und melden
  sich wie bisher an. Ein nur über Access erreichbarer Server lauscht auf `127.0.0.1`,
  damit niemand sonst ihm Token sendet.
- Hinter cloudflared kommt jede Anfrage von `127.0.0.1`: Beide Server mit
  `--trusted-proxy 127.0.0.1` starten (`trusted_proxies` in der Konfigurationsdatei),
  damit fehlgeschlagene Anmeldungen dem Client in `CF-Connecting-IP` (oder der letzten
  Adresse von `X-Forwarded-For`) angerechnet werden.
- Webseiten anderer Websites können für einen Benutzer von Access nichts ändern: Ihre
  Anfragen (`Sec-Fetch-Site` oder `Origin` eines anderen Ursprungs) werden abgewiesen,
  damit das Cookie von Access nicht für den Benutzer handelt. Ein Proxy, der `Host`
  umschreibt (`httpHostHeader` von cloudflared, `proxy_set_header Host` von nginx), muss
  ein vertrauenswürdiger Proxy sein: Sein `X-Forwarded-Host` nennt dann den Host, den der
  Browser angefragt hat. Solange `cloudflare_access`
  gesetzt ist, registriert niemand einen Namen mit `@`: E-Mail-Adressen bleiben den
  Benutzern von Access vorbehalten.
- Der Projektserver nimmt dasselbe `cloudflare_access` in seinen Zugriffseinstellungen.
  Seine Benutzer von Access erhalten ein Konto ohne eingebaute Rolle, wie Benutzer eines
  Verzeichnisses, sodass ihnen nur Zuweisungen (z. B. an die Gruppe `cf:Engineering`)
  Projekte öffnen. Seine Webseite und ein Web-Editor auf demselben Host nutzen die
  Anmeldung des Webbrowsers. Der Desktop-Editor bietet in den Einstellungen des
  Projektservers *Mit Cloudflare Access anmelden* an, wenn Access danach fragt, und
  sendet dann mit jeder Anfrage das Token von Access (rechtzeitig erneuert, für diesen
  Windows-Benutzer gespeichert); im lokalen Netz erreicht er den Server direkt mit
  dessen eigener Anmeldung.
- **Anmeldung mit Cloudflare Access** (Editor, Artikelverwaltung,
  `parts_sign_in_access`): OpenECraft liest die OAuth-Metadaten, die Access
  veröffentlicht (`/.well-known/oauth-protected-resource`,
  `/.well-known/oauth-authorization-server`), registriert sich als Client mit einer
  Weiterleitung an einen Port von `127.0.0.1`, öffnet die Anmeldeseite im Webbrowser
  (PKCE S256) und tauscht die Antwort gegen ein Zugriffstoken und ein Aktualisierungstoken.
  Sie liegen in der Windows-Anmeldeinformationsverwaltung unter Host, Port und Pfad des
  Servers (nur HTTPS) und werden kurz vor dem Ablauf des Zugriffstokens erneuert; eine
  abgelehnte Erneuerung entfernt die Anmeldung. Jede Anfrage sendet das Zugriffstoken
  als `Authorization: Bearer`, das Access durch sein Token des Benutzers ersetzt.
  **Abmelden** und `parts_sign_out_access` entfernen sie. Code: `openecraft_client::access`.

### Beispiel: parts.example.com mit Entra ID

Der Artikelserver läuft auf einem Linux-Host neben cloudflared, das
`https://parts.example.com` an ihn weiterleitet. Benutzer melden sich mit ihren
Microsoft-365-Konten an.

1. **Identitätsanbieter.** In Cloudflare One unter *Settings › Authentication*
   [Microsoft Entra ID](https://developers.cloudflare.com/cloudflare-one/integrations/identity-providers/entra-id/)
   hinzufügen (eine App-Registrierung in Entra mit der Umleitungs-URL
   `https://<team>.cloudflareaccess.com/cdn-cgi/access/callback`). Für Gruppen im Token
   *Support groups* einschalten und `groups` unter *OIDC claims* hinzufügen. Das Token
   enthält dann Objekt-IDs der Gruppen (`cf:3f2a…`), sofern Entra nicht auf das Senden
   von Namen eingestellt ist.
2. **Tunnel.** Auf dem Host einen [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/)
   mit einem öffentlichen Hostnamen `parts.example.com` → `http://127.0.0.1:8090`
   anlegen, entweder im Dashboard oder in der
   [Konfigurationsdatei](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/local-management/configuration-file/)
   eines lokal verwalteten Tunnels:

   ```yaml
   # /etc/cloudflared/config.yml
   tunnel: <tunnel id>
   credentials-file: /etc/cloudflared/<tunnel id>.json
   ingress:
     - hostname: parts.example.com
       service: http://127.0.0.1:8090
     - service: http_status:404
   ```

   Ein Hostname kann mehrere Dienste tragen: Eine Regel mit `path: ^/parts(/|$)` vor den
   anderen leitet `https://example.com/parts` an den Server, der dann mit
   `base_path = "/parts"` läuft; die Clients verwenden die Adresse mit dem Pfad.
3. **Access-Anwendung.** Eine
   [selbst gehostete Anwendung](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/self-hosted-public-app/)
   für `parts.example.com` mit Entra ID als Anmeldemethode und einer Richtlinie *Allow*
   für die Benutzer oder Entra-Gruppen hinzufügen, die den Artikelserver nutzen dürfen.
   Das *Application Audience (AUD) tag* der Anwendung aus ihrer Übersicht kopieren.
4. **Clients außer Browsern.** Schalten Sie in den erweiterten Einstellungen der
   Anwendung [Managed OAuth](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/managed-oauth/)
   mit *Allow loopback clients* ein. Der Editor und die Artikelverwaltung zeigen dann
   **Mit Cloudflare Access anmelden**, wenn Access eine Anmeldung verlangt, und die
   Kommandozeile und MCP haben das Werkzeug `parts_sign_in_access`: Der Webbrowser öffnet
   die Anmeldung mit Entra ID, und die Anmeldung wird für den Windows-Benutzer in der
   Anmeldeinformationsverwaltung gespeichert, gemeinsam für alle (siehe unten). Andere
   MCP-Clients melden sich selbst mit OAuth an. Skripte können ein
   [Diensttoken](https://developers.cloudflare.com/cloudflare-one/access-controls/service-credentials/service-tokens/)
   mit einer Richtlinie *Service Auth* verwenden: Sie senden `CF-Access-Client-Id` und
   `CF-Access-Client-Secret`, und der Benutzer des Servers ist die Client-ID des Tokens.
5. **Artikelserver.** Nur über Access erreichbar, lauscht er auf der Loopback-Adresse
   (für den Editor auch im lokalen Netz `0.0.0.0:8090` binden: Diese Clients melden sich
   mit den eigenen Konten des Servers an, und der Server warnt davor). Er vertraut der
   Client-Adresse von cloudflared:

   ```toml
   # parts-server.toml
   bind = "127.0.0.1:8090"
   data = "/var/lib/openecraft-parts-server/parts-db.sqlite"
   access = "/var/lib/openecraft-parts-server/parts-db.access.json"
   trusted_proxies = ["127.0.0.1"]
   ```

   und die Zugriffseinstellungsdatei nennt die Access-Anwendung:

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

   Der Aufbau von `grants` und die übrigen Schlüssel der Datei sind in
   [Die Einstellungsdatei](#die-einstellungsdatei) beschrieben. Den Server neu starten;
   das Protokoll zeigt
   `sign-in with Cloudflare Access (https://yourteam.cloudflareaccess.com, users as cf:…)`.
6. **Prüfen.** `https://parts.example.com` in einem Browser öffnen und mit Entra ID
   anmelden: Der Server protokolliert bei der ersten Anfrage
   `jane@example.com signed in with Cloudflare Access`, und *Verwaltung › Benutzer*
   führt das Konto mit dem Anbieter `cf`.

Wie Access-Token geprüft werden:
[Validate JWTs](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/validating-json/)
und [Application token](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/application-token/).

Code: `openecraft_auth::cloudflare` (Prüfung der Token) und `parts-server/src/cloudflare.rs`
(Konten).

## Rechte und eingebaute Rollen

Projektserver (der Geltungsbereich einer Zuweisung ist ein Projektname):

| Recht | Erlaubt |
| --- | --- |
| `view` | das Projekt in der Liste sehen, es schreibgeschützt öffnen |
| `review` | Prüfvermerke (Kommentare, Markierungen, Freigaben) ohne Sperren speichern |
| `edit_pages` | Seiten sperren und ändern |
| `edit_project` | die Projektdaten sperren und ändern (Seitenliste, Betriebsmittel, Artikel, Einstellungen) |
| `create` | Projekte anlegen (der Geltungsbereich ist der neue Name) |
| `delete` | ein Projekt löschen, das niemand geöffnet hat |
| `manage_access` | die Zuweisungen für das Projekt ändern |
| `administer` | Benutzer, Rollen und alle Zuweisungen (nur aus Zuweisungen auf `*`) |

| Rolle | Rechte |
| --- | --- |
| `viewer` | view |
| `reviewer` | view, review |
| `editor` | view, review, edit_pages, edit_project, create |
| `manager` | editor + delete, manage_access |
| `admin` | alles |

Ein angemeldeter Benutzer, der ein Projekt anlegt, wird dessen `manager` (eine Zuweisung
auf das neue Projekt), sodass Projekteigentümer verwalten, wer an ihren Projekten
arbeitet.

Artikelserver (der Geltungsbereich einer Zuweisung ist ein Hersteller oder ein Katalog
als `catalog:<id>`):

| Recht | Erlaubt |
| --- | --- |
| `read` | durchsuchen, suchen, Dateien herunterladen, Favoriten (ganzer Server) |
| `edit_parts` | Artikel und ihre Dateien anlegen und ändern, importieren |
| `delete_parts` | Artikel löschen |
| `edit_catalogs` | Kataloge anlegen, ändern und löschen |
| `administer` | Benutzer, Rollen und Zuweisungen (ganzer Server) |

Eingebaute Rollen: `reader` (read), `manufacturer` und `editor` (read, edit_parts,
delete_parts, edit_catalogs), `admin` (alles). Die eigene Rolle eines Kontos wirkt
weiterhin wie bisher: Ein Herstellerbenutzer hat die Herstellerrolle nur für seinen
Hersteller.

Die Rechte an einem Artikel oder einem Katalog sind die an seinem Hersteller zusammen
mit denen an seinem Katalog (`catalog:siemens`): Eine Zuweisung auf einen Katalog lässt
Benutzer und Gruppen den Katalog und seine Artikel ändern, gleich welchen Herstellers,
und eine verweigernde Zuweisung auf eines von beiden nimmt das Recht weg.
Administratoren legen die Zuweisungen eines Katalogs in *Verwaltung › Kataloge ›
Berechtigungen* fest (`GET` / `PUT /api/v1/catalogs/{id}/grants`); das Lesen bleibt ein
Recht des ganzen Servers.

## Wie Rechte aufgelöst werden

1. Die eingebaute Rolle des Kontos (Projektserver: für seine Projekte; keine für
   Benutzer, die aus einem Verzeichnisdienst kamen).
2. Jede Zuweisung der Richtlinie, deren Subjekt auf den Benutzer passt
   (`{"user": "anna"}`) oder auf eine seiner Gruppen (`{"group": "corp:Engineering"}`
   eines Verzeichnisdienstes, `{"group": "Wiring"}`, auf dem Artikelserver definiert).
   Namen und Geltungsbereiche nehmen die Platzhalter `*` und `?` an und unterscheiden
   keine Groß- und Kleinschreibung; `{"user": "*"}` ist jeder angemeldete Benutzer.
3. Die Rolle anonymer Anfragen (`anonymous`), die auch angemeldete Benutzer haben.
4. **Verweigernde Zuweisungen gewinnen:** Rechte einer Zuweisung mit `"deny": true`
   werden in ihrem Geltungsbereich weggenommen, was auch immer die anderen Zuweisungen
   geben.

Serverweite Rechte (`administer` und `read` auf dem Artikelserver) kommen nur aus
Zuweisungen auf `*`. Das Servertoken (`--token`) behält den vollen Zugriff.

## Rechte je Operation

Der Editor, die Kommandozeile und MCP prüfen jede Änderung gegen die Rechte des Benutzers am offenen Projekt, nicht nur
die Routen des Servers: Eine Änderung einer Seite braucht *Seiten bearbeiten*, eine Änderung der Projektdaten
*Projektdaten bearbeiten*. Fünf Rechte je Funktion schützen die Befehle ihres Bereichs: *Bibliothek bearbeiten*
(`edit_library`: Symbole, Makros, Schemata, Schriftfelder), *Artikel bearbeiten* (`edit_parts`), *Erzeugen*
(`generate`: Berichtsdefinitionen, erzeugte Seiten), *Freigeben* (`release`: Schutz, Revisionsmarkierung, Seitensperren, Genehmigungsablauf) und
*Export* (`export`). Betrachter und Prüfer haben *Export*, Bearbeiter alle außer *Freigeben*, Projektleiter und
Administratoren alle. Eine abgelehnte Änderung lässt das Projekt, wie es war, und nennt das fehlende Recht (Fehlerart
`refused`). Ein aus einer Datei geöffnetes Projekt behält jedes Recht; die Kommandozeile und MCP nehmen mit
`--as-role viewer` die Rechte einer Rolle an (sie fügt nie Rechte hinzu).

Alles, was das Projekt verlässt, braucht *Export*: Exporte, Ausdrucke, Vorschauen, in eine Datei geschriebene Berichte,
Freigabelinks, Kopien und Vorlagen des Projekts, in den Vault gelegte Dateien und auf dem Artikelserver veröffentlichte
Bibliotheken, im Editor, in der Kommandozeile und in MCP gleich. Der Editor graut die Befehle aus, deren Recht fehlt,
und nennt das Recht in ihrem Tooltip.

Die Kommandozeile und MCP öffnen ein geteiltes Projekt mit den Rechten, die der Projektserver darauf gibt:

```bash
openecraft-cli --project-server http://127.0.0.1:8091 --project-token <token> --project "Plant 1" list_pages
```

`OPENECRAFT_PROJECT_SERVER` und `OPENECRAFT_PROJECT_TOKEN` nennen Server und Token ebenso, auch für das MCP-Werkzeug
`open_shared_project`. `--as-role` nimmt von dem, was der Server gibt, nur weg. Änderungen werden nicht an den Server
zurückgesendet: Ein Befehl, der das geteilte Projekt ändert, schlägt fehl, und `save_project` mit einem Pfad schreibt
eine Kopie.

Diese Prüfungen sagen es dem Benutzer früh; ablehnen tut der Projektserver. Er prüft die Rechte am Projekt (ansehen,
prüfen, Seiten bearbeiten, Projektdaten bearbeiten) bei jeder Anfrage, was auch immer das Programm tut. Die Rechte je
Funktion kennt er nicht: Sie folgen aus den Rechten am Projekt (wer den Zugriff verwaltet, hat alle, wer Seiten oder
Daten bearbeitet, die eines Bearbeiters, alle anderen *Export*). Er kann auch nicht verhindern, was jemand aus einem
Projekt macht, das er ansehen darf: Ein Export, ein Ausdruck oder eine Kopie entsteht aus der Kopie auf seinem Rechner.

## Die Einstellungsdatei

`access.json` im Datenverzeichnis des Projektservers, `<data>.access.json` neben der
Artikeldatenbank (beide mit `--access <file>` änderbar). Eine fehlende Datei bedeutet:
keine Verzeichnisdienste, keine definierten Rollen oder Zuweisungen; auf dem
Artikelserver dürfen anonyme Anfragen lesen (`"anonymous": "reader"`). Administratoren
ändern Rollen, Zuweisungen und `anonymous` über die API (`GET|PUT /api/v1/access`), die
die Datei neu schreibt, und die Verzeichnisdienste über `/api/v1/directories` (`GET`,
`PUT|DELETE /{id}`, `POST /{id}/test`). Die Webseiten tun dies ebenfalls: die des
Artikelservers (*Verwaltung › Zugriffsrechte*, die sie auch exportiert und
wiederherstellt) und die des Projektservers, wenn er mit `--web` läuft
(*Verwaltung › Zugriffsrechte* und *Verzeichnisdienste*).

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

Auf dem Artikelserver lässt `"registration": true` Benutzer sich selbst als Leser
registrieren (geschaltet in *Verwaltung › Zugriffsrechte*; die Startoption
`--registration` hat Vorrang, siehe [docs/parts-server.md](parts-server.md)); ihre
Konten warten auf die Freigabe durch einen Administrator, sofern nicht
`"registration_approval": false` gesetzt ist.
`"dashboard": false` blendet das Dashboard der Webseite aus (*Verwaltung ›
Übersicht*; die Startoption `--dashboard` hat Vorrang).

### Gruppen

Der Artikelserver führt Benutzergruppen in `groups` (*Verwaltung › Gruppen*,
`GET /api/v1/groups`, `PUT` / `DELETE /api/v1/groups/{name}`):

```json
"groups": [{ "name": "Wiring", "description": "Panel shop", "members": ["anna", "bob"] }]
```

Mitglieder sind Benutzernamen, lokale Benutzer ebenso wie Benutzer eines
Verzeichnisdienstes (mit dem Namen, mit dem sie sich anmelden). Zuweisungen an
`{"group": "Wiring"}` gelten für die Mitglieder neben den Gruppen ihres
Verzeichnisdienstes; Gruppennamen können kein `:` enthalten, das die Gruppen der
Verzeichnisdienste abtrennt. Die Gruppen eines Benutzers (*Benutzer*, `groups` von
`PUT /api/v1/users/{name}`) sind Mitgliedschaften: Ihr Speichern fügt den Benutzer den
genannten Gruppen hinzu (neue Namen werden zu Gruppen) und entfernt ihn aus den anderen.
Gruppen, die lokale Konten früher nannten, werden beim Start in Gruppen des Servers
umgewandelt. Das Löschen einer Gruppe löscht die Zuweisungen an sie, das Löschen eines
Benutzers seine Mitgliedschaften; Namen von Mitgliedern können nicht registriert
werden, und eine Änderung, nach der niemand mehr Benutzer verwalten würde, wird
abgelehnt.

### Verzeichnisdienste

Administratoren richten die Verzeichnisdienste auch in *Verwaltung ›
Verzeichnisdienste* ein (`GET /api/v1/directories`, `PUT` /
`DELETE /api/v1/directories/{id}`), das kein Passwort zeigt (ein leeres Passwort behält
das gespeicherte) und die Einstellungen testet: *Testen* verbindet sich und bindet sich
mit dem Dienstkonto, mit Benutzername und Passwort meldet es den Benutzer an und zeigt
seine Gruppen (`POST /api/v1/directories/{id}/test`).

| Schlüssel | Bedeutung |
| --- | --- |
| `id` | Kurzname; Gruppen erscheinen als `id:group`, Benutzer des Verzeichnisdienstes zeigen ihn |
| `kind` | `active_directory` (Standard) oder `ldap` |
| `url` | `ldap://…` oder `ldaps://…`; `starttls` stuft `ldap://` hoch |
| `insecure_tls` | jedes Zertifikat annehmen (nur für Tests); sonst wird der CA-Speicher des Systems verwendet |
| `bind_dn`, `bind_password` / `bind_password_env` | Dienstkonto, um Benutzer nachzuschlagen |
| `user_bind` | ohne Dienstkonto: Bind-Name des Benutzers, `{user}@corp.example` oder `uid={user},ou=…` |
| `base_dn` | wo Benutzer gesucht werden |
| `user_filter` | Standard `(&(objectClass=user)(sAMAccountName={user}))` / `(&(objectClass=person)(uid={user}))` |
| `name_attribute` | Kontoname, Standard `sAMAccountName` / `uid` |
| `nested_groups` | Active Directory: auch Gruppen von Gruppen (`LDAP_MATCHING_RULE_IN_CHAIN`) |
| `group_filter`, `group_base_dn` | die Gruppen suchen (`{dn}`, `{user}`), statt `memberOf` zu lesen |
| `allowed_groups` | nur Mitglieder dieser Gruppen dürfen sich anmelden (leer: alle) |
| `timeout_secs` | Zeitlimit für Verbindung und Anfrage (Standard 10) |

Die Anmeldung versucht zuerst die lokalen Konten; ein Name ohne lokales Konto geht der
Reihe nach an die Verzeichnisdienste (oder nur an den im `provider` der Anfrage
genannten). Der erste Verzeichnisdienst, der den Benutzer kennt, prüft das Passwort (ein
Bind als der Benutzer; leere Passwörter werden abgelehnt, bevor der Verzeichnisdienst
gefragt wird) und liefert die Gruppen. Der Server führt ein Konto für den
Verzeichnisbenutzer (kein Passwort; Gruppen bei jeder Anmeldung aufgefrischt), sodass
Administratoren ihn in der Benutzerliste sehen und Sitzungstoken wie für lokale Benutzer
funktionieren. Ein Name, der bereits zu einem lokalen Konto gehört, kann sich nicht über
einen Verzeichnisdienst anmelden.

Passwörter lokaler Konten brauchen mindestens 8 Zeichen. Nach 5 fehlgeschlagenen
Anmeldungen eines Benutzernamens (lokal oder Verzeichnisdienst) von einer Clientadresse
wartet jeder weitere Versuch dieses Namens von dort, zunächst 1 s und nach jedem
weiteren Fehlschlag doppelt so lange, bis zu 5 Minuten; nach 30 fehlgeschlagenen
Anmeldungen eines Clients mit beliebigen Namen warten seine Versuche auf dieselbe Weise.
Die Server antworten währenddessen mit `429 Too Many Requests`. Andere können einen
Benutzer auf diese Weise nicht aussperren; eine erfolgreiche Anmeldung vergisst die
Fehlschläge des Namens (nicht die des Clients), und Fehlschläge werden nach einer Stunde
vergessen. Die Ablehnung eines Namens ohne Konto dauert so lange wie die eines falschen
Passworts, sodass die Antworten nicht verraten, welche Namen existieren. Fehler beider
Server kommen als `{"error": "…"}`, auch für unbekannte Routen und Anfragen, die sich
nicht parsen lassen.

Eine Sitzung (das Token einer Anmeldung) endet bei der Abmeldung, wenn das Passwort
geändert wird und 30 Tage nach der Anmeldung; ein Benutzer behält höchstens 20. Von
früheren Versionen gespeicherte Sitzungen haben keinen Beginn und gelten als beendet:
Ihre Benutzer melden sich einmal neu an. Anfragen, die etwas ändern, werden geprüft,
bevor ihr Rumpf gelesen wird, sodass unbekannte Aufrufer einen Server nicht dazu bringen
können, große Rümpfe zu lesen; die Anmeldung (und die Suche des Artikelservers) nehmen
höchstens 64 kB an.

Beide Server senden mit jeder Antwort `X-Content-Type-Options: nosniff`,
`X-Frame-Options: DENY`, `Referrer-Policy: no-referrer` und eine Content Security
Policy. Die Benutzer- und Zugriffsdateien (`users.json`, `access.json`, eine
JSON-Artikeldatenbank) werden nur für ihren Eigentümer lesbar geschrieben (Unix). Ziehen
Sie `bind_password_env` dem `bind_password` vor (die Server warnen vor einem Passwort in
der Datei) und `OPENECRAFT_TOKEN` / `OPENECRAFT_PROJECT_TOKEN` oder die
Konfigurationsdatei dem `--token`, das andere Benutzer der Maschine in der Prozessliste
sehen. Keiner der Server spricht TLS: Stellen Sie einen Reverse-Proxy mit HTTPS vor
einen Server, der über das Netzwerk erreicht wird.

Werte werden für LDAP-Filter und DNs maskiert. Halten Sie das Dienstkonto
schreibgeschützt.

## Clients

- Editor, *Werkzeuge › Projektserver…*: zeigt die Rechte am geöffneten Projekt;
  Betrachter und Prüfer können es nicht ändern, Projektleiter bearbeiten die
  Zuweisungen dafür im Abschnitt *Projektzugriff*.
- Artikelverwaltung: Der Benutzereditor zeigt den Verzeichnisdienst und die Gruppen
  eines Benutzers und bearbeitet die Gruppen des Servers, in denen der Benutzer Mitglied
  ist.
- Kommandozeile / MCP: `parts_access` (setzt auch `anonymous`), `parts_grant` (mit
  `deny`, oder `revoke`, um Zuweisungen zu entfernen), `parts_role` (definieren, ändern,
  `delete`), `parts_registration` (`enabled`, `approval`), `parts_user_approve` und
  `parts_user_save` mit `groups`.
