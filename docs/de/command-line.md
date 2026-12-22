# Kommandozeile, MCP-Server und Plugins

Projekte und der Artikelserver ohne Fenster, für Skripte und KI-Agenten.

`openecraft-cli` bearbeitet Projekte und pflegt den Artikelserver ohne Fenster. Dieselben
Befehle werden KI-Agenten über das [Model Context Protocol](https://modelcontextprotocol.io)
angeboten (`openecraft-cli mcp`, JSON-RPC über stdin / stdout), sodass ein Agent Projekte
anlegen, Symbole platzieren, Leiter zwischen Anschlusspunkten zeichnen, Artikel zuweisen,
die Prüfung ausführen, Berichte erzeugen und PDF / SVG / DXF / DWG exportieren kann.

```bash
cargo run --release -p openecraft-cli -- help                 # all commands
cargo run --release -p openecraft-cli -- help connect         # parameters of a command
cargo run --release -p openecraft-cli -- --version             # also -V or version
openecraft-cli new_project --name "Pump control" --path pump.oec
openecraft-cli new_project --example star_delta_starter --path star_delta.oec   # see list_examples
openecraft-cli -p pump.oec place_symbol --page 1 --symbol pb_no --x 200 --y 100   # -S1
openecraft-cli -p pump.oec place_symbol --page 1 --symbol coil --x 200 --y 160    # -K1
openecraft-cli -p pump.oec place_part --page 1 --part GEN.LMP-GN-24 --x 240 --y 160   # -P1 with its part
openecraft-cli -p pump.oec connect --page 1 --from -S1:14 --to -K1:A1
openecraft-cli -p pump.oec check
openecraft-cli -p pump.oec check --pages 1 --scheme strict.json   # one page, another check scheme
openecraft-cli -p pump.oec check --scheme Commissioning   # a check scheme of the project by its name or ID
openecraft-cli -p pump.oec export --format pdf --path pump.pdf
openecraft-cli --server http://127.0.0.1:8090 --token <secret> parts_import --path parts.csv
openecraft-cli --server http://127.0.0.1:8090 --token <secret> parts_import --path 6ED1052-1CC08-0BA3.edz
openecraft-cli --project drawing.oec import_eplan_symbols --path drive.edz
openecraft-cli --project drawing.oec import_eplan_symbols --path Beckhoff --part BEC.EK1100
openecraft-cli --project drawing.oec import_eplan_symbols --path Macros
openecraft-cli --project drawing.oec import_eplan_symbols --path relay_3D.ema --part ACME.RELAY
```

- Auf der Kommandozeile wird jede Änderung sofort nach `--project` zurückgeschrieben. In
  einer MCP-Sitzung bleibt das Projekt im Speicher geöffnet: `save_project` schreibt es,
  `undo` / `redo` nehmen einzelne Werkzeugaufrufe zurück (`help mcp`); die Kommandozeile
  lehnt `undo` / `redo` ab, da sie das Projekt für jeden Befehl neu öffnet. Ein Speichern, das Betriebsmitteln
  ihre verborgenen IDs gibt, ist ein eigener Rückgängig-Schritt: `undo` direkt nach `save_project` nimmt nur diese IDs zurück. Ein als
  `--project` angegebenes Archiv bleibt unverändert: Speichern Sie das Projekt als
  Projektdatei (`save_project --path <file>.oec`) oder wandeln Sie das Archiv um
  (`convert_project`).
- **Stapel:** `batch` führt Befehle der Plugins nacheinander als eine Änderung aus, angegeben
  als `--steps '[{"command": "set_page", "args": {"page": "1", "description": "Power"}}, …]'`: ein Rückgängig-Schritt,
  und was einer Änderung folgt (Auswertungsseiten, die dem Projekt folgen, die Dateien eines
  Projektordners, im Editor die Auswertung und die Zeichnung), folgt einmal, nach dem letzten
  Befehl. Schlägt ein Befehl fehl, wird der ganze Stapel zurückgenommen und der Fehler nennt den
  Schritt, ab 0 gezählt. `--dry_run` ändert nichts: Die Befehle laufen auf einer Kopie, und die
  Antwort enthält zusätzlich `changes`, die Änderungen jedes Objekts, wie `compare_projects` sie
  aufführt (hinzugefügt, entfernt, geändert mit der Eigenschaft und ihrem alten und neuen Wert),
  und `ops`, die typisierten Operationen des Rückgängig-Schritts, den der Stapel aufzeichnen würde,
  wie das Operationsjournal sie schreibt (`op_count` zählt sie). Über 1.000 Änderungen oder
  Operationen entfällt eine Liste und nur die Anzahlen bleiben (`changes_limited`, `ops_limited`).
- **Programme:** `run_code` führt ein kurzes JavaScript-Programm aus, angegeben als `--code`, das
  die Befehle als `oec.<command>(args)` aufruft und ihre Antworten liest, für Schleifen und
  Entscheidungen über viele Objekte: Alle seine Änderungen sind ein Rückgängig-Schritt, und schlägt
  ein Befehl fehl oder wird er abgelehnt, wird das ganze Programm zurückgenommen. Das Programm hat
  keinen Zugriff auf Dateien, das Netzwerk oder die Uhr; jeder Aufruf wird wie ein eigener Aufruf
  geprüft (`OPENECRAFT_MCP_TOOLS`, `OPENECRAFT_MCP_ROOT`). Der Wert seines letzten Ausdrucks ist die
  Antwort, mit dem, was es mit `console.log` geschrieben hat. `--dry_run` nimmt die Änderungen zurück
  und antwortet mit ihnen, wie bei `batch`. `describe_tool` zeigt die TypeScript-Signatur jedes
  Befehls (`tsSignature`).
- **Unbeaufsichtigte Läufe:** `run_script` führt dieselben Schritte nacheinander auf mehreren
  Projekten aus: `--files "a.oec;b.oecproj"` oder `--folder <Ordner>` (mit seinen Unterordnern)
  wählt sie, `--steps '[{"command": "set_project_info", "args": {"company": "ACME"}}, {"command": "check"}]'`
  oder `--script <Datei>.json` (eine Liste von Schritten oder ein Objekt mit `steps`) gibt die
  Schritte an. Ein Schritt kann jeder Befehl und jedes Werkzeug dieser Liste sein, auch
  `save_project` und `export`; `{project}` in einem Wert ist der Dateiname des Projekts ohne
  Endung (`"path": "out/{project}.pdf"`). Jedes Projekt wird in einer eigenen Sitzung geöffnet,
  die Schritte laufen darauf und es wird zurückgeschrieben; `--dry_run` schreibt kein Projekt
  (auch keinen Projektordner), lehnt `save_project` ab und führt im Ergebnis jedes Projekts auf,
  was die Schritte ändern würden (`changes`, wie bei `batch`). Die Antwort hat ein Ergebnis je
  Projekt (`ok`, die Antworten der Schritte und bei einem Fehler den Fehler, seinen `code` und
  den `step`, ab 0 gezählt, `write` für das Zurückschreiben, oder keinen, wenn sich das Projekt
  nicht öffnete) und sein Protokoll, das `--output <Ordner>` auch als `<Projektdatei>.log`
  schreibt, unter seinem Pfad in `--folder`. Nach einem fehlgeschlagenen Schritt wird das
  Projekt nicht zurückgeschrieben; was ein Schritt davor selbst schrieb, etwa `save_project`,
  bleibt. Ein Ordner lässt Archive, versteckte Ordner und die aufbewahrten Originale
  aktualisierter Projekte (`.bak`) aus. Der Lauf hält beim ersten Projekt an,
  das fehlschlägt, und führt die übrigen als `skipped` auf, außer mit `--on_error continue`.
  Schlug ein Projekt fehl, endet die Kommandozeile mit dem Exit-Status 1 und schreibt die
  Antwort nach einer Zeile, die die Fehlschläge zählt, auf stderr.
- **Ältere Dateiformate:** Ein Projekt eines älteren Dateiformats öffnet sich und wird
  gelesen wie jedes andere, im Speicher konvertiert; nichts wird geschrieben. Überschrieben
  wird es nur mit Zustimmung: `open_project --upgrade` oder `save_project --upgrade`, das
  die Änderungen seit dem Öffnen behält. Bis dahin sagt es die Antwort von `open_project`
  (`not_written`), und eine nicht geschriebene Änderung eines Projektordners sagt es auch
  (`warning`). Das erste Schreiben bewahrt das Original als `<file>.format<N>.bak` auf
  (`<folder>.format<N>.bak`, eine Kopie des ganzen Ordners ohne `.git`, bei einem
  Projektordner oder geteilten Projekt) und schreibt danach das aktuelle Format.
  `--project` liest es, schreibt es aber ohne `--upgrade` nicht (`run_script` ebenso):
  Geben Sie das an oder konvertieren Sie es mit `convert_project`, das das Original
  ebenso aufbewahrt und einen Projektordner an Ort und Stelle konvertiert.
  `vault_open --path` verlangt `upgrade`, wenn das lokale Projekt unter `path` ein älteres
  Format hat, und bewahrt es ebenso auf. `batch_project_properties` schreibt eine solche
  Datei nicht neu und sagt, wie sie zu konvertieren ist (`upgrade`; ein Probelauf listet
  ihre Änderungen).
  Dieselbe Zustimmung ist nötig, wenn ein Projekt der Dateiformate 8 bis 10 das Format 2026.12.20
  braucht (Verbindungsnummern, vorgeplante Verbindungen, weitere Platzierungen oder
  Hilfsfunktionen eines Betriebsmittels, nach den Objekten ihres Befunds akzeptierte Meldungen), das OpenECraft 0.1.6 und älter nicht öffnen
  kann. Ein Projekt, das diese Sitzung selbst zuerst gespeichert hat, wird ohne sie geschrieben.
  Die Formate nach 11 tragen das Datum ihrer Version: Antworten geben ein gezähltes Format
  als Zahl und ein datiertes als sein Datum an (`"from": "2026.12.18"`), und sein Original
  wird als `<file>.format2026.12.18.bak` aufbewahrt.
- **Projekte kopieren**: `copy_project --folder <Ordner> --files "a.oec;b.oecproj"`
  kopiert mehrere Projekte (Projektdateien, Projektordner, geteilte Projekte oder
  Archive) in einen Ordner, jedes so gespeichert wie das Original; ohne `--files` kopiert
  es das offene Projekt unter dem Dateinamen des Originals (ein Projekt ohne Datei wird
  nach dem Projekt benannt). `--scope` wählt, was die Kopie enthält: `full` (Vorgabe),
  `without_reports`, `header` (nur Kopfdaten) oder `interactive` (Kopfdaten und
  interaktive Seiten); `--name` benennt die Kopie eines Projekts und ihre Datei um (eine
  Projektendung wie `.oec` am Ende entfällt). Die Kopie eines Projektordners behält
  dessen Dateien in `models/` und `library/`, eine vollständige Kopie auch `history/`.
  Die Kopie eines Archivs trägt das heutige Datum und behält das PDF des Originals; ihr
  Kommentar sagt, dass sie eine Kopie ist (welchen Umfangs, des Archivs von welchem
  Tag), gefolgt vom Kommentar des Originals. Nichts wird überschrieben.
- **Namen von Dateien aus einem Projektnamen**: Der Name eines Projekts (`new_project`,
  `set_project_info`) darf jedes Zeichen enthalten. Eine Datei oder ein Ordner, die nach
  einem Projekt benannt werden (Speichern unter, Exporte, der Vault, neue Projektordner
  und Kopien), erhalten `_` anstelle der Zeichen, die Dateisysteme ablehnen, und
  anstelle von `;`, das die Dateien einer Liste trennt (`\ / : * ? " < > | ;` und
  Steuerzeichen), verlieren Punkte und Leerzeichen am Anfang und Ende, und ein Name, den
  die Dateisysteme für ein Gerät reservieren (`CON`, `NUL`, …), erhält ein `_` davor. Ein
  Punkt im Namen ist keine Endung: `Linie 4.2` wird als `Linie 4.2.oecproj` gespeichert.
  Nur `copy_project --name` lehnt einen solchen Namen ab, mit einer Liste der Zeichen.
- **Ersteller und Datum eines neuen Projekts**: `new_project` nimmt jetzt auch
  `--creator` und `--date`; leer bleiben die der Vorlage.
- **Projektvorlagen**: `list_project_templates` listet die mitgelieferten Vorlagen und
  die des Vorlagenordners (`--templates <Ordner>`, `OPENECRAFT_TEMPLATES`, sonst
  `OpenECraft/data/templates` im Datenordner des Benutzers, den auch der Editor nutzt).
  `new_project --template "Motor starter direct on line" --values '{"POWER_KW": 7.5}'`
  legt ein Projekt mit den Werten seiner Parameter an, `template_values` zeigt, was die
  Formeln berechnen, ohne eines anzulegen, `save_project_template` speichert das offene
  Projekt in den Ordner und `delete_project_template` entfernt eine Vorlage dort; eine
  Vorlage des Ordners mit dem Namen einer mitgelieferten tritt an deren Stelle.
  `new_project --edit` öffnet eine Vorlage selbst, `get_template`,
  `set_template_parameter`, `set_template_formula` und `set_page --condition` ändern sie
  ([Projektvorlagen](features/schematic.md#projektvorlagen)).
- **Entwurfsspezifikation**: `generate_from_specification --specification '{"name":
  "Line 3", "loads": [{"tag": "M1", "description": "Conveyor", "starter":
  "direct_on_line", "power_kw": 2.2}]}'` ersetzt das offene Projekt durch das Projekt,
  das die Spezifikation ergibt: ein Deckblatt, eine Einspeiseseite mit dem Netz und den
  24 V DC, die Leistungs- und Steuerseiten jedes Motors unter seiner eigenen Funktion
  (`=M1`), gezeichnet von den Motorstarter-Vorlagen und aus seiner Leistung bemessen
  (`direct_on_line`, `star_delta`, `reversing`, bis 15 kW), und die Auswertungsseiten;
  ein Schritt zum Rückgängigmachen. Die Art `kind` eines Verbrauchers ist `motor` (die
  Vorgabe), `outlet` oder `lighting` (ein 230-V-Stromkreis mit seinem
  Leitungsschutzschalter, die Phasen der Reihe nach) oder `valve` (24 V DC, geschaltet
  von einem Ausgang einer SPS-Karte `=PLC-A2`); der Motorschutzschalter jedes Motors
  meldet an einen Eingang von `=PLC-A1`. `--sheet` nimmt die Spezifikation stattdessen
  als CSV: Zeilen `name`, `description`, `company`, `date`, dann die Kopfzeile
  `tag;description;kind;starter;power_kw` und ein Verbraucher je Zeile;
  `generate_from_specification_file --path line3.xlsx` liest sie aus einer JSON-, CSV-
  oder Excel-Datei.
- **Einstellungen des Benutzers**: `project.identity` ist der Name, der als Ersteller
  eines neuen Projekts, als Autor einer neuen Revision und von Kommentaren, Markierungen
  und Freigaben geschrieben und mit den Freigebenden verglichen wird, solange kein Name
  vom Projektserver bekannt ist: ein Name, den der Server kennt (der Benutzer des geöffneten gemeinsamen Projekts, der Aufrufer, den ein
  Server hinter Cloudflare Access nennt, der angemeldete Benutzer, ein für den Server
  eingegebener Benutzername), zeichnet zuerst, dann `project.identity`, dann der Name des
  Kontos oder der Ersteller des Projekts. Eine zum Bearbeiten geöffnete Vorlage zeichnet
  niemand. `project.undo_steps` sind die gehaltenen Rückgängig-Schritte (200 ohne Wert,
  1 bis 10.000, auch je Projekt): eine neue Grenze gilt bei der nächsten Änderung und
  wenn die Einstellung geändert wird, Rückgängig und Wiederholen verwerfen keinen
  Schritt. `project.recent_projects` sind die nicht angehefteten Einträge der Liste der
  zuletzt verwendeten Projekte (12 ohne Wert, 0 bis 100); solange eine Einstellungsdatei
  nicht gelesen werden kann, wird die Liste nicht gekürzt. Werte außerhalb des Bereichs
  werden beim Setzen abgelehnt (auch von `import_settings`); in einer Einstellungsdatei
  werden sie mit einem Hinweis in den Bereich geholt, und eine als `50.0` geschriebene
  ganze Zahl wird als `50` gelesen. Es sind Einstellungen der Ebenen unten:
  `set_setting_level --level user --key identity --value "J. Doe"` hält einen Wert für
  jedes Projekt, und *Einstellungen › Allgemein* des Editors schreibt dieselbe Datei.
  `project.identity` und `project.recent_projects` sind Einstellungen dieses Computers:
  `set_setting` lehnt sie für das Projekt ab und `set_project_defaults` nennt sie unter
  `skipped` mit dem Grund. `project.identity` wird nur aus der Einstellungsdatei des
  Benutzers gelesen: eine Firmen- oder Arbeitsplatzdatei, die sie enthält, bekommt einen
  Hinweis, und `set_setting_level` lehnt sie dort ab. Die Hinweise beim Lesen der
  Einstellungsdateien zeigt der Editor beim Start.
- **Umgebung des Benutzers**: `project.handle_size` ist die Größe der Griffe eines
  ausgewählten Elements in den flachen Ansichten und der Stützpunkte der 3D-Ansicht (7 px
  ohne Wert, 3 bis 30), `project.key_point_radius` der Abstand, ab dem der Zeiger auf
  einen Fangpunkt des Objektfangs springt (10 px, 2 bis 50), und `project.key_point_time`
  die Dauer, die seine Markierung bleibt, nachdem der Zeiger ihn verlassen hat (0 ms, 0
  bis 10.000). `project.selection_color`, `project.highlight_color` und
  `project.new_object_color` (geschrieben `#rrggbb`) färben das Ausgewählte, das
  Hervorgehobene und die Vorschau dessen, was platziert wird, im Seiteneditor, im
  Schaltschrankaufbau und in der 3D-Ansicht anstelle der Farben des Designs;
  `project.hide_axis_triad` blendet das Achsenkreuz der 3D-Ansicht aus. Es sind
  Einstellungen dieses Computers wie `project.recent_projects`: `set_setting_level
  --level user --key handle_size --value 12` hält einen Wert, und *Einstellungen › 2D-
  und 3D-Umgebung* des Editors schreibt dieselbe Datei.
- **Pfade, Kategoriebaum und Sicherung des Benutzers**: `project.projects_folder`,
  `project.templates_folder` und `project.libraries_folder` sind die Ordner, in denen die
  Dialoge des Editors beginnen: Projekte (Öffnen, Speichern unter, Vergleichen,
  Teilprojekte), Vorlagen (Projekt-, Seiten- und Strukturvorlagen, Schriftfelder) und
  Bibliotheken (Artikel, Makros, Symbole, Regelsätze, Eigenschaftsbibliotheken).
  `project.part_categories` ist der Kategoriebaum der Artikelauswahl: Hauptgruppen,
  Hersteller, Lieferanten, Produktgruppen oder Untergruppen, eine pro Zeile oder durch `;`
  getrennt, die die Artikelbäume zuerst zeigen, in dieser Reihenfolge.
  `project.auto_backup` behält eine Projektdatei als `<file>.bak`, bevor Speichern sie
  überschreibt (keine Projektordner oder geteilten Projekte). Es sind Einstellungen dieses
  Computers: `set_setting_level --level user --key auto_backup --value true` hält einen
  Wert, und *Einstellungen › Pfade, Kategorien und Sicherung* des Editors schreibt
  dieselbe Datei.
- **Import von 3D-Daten des Benutzers**: `project.import_tessellation` (`coarse`,
  `normal`, `fine`) bestimmt, wie fein die gekrümmten Flächen von STEP-, IGES-,
  Parasolid- und SolidCraft-Modellen in Dreiecke geteilt werden; `project.import_unit`
  (`mm`, `cm`, `m`, `in`) ist die Einheit von STEP-Dateien ohne Längeneinheit und von
  STL- und OBJ-Dateien; `project.import_bodies` (`all`, `largest`) behält alle Körper
  eines Modells oder nur den größten (die Teile, die ihn nicht berühren, entfallen);
  `project.import_up_axis` (`y`, `z`, `x`) nennt die Achse, die in der Datei nach oben
  zeigt, und dreht das Modell so, dass seine Höhe entlang Y liegt, wie in den
  3D-Ansichten; `y`, die Vorgabe, lässt es, wie es ist. Sie gelten für die 3D-Modelle von
  Artikeln und die STEP-Modelle von Gehäusepaketen (ZIP), die danach gelesen werden; die
  3D-Makros von EDZ-Archiven behalten ihre eigene Geometrie. Es sind Einstellungen dieses
  Computers: `set_setting_level --level user --key import_up_axis --value z` hält einen
  Wert, und *Einstellungen › Import von 3D-Daten* des Editors schreibt dieselbe Datei.
- **Einstellungsebenen**: Eine Einstellung ergibt sich aus der Programmvorgabe, der Firma,
  dem Arbeitsplatz, dem Benutzer und dem Projekt; die genaueste Ebene gewinnt.
  `list_settings` listet die Einstellungen mit ihrem Wert und der Ebene, aus der er stammt
  (`--level user`), `get_setting --key warn_moved` zeigt den Wert auf jeder Ebene,
  `set_setting --key warn_moved --value true` setzt den Wert des Projekts und
  `reset_setting` entfernt ihn, sodass wieder die Ebene darüber gilt. `set_setting_level
  --level user|workstation|company` schreibt eine Datei dieses Computers:
  `settings/user.json` im Datenordner des Benutzers, `settings/workstation.json` in seinem
  lokalen Datenordner und für die Firma die Datei, die `OPENECRAFT_COMPANY_SETTINGS` nennt;
  Editor und Befehlszeile lesen sie beim Start, das Projekt speichert sie nie. Die
  Einstellungen sind `project.warn_moved` (eine Warnung je Linie statt verschobene Geräte
  neu zu verbinden), `project.reopen_last_project`, `project.reopen_last_page` und
  `project.reopen_dialogs`, die den Editor beim Start das Projekt der letzten Sitzung
  wieder öffnen lassen, auf der zuletzt gezeigten Seite mit den damals offenen Dialogen
  (für sie zählen nur die Ebenen dieses Computers: noch ist kein
  Projekt geöffnet, und `set_setting` lehnt sie ab), und die Einstellungen des Benutzers
  oben; weitere des Einstellungsdialogs folgen. `project.min_text_height_floor`,
  `project.min_text_height` und `project.text_clearance` sind die Grenzen der Prüfung
  `readability` in mm (0 bis 20): die kleinste Höhe der Großbuchstaben (1 ohne Wert, darunter
  ein Fehler), die Mindesthöhe (1,8 ohne Wert, darunter eine Warnung) und der Abstand zwischen
  den Texten zweier Elemente (0); `check_settings` zeigt sie. `upgrade_text_heights` übernimmt die Textgrößen eines Projekts,
  das angelegt wurde, bevor sie Höhen der Großbuchstaben waren (`open_project` sagt es). `project.active_representation_types` nennt die Darstellungsarten, die das
  Projekt verwendet, ihre Schlüssel durch Kommas getrennt (`multi_line,single_line`; leer:
  alle): Ein Symbol einer anderen Art lässt sich nicht mit `place_function` oder
  `move_placement` platzieren, und eine Prüfung meldet die schon gezeichneten. Im Browser zählen nur
  Programmvorgabe und Projekt.
- **Arbeitsbereiche**: Die gespeicherten Arbeitsbereiche des Editors kommen mit
  *Ansicht › Arbeitsbereiche › Arbeitsbereiche exportieren…* in eine Datei und auf einem
  anderen Computer mit *Arbeitsbereiche importieren…* zurück (ein vergebener Name erhält
  eine Nummer). Die Kommandozeile arbeitet ohne Projekt auf einer solchen Datei:
  `list_workspaces --path ws.json` listet sie mit ihrem eingebauten Arbeitsbereich und
  ihrer Beschreibung, `workspace_save --path ws.json --name PLC --builtin panel
  --description "PLC work"` speichert einen Arbeitsbereich in der Anordnung eines
  eingebauten (auch über einen der Datei, dessen Beschreibung bleibt), `copy_workspace`,
  `delete_workspace`, `import_workspaces --workspaces other.json --conflict refuse|rename` und
  `export_workspaces --output out.json --names "PLC, Review"` kopieren, entfernen, führen
  zusammen und wählen aus, und `workspace_open --path ws.json --name PLC` übergibt einen
  dem Editor dieses Computers, der ihn beim nächsten Start öffnet und als gespeicherten
  Arbeitsbereich behält. Im Editor sind `workspace_open` und `workspace_save` auch
  Befehle der Kommandozeile in der Statusleiste.
- **Elementnummern**: Jedes mitgelieferte Bibliothekselement hat eine Nummer nach dem
  Nummerierungsschema seiner Art (Gewerk, Bereich, Kategorie, Gruppe, Anschlusspunkte, Definition,
  Symbol und Variante bei einem Symbol, `1.10.20.10.2.0.1.A` für den Schließer).
  `list_numbering_schemes` listet die Schemata mit ihren Segmenten, `library_items --kind
  symbol --prefix 1.10` die mitgelieferten Elemente einer Art mit ihren Nummern, nach
  Nummer geordnet; ein Symbol nennt auch seinen Symbolsatz (`set`), da seine Kopien in den
  anderen Sätzen seine Nummer teilen. Beide laufen ohne Projekt. `list_macros` gibt die
  Nummer jedes Makros einer Makrobibliotheksdatei an (die Ebenen seiner Kategorie, dann
  sein Name). Die Nummern der mitgelieferten Elemente werden abgeleitet. Ein Symbol oder
  eine Funktionsdefinition des Projekts hat eine eigene Nummer:
  `set_item_number --kind symbol --key user:relay --number 1.10.10.10.2.10.1.A` vergibt sie
  (eine leere `--number` nimmt sie zurück), `list_item_numbers` listet sie auf. Eine
  Nummer, die nicht zum Schema ihrer Art passt, die ein anderes Element der Art (bei einer
  Funktionsdefinition auch ein mitgeliefertes) hat oder deren Segment der Anschlusspunkte
  von den Anschlusspunkten des Elements abweicht, wird abgelehnt, und die Prüfung
  `item_numbers` meldet eine solche Nummer, die von Hand in die Dateien geschrieben wurde.
- **Normen**: Ein Projekt listet seine Normen in einer Reihenfolge, und Plotrahmen,
  3D-Makros, Seitenvorlagen und die Plotstiltabelle werden über ihren Schlüssel in der
  ersten Norm gesucht, die sie hat, bis hinunter zu General (die übrigen
  Bibliothekselemente gehören vorerst nur General). `set_standards --order "acme, nfpa"`
  legt die Liste fest (`--kind plot_frame` eine eigene Liste einer Art, `--order general`
  nur General für sie), `list_standards` zeigt sie mit den angehefteten Elementen und der
  Zahl der Elemente jeder Norm, `copy_library_item --kind plot_frame --key "Client A3"
  --standard acme` kopiert ein Element in eine Norm (der Schlüssel ist sein Name, `project`
  für die Plotstiltabelle) und `remove_library_item` nimmt es wieder heraus,
  `pin_library_item` hält ein Element bei einer Norm seiner Liste, egal was davor steht, und
  `resolve_library_item` sagt, woher ein Schlüssel kommt. Ein Element, das eine Norm
  verdeckt, wird im Projekt nicht bearbeitet: Die Änderung wird abgelehnt. Die Prüfung
  `standards` listet die Plotrahmen der Seiten aus einer Norm weiter unten in der Liste als
  der ersten, die ihre Art hat. Namen von Normen sind Ordnernamen: Buchstaben, Ziffern, `_`,
  `-` und `.`, kleingeschrieben (`ACME` wird `acme`, auch in einer Datei); ein Element wird
  nur in eine Norm der Liste seiner Art kopiert. Ein Projekt ohne Liste hat nur
  General; eines, dessen Normen Elemente enthalten, wird im Dateiformat 9 geschrieben, das
  ältere Versionen ablehnen.
- Ein **Projektordner** `Name.oecproj` hält das Projekt als lesbare Dateien: die Datei
  `Name.oecproj` (Name, Dateiformat, Projekt-ID, Normen), `project.json` und die Ordner
  `pages`, `data`, `documents`, `models` und `library` (eine Datei je Artikel, Symbol, Schriftfeld, Plotrahmen, Auswertungsschema, Makro, Eigenschaftsanordnung, Funktionsdefinition, Eigenschaftsdefinition, globale Ersetzungstabelle, Seitenvorlage, Ebene, Berichtsformular, Regelwerk, Beschriftungsschema und Auswertungsdefinition sowie je eine für die Plotstiltabelle und das Wörterbuch in `library/general/<kind>/`; ein Artikel im Ordner seines Herstellerpräfixes, benannt nach seiner Artikelnummer, `library/general/part/SIE/3RT2015-1BB41.json`). Geben Sie eine
  `.oecproj`-Datei als `--project` oder `path` an: Jeder Befehl, der das Projekt ändert,
  schreibt die geänderten Dateien sofort, es gibt also nichts zu speichern.
  `convert_project --format oecproj` schreibt einen, `--format oecz` packt ihn mit seinen
  `library`-Dateien, `--format oec` exportiert ihn. Ein `new_project` mit einem Pfad ohne
  Endung erzeugt einen Projektordner. `save_project --path` mit einer neuen `.oecproj` schreibt ein eigenes Projekt mit neuer Projekt-ID. Ein von Hand kopierter Ordner behält die ID seines Originals: Solange das Original noch dort liegt, wo dieser Rechner es zuletzt geöffnet hat, nennen `open_project` und ein Befehl mit `--project` das Original in `copy_of` mit einem Hinweis (`copy_note`); `new_project_id` gibt dem Ordner eine eigene Projekt-ID, `new_project_id --keep` behält die ID und beendet den Hinweis. Ein verschobener Ordner wird als dasselbe Projekt fortgeführt, und ein Ordner in einem git-Arbeitsverzeichnis wird nie genannt, da sich eine Kopie dort nicht von einem Klon unterscheiden lässt; als Original gilt der Ordner, den dieser Rechner zuerst geöffnet hat. Ein auf einen Ordner beschränkter MCP-Server (`OPENECRAFT_MCP_ROOT`) nennt kein Original außerhalb davon. Ein Speichern schreibt eine `.gitattributes` und eine `.gitignore` in den Ordner, sofern sie fehlen: die `.gitignore` lässt `/journal/`, `/.cache/`, `/.session/`, `/.save/`, `.lock`, `*.tmp`, `/output/` und `/backup.oecz` aus (`history/` wird eingecheckt), und der Merge-Treiber gilt für `project.json`, `pages/`, `data/` und die Artikeldateien, das Wörterbuch und die Reihenfolgedateien der Arten in `library/`; das erste Speichern eines Ordners einer früheren Version ergänzt seine `.gitattributes` um die Zeilen der Artikeldateien, des Wörterbuchs und der Reihenfolgedateien (`library/*/part/**/*.json merge=openecraft`, `library/*/dictionary/*.json merge=openecraft`, `library/*/*.order.json merge=openecraft`) und behält seine übrigen Zeilen. Eine schon vorhandene `.gitignore` erhält die ihr fehlenden Zeilen von `/journal/` und `/backup.oecz` und behält ihre übrigen Zeilen; `.cache/` enthält eine eigene `.gitignore`, die alles darin auslässt. Eine Änderung, die ein Bibliothekselement hinzufügt, ändert, umbenennt oder entfernt, hängt eine Revisionszeile an `history/<client>/<date>-<copy>-<session>.jsonl` an (in git): ID, Schlüssel und neuer Hash des Elements, der ersetzte Hash (`prev`; beim Entfernen ist der neue Hash `null`), die Zeit (UTC), der Autor (die Einstellung `project.identity`, sonst der Anmeldename; `--author` für einen Aufruf), die Oberfläche und der Befehl. `<copy>` ist ein zufälliger Name der Arbeitskopie, den der Datensatz dieses Computers je Projekt und Ordner mit der Nummer ihrer letzten Zeile führt; der Editor schreibt ein Segment je Sitzung, die Kommandozeile und MCP eines je Arbeitskopie, Tag und git-Branch (`cli-<branch>`, bei jedem Schreiben gelesen, sodass ein offen gelassener Server einem `git switch` folgt), sodass Merges von `history/` nie Konflikte haben. Die Dateien der Elemente bleiben, wie sie sind. Ein neuer Ordner von `save_project --path` und von `convert_project` beginnt ohne Verlauf. `library_history` zeigt jedes Bibliothekselement mit Hash, Änderungsdatum (der Zeit seiner letzten Revision mit seinem jetzigen Hash) und Anzahl der Revisionen, oder mit `--kind` und `--key` die Revisionen eines Elements, in der Reihenfolge ihrer Kette (die vorherigen Hashes, dann die Nummer innerhalb einer Arbeitskopie, die Zeit nur zwischen unverknüpften Revisionen zweier Arbeitskopien); ein Element, dessen Hash der keiner seiner Revisionen ist, wird als außerhalb des Verlaufs geändert genannt (von einer älteren Version, dem Merge-Treiber oder von Hand), bis seine nächste Änderung es wieder verknüpft, und `check` eines Projektordners warnt vor solchen Elementen und vor Zeilen von `history/`, die nicht gelesen werden konnten oder von einer neueren Version stammen und übersprungen werden. `sync_library --source <Ordner>` gleicht die Bibliothekselemente mit einem anderen Projektordner oder einem Ordner mit `library/` ab: ein nach ID, sonst nach Art und Schlüssel zugeordnetes Element wird übernommen, wenn es in der Quelle neuer ist (der Hash des Projekts liegt in der Kette der Revisionen der Quelle) oder neu; eines, das das Projekt später geändert (`older_in_source`), entfernt (`removed_in_project`) hat oder das auf beiden Seiten geändert wurde (`both_changed`, `no_history` ohne Revisionen: die Daten der Dateien), bleibt und wird mit beiden Daten aufgeführt, und eines, das die Quelle entfernt hat (`removed_in_source`), bleibt. `--take <kind>:<key>,…` übernimmt (oder entfernt) diese trotz ihres Falls, `--dry_run` ändert nichts. Ein mit `pin_library_revision` angeheftetes Element wird als `pinned` aufgeführt und nie ersetzt oder entfernt, und ein `--take` davon wird abgelehnt. Das Speichern einer Übernahme schreibt die Revisionen des Elements aus der Quelle, die dem Verlauf des Projekts fehlen, dann eine Revision des Befehls `sync_library`; ein nach Schlüssel zugeordnetes Element behält die ID des Projekts. Der MCP-Endpunkt des Editors bietet `library_history` und `sync_library` für einen Projektordner ebenfalls an. `apply_library_files` liest jede Bibliotheksdatei des Projektordners und übernimmt die, die ein anderes Programm geändert, hinzugefügt oder entfernt hat, seit das Projekt sie gelesen hat (ein Texteditor, eine Kopie, ein `git checkout`), als einen Rückgängig-Schritt `library_files`: Die Antwort listet die Elemente in `applied` (`<kind>:<key>`) und in `invalid` eine Meldung für jede Datei, die kein Bibliothekselement ihres Ordners ist oder die das Projekt nicht lesen kann; sie bleibt unverändert im Ordner. Der Editor schaut alle 2 Sekunden nach und hat den Befehl *Bibliotheksdateien prüfen*; der MCP-Endpunkt des Editors bietet `apply_library_files` ebenfalls an. Grenzen: Die Dateien einer Änderung werden nacheinander
  geschrieben und über Dateien hinweg noch nicht journalisiert (ein Absturz dazwischen kann
  eine Mischung hinterlassen, anders als bei einem geteilten Projekt).
- **Integrität und Sicherungen eines Projektordners:** Jedes Schreiben hält die Hashes der
  Dateien in `journal/folded.json` fest (nicht in git, ebenso `journal/history.lock`, gehalten, während eine Revisionszeile geschrieben wird; eine Sperre, die älter als 30 s ist, hat ein beendetes Programm hinterlassen, sie wird übernommen, was die Antwort in ihrem `warning` nennt). `open_project` prüft die Dateien, die
  davon abweichen: Eine Datei, die git als Text mit beiden Fassungen zusammengeführt hat, oder
  eine ohne gültiges JSON wird genannt und das Projekt nicht geöffnet. Ebenso ein Element,
  das ein Merge mit einem Zweig einer früheren Version an zwei Stellen mit verschiedenem
  Inhalt hinterlassen hat: ein Beschriftungsschema in `project.json`, ein Regelwerk in
  `data/electrical.json` oder ein Berichtsformular oder eine Auswertungsdefinition in `data/forms.json` neben seiner
  Datei in `library/general/<kind>/`. Die Meldung nennt beide Dateien; entfernen Sie die
  Kopie im Datensatz oder gleichen Sie sie an die Datei an und committen Sie. Haben sich Dateien
  geändert, seit diese App den Ordner zuletzt geschrieben hat (ein Merge, ein Pull), nennt
  die Antwort von `open_project`, von `save_project`, das sie eingelesen hat, und eines mit
  `--project` ausgeführten Befehls sie (`changed_files`) und enthält die Datenprüfung von
  `check_project_data` (`data_check`: IDs, Verweise, Optionen, Teilprojekte, ohne die
  übrigen Prüfungen; es wird nichts geschrieben); sie werden bei jedem Öffnen genannt, bis
  der Ordner wieder geschrieben wird. `--repair` nummeriert doppelt verwendete IDs neu. Vor
  der ersten Änderung eines Tages erhält der Ordner eine Sicherung seiner Projektdateien,
  `backup.oecz`, die bei der ersten Änderung eines späteren Tages ersetzt wird; die
  Sicherung, die eine andere Version (ein Upgrade oder ein Schritt zurück) oder die erste
  Version mit Sicherungen bei ihrer ersten Änderung anlegt, bleibt sieben Tage. Ein Ordner
  über 1 GB erhält keine Sicherung. Sie öffnet sich wie jedes Archiv (`open_project`). Die veröffentlichten Builds (mit einer Build-ID gebaut, `OPENECRAFT_BUILD_ID`) legen außerdem das gelesene Projekt in `.cache/` ab (eine Datei je Benutzer), wenn sie einen Ordner zum Bearbeiten öffnen und wenn sie ihn ganz schreiben (`save_project` der Befehlszeile, eine Umwandlung an Ort und Stelle), damit das nächste Öffnen eines seither unveränderten Ordners schneller ist. Der Editor legt es neben seinem Fenster ab, sodass weder das Öffnen noch eine Änderung darauf wartet: nach den in den Ordner geschriebenen Änderungen höchstens einmal pro Minute und beim Schließen, immer das Projekt, wie die Dateien es enthalten, nie eine noch nicht geschriebene Änderung; auch einen Ordner liest er neben seinem Fenster. Das erste Öffnen nach einem git checkout oder pull oder nach Änderungen, die der Editor nicht abgelegt hat, liest nur die seitdem geänderten Dateien (alle Dateien außer den Seiten, wenn sich eine der anderen Dateien geändert hat) und legt sie erneut ab. Das Öffnen eines älteren Formats und ein Werkzeug, das einen Ordner nur liest (die Projektverwaltung, `show_file`, `find_device`, ein aus einem Ordner gelesenes Projekt für einen Vergleich, eine Projektvorlage oder ein Unterprojekt, eine Umwandlung in eine andere Datei), legen nichts ab; ein Export läuft auf dem geöffneten Projekt, dessen Öffnen eines ablegt. Cache-Dateien anderer Benutzer, die 30 Tage lang nicht geschrieben wurden, werden entfernt. Dieser Ordner darf jederzeit gelöscht werden und kommt nie in ein Archiv oder eine Sicherung.
- **Verlauf eines Projektordners:** `project_history` listet die in `history/`
  gespeicherten Operationen in der Reihenfolge, in der sie entstanden, jede Änderung mit
  Zeit (UTC), Client, Sitzung, Oberfläche, Autor, Befehl und Operationen (eine kleine
  Operation ganz, ein erstelltes, gelöschtes oder ersetztes Objekt mit seiner Art und den
  IDs, die sie betrifft). Der Autor ist die Einstellung `project.identity` des Editors,
  sonst der Anmeldename, oder `--author` eines Aufrufs; Änderungen vor der Version, die
  ihn festhält, haben keinen. `--object <id>`, `--client`, `--session`, `--author`,
  `--front_end`, `--command`,
  `--since` und `--until` (UTC, `2026-12-03` oder `2026-12-03T14:05`, das Ende
  eingeschlossen) filtern ihn; `--limit` gibt die neuesten passenden Änderungen (200, `0`
  für alle), `matched` wie viele passten. `broken` nennt die Segmente, die fehlen, nach
  dem Anschluss eines anderen geändert wurden oder nicht gelesen werden können, und
  `check` warnt vor ihnen. Der MCP-Endpunkt des Editors bietet es ebenfalls an.
- **Projektpflege:** `compress_project` listet, was das Projekt nicht mehr verwendet:
  Artikel, die nichts nennt, Strukturkennzeichen und Seitenkennungen, die nichts
  verwendet, Wörterbucheinträge von Texten, die es nicht mehr gibt, Eigenschaftsanordnungen,
  die nichts verwendet, und Eigenschaftswerte, die keine Definition erklärt (auch die einer neueren Version und entfernter Eigenschaften); `--dry_run
  false` entfernt sie in einem Rückgängig-Schritt, `--parts`, `--structure`,
  `--translations`, `--schemes` und `--unknown false` lassen eine Art aus. Was die Seiten
  einer Revision zeigen, bleibt und wird aufgelistet (`kept_for_revisions`).
  `remove_resolved_state` entfernt die akzeptierten Prüfmeldungen, zu denen keine
  eingebaute Prüfung mehr einen Befund liefert (die abgeschalteter Prüfungen und von
  Plugins bleiben). `reorganize_project` legt eine Kopie des Projektordners daneben ab
  (`<folder>.reorganized-<date>.bak`), schreibt jede Datei im aktuellen Aufbau und Format
  neu, entfernt die Dateien von Seiten und Datensätzen, die das Projekt nicht mehr hat, und
  führt die Datenprüfung von `check_project_data` aus. Im Editor: Projektdaten › Projektpflege.
- Ein **geteiltes Projekt** hält das Projekt als viele kleine Dateien für die
  Versionsverwaltung (git): den Index `<name>.oecp` mit einem Ordner `pages` (eine Datei
  je Seite und eine zweite, `<id>.graphics.json`, für die Linien, Formen, Bemaßungen und
  Bilder und das Dokument einer Dokumentseite, sobald die Seite solche hat), `data` (eine Datei je Betriebsmittel, Artikel … und je Bereich der
  projektweiten Daten; die Dateien einer Art außer den Artikeln sind auf 16 Ordner verteilt, damit keiner
  zu groß wird; Kabel und Kabelbäume in Dateien nach Bereichen von 16 IDs,
  `data/cables/0.16-31.json`, die wenige Kabel enthalten, solange jede Art ihre IDs aus einem Zähler nimmt, und eines über 64 KB in einer eigenen Datei; ein Artikel im Ordner seines Herstellerpräfixes, benannt nach seiner Artikelnummer, `data/parts/SIE/3RT2015-1BB41.json`: Die Datei enthält die genaue Nummer, der Name ist ASCII: Jedes Zeichen außer Buchstaben, Ziffern und einigen Zeichen wird je Byte als `%` und zwei Hexziffern geschrieben, und eine Nummer mit Kleinbuchstaben erhält einen kurzen Hash im Namen, sodass zwei Nummern, die sich nur in der Groß- und Kleinschreibung unterscheiden, zwei Dateien erhalten) und `files` (eingebettete Dokumente und Bilder als gewöhnliche Dateien)
  daneben. Es enthält dasselbe Projekt wie die `.oec`-Datei:
  `convert_project --path plant.oec --format oecp` schreibt `plant/plant.oecp`,
  `--format oec` oder `--format oecz` wandeln zurück, und
  `--project plant/plant.oecp` arbeitet darauf wie auf einer
  Projektdatei – eine Änderung schreibt nur die Dateien neu, die sie betrifft. Jede
  Datei ist JSON mit einer Eigenschaft je Zeile (ein Punkt bleibt auf einer Zeile)
  und hängt nur vom Inhalt des Projekts ab, sodass das
  Speichern eines unveränderten Projekts nichts ändert. Das erste Speichern oder
  Übernehmen nach dem Öffnen eines Projektordners oder geteilten Projekts einer
  früheren Version schreibt jede Datei in dieser Form neu, und frühere Versionen können
  das Ergebnis nicht öffnen: Aktualisieren Sie alle Kopien auf einmal, zum Beispiel in
  einem Commit auf dem Hauptzweig. Ein geteiltes Projekt braucht
  einen eigenen Ordner; andere Dateien darin (eine README, `.gitattributes`) bleiben
  unberührt. Ein Ordner, der keinen Index hat, aber schon JSON-Dateien in `pages`,
  `data` oder `files` enthält, wird abgelehnt: Sie gehören jemand anderem und würden
  ersetzt oder entfernt.
- Das Speichern eines großen geteilten Projekts kostet, was sich geändert hat, nicht
  was das Projekt enthält: Nur die Seiten und Daten, die sich von der letzten
  Speicherung unterscheiden, werden geschrieben (ein Projekt mit 500 Seiten und 20 000
  Betriebsmitteln speichert eine geänderte Seite in deutlich unter einer Sekunde). Eine
  Speicherung ist ein Schritt: Die geänderten Dateien werden neben die alten
  geschrieben, ein Journal (`.oecp-save`) nennt sie, und erst dann nehmen sie ihre
  Plätze ein; nach einem Absturz ist das Projekt so, wie es vor der Speicherung war,
  oder der nächste Zugriff schließt sie ab.
- **Git** braucht für ein geteiltes Projekt zwei Dinge. Die `.gitattributes`, die das
  Speichern in den Ordner schreibt (sofern es keine gibt), hält git davon ab,
  Zeilenenden umzuwandeln, was jede Datei ändern und die eingebetteten beschädigen
  würde; eine damit geschriebene `.gitignore` lässt das Journal und die temporären
  Dateien einer laufenden Speicherung aus. Und der Merge-Treiber führt die JSON-Dateien
  Datensatz für Datensatz zusammen, sodass Änderungen an verschiedenen Symbolen einer
  Seite, an verschiedenen Feldern eines Symbols oder an verschiedenen Kabeln einer Datei keinen Konflikt ergeben; richten
  Sie ihn einmal je Klon ein:

  ```bash
  git config merge.openecraft.name "OpenECraft split project"
  git config merge.openecraft.driver "openecraft-cli merge_project_file --base %O --ours %A --theirs %B --name %P"
  ```

  Wo beide Seiten denselben Wert geändert haben, behält die Datei den Wert des aktuellen
  Zweigs, der Befehl nennt die Stellen und git markiert die Datei als konfliktbehaftet:
  Öffnen Sie das Projekt, stellen Sie ein, was richtig ist, und führen Sie `git add` für
  die Datei aus. Die ersten Linien, die auf zwei Zweigen auf dieselbe Seite gezeichnet
  werden, sind ein solcher Konflikt: Jeder fügt die `<id>.graphics.json` der Seite hinzu.
  Ohne den Treiber führt git die Dateien als Text zusammen, Zeile für
  Zeile: Änderungen auf getrennten Zeilen werden stillschweigend zusammengeführt, auch
  wenn sie zusammen falsch sind (zwei Objekte mit derselben ID), und Änderungen auf
  derselben oder benachbarten Zeilen hinterlassen beide Fassungen in der Datei; eine
  solche Datei wird genannt, wenn das Projekt geöffnet
  wird: Nehmen Sie eine Fassung (`git checkout --ours` oder `--theirs`) und richten Sie
  den Treiber ein.
  Zwei Arbeitskopien eines Projektordners oder geteilten Projekts, die dieselbe
  Clientnummer nahmen, bevor eine davon pushte, kollidieren: Der Treiber scheitert an
  ihrer Clientdatei (`data/clients/<n>.json`), nennt beide Computer und
  `resolve_client_clash`, das eine Kopie eines der beiden Zweige ausführt; eine
  Clientdatei, die git als Text gemergt hat (ohne den Treiber), wird beim Öffnen des
  Projekts mit demselben Rat genannt. Führen Sie es vor dem Merge nach `git fetch` aus
  (zuvor `git merge --abort`, falls einer begonnen hat; während eines Merge, Rebase, Cherry-Pick,
  Squash-Merge oder Revert oder bei noch nicht gemergten Dateien verweigert es die Arbeit):
  `openecraft-cli --project P.oecproj resolve_client_clash --theirs origin/main`
  (Standard: der Upstream-Branch) gibt dieser Kopie eine neue Clientnummer und nummeriert
  ihre nicht gepushten Objekte und benutzerdefinierten Eigenschaften mit allen Verweisen
  darauf um, auch die Seiten-IDs von Connector-Exporten und die Objekte akzeptierter
  Prüfmeldungen; Texte und Eigenschaftswerte bleiben, wie sie sind, und das Ergebnis
  listet die geänderten IDs. Committen Sie die geänderten Dateien und mergen Sie erneut
  mit einem Merge, nicht mit einem Rebase (`git pull --no-rebase`): Ein Rebase spielt die
  Commits von vor der Umnummerierung erneut ein. Gepusht heißt, was die Merge-Basis mit
  der angegebenen Revision hat: Nur auf einen anderen Zweig gepushte Objekte werden
  ebenfalls umnummeriert; lösen Sie die Kollision daher gegen den Zweig, den die Kopie
  teilt, bevor andere darauf aufbauen. Ein ausgelagertes Teilprojekt mit umzunummerierenden
  IDs muss zuerst wieder eingefügt werden. Die aufgegebene Nummer wird auf dem Computer
  vermerkt: Ein Editor oder eine MCP-Sitzung, die den Projektordner noch offen hat, hört
  beim nächsten Speichern auf zu speichern, und Änderungen nach dem Auflösen gehen
  verloren: Schließen Sie sie vor dem Auflösen oder öffnen Sie das Projekt dort erneut.
  Geteilte Projekte teilen sich in diesem Eintrag einen Schlüssel, daher werden ihre
  offenen Sitzungen nicht gestoppt: Schließen Sie sie vorher. Grenzen: Alle Programme auf
  dem Computer müssen diese Version haben (ein älteres schreibt den Eintrag ohne die
  aufgegebenen Nummern); der Befehl muss mit dem Eintrag laufen, mit dem die Kopie
  bearbeitet wurde (nicht aus WSL oder einem anderen Konto für einen Editor unter
  Windows), sonst nennt er die beiden Computer, statt aufzulösen; andere Klone des
  Projekts auf diesem Computer nehmen beim nächsten Öffnen eine eigene Nummer (eine
  Nummer je offener Sitzung folgt in einem späteren Pull Request von 3.28).
- **Dateiwerkzeuge** für Dateien, die von Hand oder von einem Agenten bearbeitet wurden,
  auf der Kommandozeile und über MCP: `fmt` schreibt jede Datei eines Projektordners oder
  geteilten Projekts (`--path`: der Index, `pages/`, `data/` und `library/`) oder die
  Dateien von `--files` (getrennt durch `;`) in der Form, in der der Editor sie schreibt,
  ohne ihren Inhalt zu ändern: eine Eigenschaft pro Zeile und, in den Dateien, die der
  Merge-Treiber nach ihrem Typ liest (Seiten, Betriebsmittel, Kabel, ...), die Schlüssel
  in der Reihenfolge des Schreibers und Werte mit Standardwert weggelassen; andere Dateien
  behalten die Reihenfolge ihrer Schlüssel. Ein zweiter Lauf ändert nichts; `--check`
  schreibt nichts, listet die Dateien, die nicht in dieser Form sind, und schlägt fehl,
  wenn es welche gibt. Eine Datei eines Typs, die sich nicht als dieser Typ lesen lässt
  (etwa ein Wert einer anderen Art), wird aufgeführt
  (`not_typed`) und bleibt, wie sie ist, und `--check` schlägt bei ihr fehl. `fmt` nimmt
  nur die Dateien eines Projekts dieser Version: Öffnen Sie ein Projekt einer älteren
  Version zuerst mit dem Editor oder der Kommandozeile und speichern Sie es einmal.
  `show_file` gibt eine Datei eines Projekts mit dem Namen hinter jeder Objekt-ID aus
  (Betriebsmittel- und Kabelkennzeichen, Seitenname, Verbindungsnummer,
  Strukturkennzeichen), `find_device` die Datei, die Zeile und den Datensatz eines
  Betriebsmittels nach seinem vollständigen Kennzeichen (`=PLANT+CAB1-K1`) oder aller
  Betriebsmittel eines Namens (`-K1`). `check_files` prüft die Dateien eines Projekts
  (`--path`) und nennt jedes Problem mit Datei und Zeile (`Datei:Zeile: Meldung (Art)`):
  Dateien, die kein gültiges JSON sind, beide Seiten eines Merge-Konflikts enthalten,
  mit einer Byte-Reihenfolge-Markierung beginnen oder nicht die Form haben, die der Leser
  annimmt (zum Beispiel eine Reihenfolge, die keine Liste von Texten ist), ein in einem
  Objekt zweimal geschriebener Schlüssel, ein abgebrochenes Speichern eines geteilten
  Projekts und ein Projekt, das sich aus ihnen nicht öffnen lässt, genannt bei seinem
  Index (`parse`), IDs, die keine ganze Zahl aus Client und Zähler sind (auch als Text aus Ziffern geschriebene IDs), Seiten ohne ID und Schlüssel einer Gruppendatei, die nicht ihren
  Datensatz nennen (`malformed_id`), mehrfach verwendete IDs und ein in einer Map- oder Gruppendatei zweimal
  geschriebener Datensatzschlüssel (`duplicate_id`), Verweise auf Abschnitte, Gehäuse, Aufbauelemente, Gebäudeebenen,
  Zeilen der Strukturkennzeichen, Seiten und Datensätze, die die Dateien nicht haben
  (`missing_object`), IDs einer Client-Nummer ohne ihre Datei in `data/clients/`
  (`client_without_file`) und Datensätze in einer anderen Datei als der, die ihr
  Schlüssel oder ihre ID nennt (`wrong_file`). Es schlägt fehl, wenn es welche gibt,
  mit den Befunden als JSON in der letzten Zeile (`file`, `line`, `problem`,
  `message`), und nimmt wie `fmt` nur die Dateien eines Projekts dieser Version; ein
  Manifest oder ein Index, der kein gültiges JSON ist, wird genannt, bevor seine Version
  gelesen wird. Die Artikel und Symbole der Bibliothek eines Projektordners werden nur
  geparst. Solange eine Datei kein gültiges JSON ist, werden in verschiedenen Dateien mehrfach
  verwendete IDs nicht geprüft, ebenso wenig, solange ein genanntes Problem das Öffnen des Projekts
  verhindert; solange das Manifest oder der Index kein gültiges JSON ist, oder bei einem
  Projekt einer älteren Version, werden nur die Dateien genannt, die kein gültiges JSON
  sind: Führen Sie es nach der Korrektur erneut aus. IDs werden dort
  geprüft, wo die eigenen Objekte des Projekts sind: nicht in den Eigenschaften, nicht in
  den Datensätzen, die Importe in der Form ihrer Quelle behalten (`data/import_sources/`,
  `source_data`), und nicht, wo eine Art von Objekt Texte als IDs hat (Prüfungen, Regeln).
  Ein Befund hat keine Spalte: In einer Datei, die in einer Zeile geschrieben ist, stehen
  alle Befunde bei Zeile 1, und derselbe Befund zweimal in einer Zeile wird einmal genannt. Die Prüfung der
  Dateien gegen ihre Schemas und ein Pre-Commit-Hook folgen später. `file_schemas` schreibt
  ein JSON Schema (Entwurf 2020-12) für jede Art von Datei in einen Ordner (`--path`),
  `<kind>.schema.json`: den Rahmen der Datei (der eine Schlüssel einer Map-Datei, die
  ID-Schlüssel einer Gruppendatei, die Hülle eines Bibliothekselements) um den Datensatz,
  gelernt aus dem Demo- und jedem Beispielprojekt; ein Editor prüft und ergänzt eine Datei
  damit. Die Skill-Sammlung für Agenten enthält sie in `skill/schemas/`. Die Werte der
  Eigenschaftszeilen beschreiben die eingebauten Eigenschaftsdefinitionen: jede unter ihrer
  ID mit Schlüssel, Typ, Auswahlwerten und Einheit. `--project` statt `--path` schreibt die
  Schemas eines Projekts, auch mit seinen eigenen Eigenschaftsdefinitionen, in sein
  `.cache/schemas/` und eine `.vscode/settings.json`, die jeder Datei ihr Schema zuordnet,
  wenn der Ordner keine hat.

  ```bash
  openecraft-cli fmt --path plant --check
  openecraft-cli show_file --path plant/pages/12.json
  openecraft-cli find_device --path plant --tag -K1
  openecraft-cli check_files --path plant
  openecraft-cli file_schemas --path schemas
  openecraft-cli file_schemas --project plant
  ```

- **IDs neuer Objekte.** Jeder Computer, der ein geteiltes Projekt oder einen
  Projektordner bearbeitet, erzeugt seine Objekte unter einer eigenen Clientnummer,
  sodass zwei Personen, die auf ihren Zweigen Objekte hinzufügen, ihnen nicht dieselben
  IDs geben. Die Nummer wird beim ersten Bearbeiten durch einen Computer zufällig unter
  den unbenutzten von 1 bis 63 gewählt und in `data/clients/<n>.json` mit einer ID
  eingetragen, die aus einer zufälligen ID des Computers und dem Projekt gebildet ist,
  sodass ein neuer Klon auf demselben Computer sie wieder nimmt. Der Zähler der IDs
  einer Arbeitskopie gehört nicht zu den Projektdateien: Jeder Computer führt ihn in
  `computer.json` in seinem lokalen Datenordner (unter Windows `%LOCALAPPDATA%`, das ein
  servergespeichertes Profil nicht mitnimmt), den Editor und Befehlszeile gemeinsam
  nutzen, sodass auch nach einem Zweigwechsel oder einem Rückgängig keine ID zweimal
  vergeben wird. Wo diese Datei nicht geschrieben werden kann (kein Datenordner, ein
  Browser, der nichts speichert), nimmt ein Lauf eine unbenutzte Nummer nur für sich und
  trägt keine ein.
  - Zwei Computer, die dieselbe Nummer gewählt haben, bevor einer von beiden gepusht hat
    (etwa 1 zu 63 für zwei Kopien), kollidieren in einem Merge: Der Merge-Treiber
    scheitert an `data/clients/<n>.json` und nennt `resolve_client_clash`, das die lokale
    Kopie vor dem Merge umnummeriert (siehe den Merge-Treiber oben).
  - Zwei Kopien eines Projekts, die auf einem Computer gleichzeitig bearbeitet werden
    (zwei Klone oder Worktrees in zwei Editoren, oder der Editor und eine MCP-Sitzung),
    teilen sich seine Nummer und können dieselben IDs vergeben. Führen Sie nach ihrem
    Merge `openecraft-cli -p plant/plant.oecp check_project_data` aus: Es meldet mehrfach
    verwendete IDs, und `--repair` nummeriert sie neu.
  - Nur die Sitzung, die ein Projekt bearbeitet, nimmt eine Nummer; das Lesen (der
    Vergleich, eine Vorlage, die Projektdatenbank) tut es nicht. Ein aus einer Vorlage
    erstelltes Projekt zählt als Client 0 weiter, bis es als Projektordner oder geteiltes
    Projekt gespeichert wird; dann nimmt es wie jede Arbeitskopie die Nummer des
    Computers. Eine einzelne Projektdatei bleibt Client 0.
- **Änderungen eines anderen Programms, während das Projekt geöffnet ist**
  (ein `git pull`, ein zweiter Editor): Das Speichern schreibt nur die Dateien, die diese Seite
  geändert hat, und behält die anderen; der Editor und eine MCP-Sitzung lesen das
  Projekt dann erneut, sodass es beides zeigt. Eine auf beiden Seiten geänderte Datei
  wird nicht überschrieben: Die Speicherung schlägt fehl und nennt die Dateien.
  Speichern Sie unter einem anderen Namen, oder öffnen Sie das Projekt erneut und
  wiederholen Sie die Änderungen. Der Editor behält die Rückgängig-Schritte (Rückgängig
  nimmt nicht zurück, was das andere Programm geändert hat) und merkt sich die Dateien
  zwischen den Läufen, sodass ein Pull, der gemacht wurde, während er geschlossen war,
  ebenso behandelt wird.
- Parameter sind `--name value` (auch `--name=value`, oder alle auf einmal mit
  `--json '{…}'`); Listen als `--ids 3,4` und Punkte als `--points "0,0 40,0"`; Listen von Codes,
  Kennzeichen oder Sprachen werden durch Kommas oder Leerzeichen getrennt. Werte
  außerhalb ihres Bereichs werden mit dem zulässigen Bereich abgelehnt, nicht begrenzt,
  und ein Befehl, der fehlschlägt, lässt das Projekt unverändert. Zahlen in Antworten
  werden auf die Genauigkeit gerundet, mit der sie gespeichert sind.
- Ein Befehl, der das Projekt ändert, nimmt den Parameter `start_revision` (`--start_revision true`):
  Würde die Änderung freigegebene Seiten ändern, wird im selben Schritt die nächste Revision
  gestartet (als Entwurf, sie behält den Stand der freigegebenen Seiten; nur die Seiten, die die
  Ablehnung nennt, werden entsperrt) und der Befehl läuft erneut, ein Rückgängig-Schritt. Ohne ihn
  wird der Befehl mit den Namen der Seiten und dem Parameter abgelehnt. Seiten, die ein Teilprojekt
  hält, werden nie entsperrt.
- Seit früheren Versionen umbenannte Parameter werden weiterhin unter ihren alten Namen
  angenommen: `rename_device` `old` / `new` (jetzt `tag` / `new_tag`), `rename` von
  `set_potential`, `set_fluid_group` und `set_pct_loop` (jetzt `new_name`),
  `replace_text` `text` / `with` (jetzt `find` / `replace`).
- Artikelserver: `--server` / `--token`, die Umgebungsvariablen `OPENECRAFT_SERVER` /
  `OPENECRAFT_TOKEN` oder das Werkzeug `parts_connect` (auch mit `user` / `password`);
  Standard ist der öffentliche Artikelserver `https://parts-server.openecraft.org`
  ([öffentlicher Artikelserver](parts-server.md#öffentlicher-artikelserver)), nur zum
  Lesen: Änderungen (`parts_import`, `parts_save`, `parts_attach`, …) gehen nur an einen
  Server, der mit `--server`, `OPENECRAFT_SERVER` oder `parts_connect` / `parts_sign_in_access` mit seiner `url`
  genannt wurde, damit die Artikeldatei einer Firma nie aus Versehen auf dem öffentlichen
  Server landet. Auch Anmeldedaten (`--token`, `parts_connect` mit `user` oder `token`)
  gehen nur dorthin.
  `parts_connect` mit `kind: Eplan` liest stattdessen das EPLAN Data Portal (das Token
  ist das persönliche Zugriffstoken; nur Suche, `parts_get`, `parts_file` und
  `parts_check_updates`). Die Werkzeuge des Data Portals suchen mit Facetten
  (`parts_search`), verwalten Kataloge, Dateien, Favoriten und Benutzer
  (`parts_catalog_save`, `parts_attach`, `parts_favorites`, `parts_user_save`, …),
  vergleichen die Projektartikel mit dem Server (`parts_check_updates`) und teilen die
  Formulare der Firma (`parts_company_forms` (`publish`)). Hinter Cloudflare Access meldet
  `parts_sign_in_access` im Webbrowser an und speichert die Anmeldung für den
  Windows-Benutzer, spätere Anfragen nutzen sie; `parts_sign_out_access` entfernt sie.
- Hilfe und Meldungen folgen `--lang` oder der Systemsprache; der MCP-Server antwortet
  auf Englisch, sofern `--lang` nicht angegeben ist.

- `OPENECRAFT_MCP_ROOT` ist der Ordner, in dem die Dateien der MCP-Werkzeuge liegen
  müssen (`path`, `output`, `folder`, `database`, `target` und Vorlagendateien);
  Standard ist der Arbeitsordner des Servers, `*` erlaubt jeden Ordner. Ein Agent, der
  durch gelesenen Text (ein Projekt, ein Artikel, eine Webseite) irregeführt wurde, kann
  anderswo keine Dateien lesen oder überschreiben, etwa andere Projekte oder
  Plugin-Ordner. Relative Pfade liegen in `OPENECRAFT_MCP_ROOT`, auch wenn der Client
  den Server in einem eigenen Ordner startet (Claude Desktop); die Anweisungen des
  Servers nennen dem Agenten den Ordner.
- `OPENECRAFT_MCP_TOOLS` wählt die Werkzeuge, die der MCP-Server anbietet. Standardmäßig
  bietet er die Kernwerkzeuge für Schaltpläne (`core`, etwa 50: Projekte, Seiten,
  Symbole, Leiter, Kabel, Artikel, Prüfung, Berichte, Exporte; etwa 30 kB) und erreicht
  die anderen (alle zusammen beschreiben sich in etwa 260 kB) über drei eigene
  Werkzeuge: `find_tools` (Namen, oder die Werkzeuge, deren Name oder Beschreibung die
  Wörter einer Anfrage enthält), `describe_tool` (Beschreibung und Parameter) und
  `call_tool` (ruft ein beliebiges Werkzeug über seinen Namen auf). Durch Kommas
  getrennte Namen wählen andere Werkzeuge, `parts_*` alle Werkzeuge, die mit `parts_`
  beginnen, `*` alle (z. B. `core,panel*,parts_*`). Wer Werkzeuge nennt, beschränkt
  den Server auf sie: `find_tools`, `describe_tool` und `call_tool` finden, beschreiben
  und rufen dann nur die genannten Werkzeuge auf. Der Server spricht die zustandslose
  MCP-Revision `2026-07-28` (`server/discover`, kein Handshake) und die
  Handshake-Revisionen `2025-11-25`, `2025-06-18`, `2025-03-26` und `2024-11-05`.
- Jedes Werkzeug des MCP-Servers hat einen Titel (seinen Namen in Wörtern) und
  Annotationen, nach denen ein Client entscheidet, ob er seinen Benutzer vor einem
  Aufruf fragt: `readOnlyHint` für ein Werkzeug, das nichts am Projekt ändert (`list_…`, `get_…`,
  `check`, `parts_search` und andere), `destructiveHint` für eines, das ändern, ersetzen
  oder entfernen kann, was da ist (ein Werkzeug, das eine Datei schreiben kann, gehört
  dazu), `openWorldHint` für eines, das den Artikelserver, Autodesk Vault oder das Programm
  eines externen Plugins erreicht.
- Ohne Artikelserver verwenden `parts_search` und `parts_get` die Artikel des Projekts
  und den eingebauten Katalog (`parts_search --local` immer), und `assign_part` nennt
  ähnliche Artikel für eine Nummer, die es nicht kennt. Eine Suche mit Wörtern in einem
  Projektordner geht über den Suchcache `.cache/parts-index.json`, den sie anlegt oder
  aktualisiert (mit einer `.cache/.gitignore`): die einzigen Dateien, die sie schreibt,
  kein Teil des Projekts und aus den Artikeldateien neu aufgebaut, wenn sie fehlen.
- `check_parts --path` prüft Artikel mit der Qualitätsprüfung des Artikelservers: einen
  Artikelordner (eine Datei je Artikel unter `parts/`, wie ein Projektordner seine Artikel
  schreibt) oder eine Katalogdatei in der Form der mitgelieferten Kataloge. Fehler sind
  Dateien, die keinen Artikel enthalten (`read`), anders benannt oder geschrieben sind,
  als ein Projekt sie schreibt (`file_name`, `canonical`), ein Bild oder 3D-Modell in der
  Artikeldatei statt daneben (`beside`), eine Artikeldatei an der Stelle eines 3D-Modells
  (`clash`), ein Varianteneintrag, der nicht lesbar ist, oder eine doppelte ID (`variant`), Dateien, die zu keinem Artikel gehören (`stray`), Artikel, die der
  Artikelserver ablehnen würde (`part`), und Artikelnummern, die doppelt oder in anderer
  Schreibweise vorkommen (`duplicate`, `number_case`); dann schlägt es fehl, mit den
  Befunden als JSON in der letzten Zeile. Warnungen sind Werte, die nicht zusammenpassen,
  ein Strom weit über Leistung durch Spannung (`current_power`). `--check` zeigt die
  Befunde einer Prüfung allein. Eine fehlende Lizenz ist nur mit `--shared true` ein
  Fehler, für Artikel, die für die gemeinsamen Artikel von OpenECraft bestimmt sind.
- `new_project --path` ersetzt keine vorhandene Datei, sofern nicht `overwrite`
  angegeben ist. `search_projects` durchsucht den aktuellen Ordner, sofern keine
  Datenbank und kein Ordner angegeben ist.
- **Simulation**: `simulate` spielt Schritte (`--steps "press -S3; wait 0.5; expect -M1 forward"`)
  oder ein Szenario des Projekts (`--scenario`) auf der Schaltung im Ruhezustand ab und
  antwortet mit dem, was die Erwartungen ergeben haben, und dem Zustand der
  Betriebsmittel; `simulation_step` macht dort weiter, wo der Aufruf davor endete
  ([Schaltungssimulation](features/simulation.md)).
- **Beleuchtung**: `set_room_lighting` gibt einem Raum seine Nutzung, `arrange_luminaires`
  das Leuchtenfeld, das erreicht, was die Nutzung fordert, `calculate_lighting` die
  Beleuchtungsstärke, `add_furniture` und `add_task_area` stellen Möbel und Bereiche der
  Sehaufgabe in einen Raum, `add_observer` einen Beobachter, dessen Blendung bewertet
  wird (UGR), `add_escape_route` einen Rettungsweg, den `calculate_emergency_lighting`
  mit der übrigen Notbeleuchtung berechnet, `calculate_daylight` den Tageslichtquotienten
  der Räume durch ihre Fenster, deren Glas `set_glazing` festlegt,
  `calculate_with_daylight` die Räume mit ihren Leuchten und dem Tageslicht zusammen bei
  der Beleuchtungsstärke im Freien, die `set_daylight` festlegt,
  `calculate_daylight_at_moment` die Räume unter der Sonne und dem Himmel des Zeitpunkts,
  den `set_daylight` festlegt, mit dem Sonnenschutz, den `set_blind` den Fenstern gibt,
  `sun_position` sagt, wo die Sonne steht, und `calculate_daylight_year` liefert die
  Tageslichtautonomie und die Sonnenstunden der Räume über das Wetterjahr, das
  `import_weather` aus einer Wetterdatei (EPW) liest oder `set_weather` zusammenstellt;
  `report --kind lighting` listet die Räume, und
  `export --format lighting_report_pdf` schreibt eine Seite je Raum mit der Karte;
  `export --format lighting_stf` und `--format lighting_ifc` schreiben die Räume und
  ihre Leuchten für DIALux und Relux ([Beleuchtungsberechnung](features/lighting.md)).
- **Referenzzeichnungen**: `add_reference_drawing --path ../architect/ground.dwg --page 3`
  legt eine DXF oder DWG eines anderen Gewerks unter eine Seite (`--building`, `--level`:
  unter eine Etage), mit der Datei verknüpft und als eingebettete Kopie gespeichert;
  `reload_reference_drawings` (`--changed`: nur die, deren Datei sich geändert hat) liest
  die verknüpften Dateien erneut, `set_reference_drawing` verschiebt, skaliert und dreht
  eine und schaltet ihre Layer. `export --format dxf --options "reference=ground"`
  schreibt die Seite in den Koordinaten dieser Zeichnung
  ([Referenzzeichnungen](features/data-exchange.md#ausgabe--datenaustausch)).
- **Revisionsmarkierungen je Export**: `export --format pdf --options "since=A"`
  markiert die Änderungen seit Revision A nur in dieser Datei, `style=Red` zeichnet sie
  in diesem Revisionsstil des Projekts; ein leerer Wert (`since=`, `style=`) nimmt die
  letzte freigegebene Revision oder den eingebauten Stil. Die Exporte PDF, SVG, PNG, HTML, DXF
  und DWG nehmen beide; ohne sie folgt ein Export der Wahl des Projekts
  (`set_revision_marking`), die bleibt, wie sie ist
  ([Revisionen](features/revisions-and-review.md)).
- **Auswertungsblöcke nach Strukturebene**: `list_report_tree` zeigt die
  Auswertungsblöcke als Baum nach Funktion und Ort mit ihren Seiten, feste Seiten aus
  einem anderen Projekt als `frozen` markiert; `update_report_level --function A1`
  erzeugt die Seiten der Blöcke auf `=A1` und darunter (`=A1.P2`, nicht `=A10`) neu,
  `--location CAB1` grenzt die Ebene ein, und die anderen Blöcke und festen Seiten
  bleiben, wie sie sind; `delete_report_level` löscht die Blöcke einer Ebene mit den
  Seiten, die sie erzeugt haben. Jeder Befehl ist ein Rückgängig-Schritt.

Der MCP-Server ist `openecraft-cli` der Pakete: unter Windows die Setup-Komponente
*Kommandozeile und MCP-Server* (Installationsart *Vollständige Installation*, nicht Teil
von *Editor*), in `%LOCALAPPDATA%\Programs\OpenECraft\` (oder
`C:\Program Files\OpenECraft\` für alle Benutzer); unter macOS
`/Applications/OpenECraft.app/Contents/MacOS/openecraft-cli`; unter Linux
`/usr/bin/openecraft-cli` (deb, rpm), `~/.local/bin` (tar.gz), `<AppImage> cli`,
`flatpak run --command=openecraft-cli io.github.nilres.OpenECraft` oder `openecraft.cli`
(snap). Registrieren Sie ihn bei einem Agenten, z. B. Claude Code (gestartet im Ordner
der Projekte):

```bash
claude mcp add openecraft -- /path/to/openecraft-cli mcp
claude mcp add --scope user -e OPENECRAFT_MCP_ROOT=/home/me/projects openecraft -- openecraft-cli mcp
```

oder in der `mcpServers`-Konfiguration anderer Clients (Claude Desktop:
`claude_desktop_config.json` in `%APPDATA%\Claude\`, `~/Library/Application Support/Claude/`
oder `~/.config/Claude/`; Cursor: `~/.cursor/mcp.json`; VS Code: `.vscode/mcp.json` mit
`servers` statt `mcpServers`):

```json
{ "mcpServers": { "openecraft": { "command": "openecraft-cli", "args": ["mcp"],
    "env": { "OPENECRAFT_MCP_ROOT": "/home/me/projects" } } } }
```

Ohne Installation gibt es den Server als MCP-Bundle des Releases
(`OpenECraft-MCP-<version>-windows-x86_64.mcpb`, `-linux-x86_64.mcpb`,
`-macos-universal.mcpb`): Claude Desktop und andere Clients, die das Format kennen,
installieren es per Doppelklick und fragen nach dem Projektordner
(`OPENECRAFT_MCP_ROOT`) und den Werkzeugen (`OPENECRAFT_MCP_TOOLS`). Jedes Release trägt
diese Bundles als `io.github.nilres/openecraft` in die offizielle MCP Registry ein.

Der Server bietet auch die Prompts der Plugins an (`prompts/list`, `prompts/get`; auf der
Kommandozeile `list_prompts` und `get_prompt`): häufige Aufgaben wie `review_project`,
`fix_errors`, `explain_page` und `draw_circuit`, für das Projekt geschrieben.

Ein Agent kann statt an einer Datei auch an dem im Editor geöffneten Projekt arbeiten:
*Einstellungen › KI-Assistent › KI-Agenten das geöffnete Projekt nutzen lassen* startet
einen MCP-Endpunkt des Editors auf diesem Computer (`http://127.0.0.1:8767/mcp`, nur für
Anfragen mit seinem Token; die Einstellungen zeigen die Zeilen unten mit eingesetzter
Adresse und Token). Änderungen des Agenten warten im Bereich *KI-Assistent*, bis Sie sie
erlauben, außer *Änderungen von Agenten ohne Rückfrage ausführen* ist eingeschaltet; jede
ist ein Rückgängig-Schritt. Der Editor bietet die Werkzeuge des
Projekts, hier und seinem eingebauten *KI-Assistenten*, auch `undo` und `redo` der eigenen Schritte
des Agenten in der Historie des Editors (nie über einen Schritt des Benutzers oder eine noch offene
Bearbeitung hinweg), `assign_part` (Artikel des Projekts
und des eingebauten Katalogs), `table_get`, `project_info`, `set_project_info` und
`add_title_block_image` und `batch`, ein Rückgängig-Schritt des Agenten, der wartet, bis die Befehle darin erlaubt sind (mit `dry_run` ändert er nichts, braucht keine Freigabe und antwortet mit den Änderungen, die die Befehle machen würden), und `run_code`, ein Programm des Agenten als ein Rückgängig-Schritt, das jedes Mal auf den Benutzer wartet, auch mit `dry_run`; er liest und schreibt für den Agenten keine Dateien. Er steuert auch den
Editor: `open_page` öffnet eine Seite nach Name, nach Gerät (die Seite seiner Hauptfunktion) oder
nach Position, `close_page` schließt den Reiter einer Seite (ohne Angabe der angezeigten; `others`
schließt stattdessen alle anderen Reiter, der letzte Reiter bleibt offen), `save_project` speichert das
Projekt in seine eigene Datei wie *Datei › Speichern*, sobald Sie es erlauben (ein Projekt ohne Datei
speichern Sie zuerst mit *Speichern unter*), `set_selection` wählt Elemente oder die Funktionen eines Geräts darauf statt der Auswahl aus (nichts: keine),
`get_selection` und `show_items` sagen und zeigen, was der Benutzer ansieht, und `preview` zeichnet
die Seite als SVG mit den Optionen `black_white`, `centre_view` (um die Auswahl),
`invisible_objects` (Ebenen, die nicht gedruckt werden) und `cross_references` (`false` lässt sie
weg); der Server an einer Projektdatei bietet `preview` auch, mit `page`. Die Werkzeuge, die
er dem Server an einer Projektdatei überlässt (`new_project`, `open_project`, die
Werkzeuge `parts_…` und `vault_…` und die, die Dateien lesen), nennen `find_tools` und
`describe_tool` mit dem Grund: Das Projekt wird im Editor geöffnet. `mcp --attach` gibt die Nachrichten eines Agenten, der ein
Programm startet (Claude Desktop), an den Editor weiter; `OPENECRAFT_EDITOR_URL` und
`OPENECRAFT_EDITOR_TOKEN` können seine Optionen ersetzen.

```bash
claude mcp add --transport http openecraft http://127.0.0.1:8767/mcp --header "Authorization: Bearer <token>"
openecraft-cli mcp --attach http://127.0.0.1:8767/mcp --token <token>
```

Der Agent kann jede Datei lesen und schreiben, auf die der Serverprozess zugreifen kann;
starten Sie ihn in einem Arbeitsverzeichnis (und mit einem Artikelserver-Token), dessen
Nutzung durch den Agenten für Sie in Ordnung ist.
[Lassen Sie einen KI-Agenten Ihren Schaltplan zeichnen](../launch/ai/README.md) enthält
ein ausgearbeitetes Beispiel mit seinem Protokoll, Beispiel-Prompts und der Einrichtung
weiterer Clients.

## Fehlercodes und die Protokolldatei

Ein Befehl, der fehlschlägt, nennt die Art seines Fehlers mit einem Code, für Skripte und
Agenten; die Meldung bleibt, wie sie war, und folgt der Sprache, der Code wird nicht
übersetzt. Die Kommandozeile endet mit dem Exit-Status des Codes (die Meldung wie bisher auf
stderr), der MCP-Server gibt den Code im strukturierten Inhalt des fehlgeschlagenen
Werkzeugaufrufs an (`"structuredContent": {"code": "not_found", "message": "…"}`, neben dem
Text), und ein Plugin nennt ihn in seiner Antwort (`"code"`, siehe
[Plugins](plugins.md#protokoll)).

| Code | Exit-Status | Bedeutung |
| --- | --- | --- |
| `failed` | 1 | jeder andere Fehler |
| `locked` | 10 | freigegebene, geschützte oder erzeugte Seiten und Objekte, eine von einem anderen Benutzer gesperrte Seite |
| `name_conflict` | 11 | der Name ist vergeben |
| `not_found` | 12 | kein Objekt, Element, Befehl oder Werkzeug mit diesem Namen oder dieser ID, oder ein unbekannter Parameter oder Wert eines Parameters |
| `refused` | 13 | nicht erlaubt: die Rechte des Benutzers (ein Server antwortete mit 401 oder 403), eine Datei außerhalb des Ordners des MCP-Servers, eine Änderung im Modus *Fragen* des Editors, ein Aufruf, den der Benutzer des Editors nicht erlaubte |
| `out_of_range` | 14 | ein Wert außerhalb seines Bereichs |
| `needs_upgrade` | 15 | die Datei oder das Plugin wurde für eine neuere Version geschrieben |
| `cancelled` | 16 | angehalten, bevor es fertig war: ein Plugin, das nicht rechtzeitig antwortete, eine Anfrage, die der Benutzer des Editors anhielt |
| `conflict` | 17 | die Änderung erzeugt eine Meldung einer Art, die das Prüfschema auf Fehler verhindern setzt (`set_message_type`) |

`OPENECRAFT_LOG` nennt eine Protokolldatei der Kommandozeile und des MCP-Servers: Sie erhält
Namen und Code jedes fehlgeschlagenen Befehls und die Panics (auch fehlgeschlagene
Debug-Asserts), je eine Zeile mit Zeit (UTC), Stufe, Modul und Meldung. `OPENECRAFT_TRACE`
fügt die Traces der Module von OpenECraft hinzu, die es durch Kommas getrennt aufführt
(`tools`: jeder Werkzeugaufruf mit den Namen seiner Parameter und der Meldung eines Fehlers,
`session`: geöffnete Projekte, `mcp`: die Nachrichten; `*` alle). Die Traces nennen
Parameter, nicht ihre Werte, doch die Meldung eines Fehlers kann einen abgelehnten Wert
wiederholen; andere Crates (etwa der HTTP-Client, der Tokens schreiben würde) werden nie
aufgezeichnet. Eine Protokolldatei von 10 MB wird nach `<Datei>.old` verschoben (die vorige
wird ersetzt) und neu begonnen.

```bash
OPENECRAFT_LOG=cli.log OPENECRAFT_TRACE=tools,session openecraft-cli -p pump.oec rename_device --tag -K9 --new_tag -K10
echo $?   # 12: not_found
```

## Plugins

Plugins fügen dem Editor (Registerkarte *Plugins*: *Plugin-Befehle* listet jeden Befehl
nach Plugin mit einer Suche, der Stern heftet einen an die Registerkarte; Registerkarte
*Prüfung*), der Kommandozeile und dem MCP-Server gleichzeitig Befehle, Prüfungen,
Berichte und Exporte hinzu. Eingebaute Plugins sind Rust-Code in
`crates/openecraft-api`; externe Plugins sind Programme in beliebiger Sprache, die
JSON-Anfragen über stdin / stdout beantworten:

```bash
OPENECRAFT_PLUGINS=examples/plugins openecraft-cli -p pump.oec plugins
openecraft-cli --plugins examples/plugins -p pump.oec report --kind page_notes
```

Siehe [docs/plugins.md](plugins.md) für die API und das Protokoll.
