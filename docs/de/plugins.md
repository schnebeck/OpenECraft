# Plugins

OpenECraft wird über das Crate `openecraft-api` erweitert. Ein Plugin fügt hinzu:

| Erweiterung | Was sie ist | Editor | Kommandozeile / MCP |
| --- | --- | --- | --- |
| Befehl | Funktion auf dem Projekt mit typisierten Parametern, liefert JSON | Bereich *Plugin-Befehle* (Registerkarte *Plugins*: jeder Befehl nach Plugin mit einer Suche; Favoriten, in der Reihenfolge, die ihnen *Nach oben* / *Nach unten* im Bereich geben, zuletzt verwendete Befehle und ein Menü je externem Plugin auf der Registerkarte; ein Formular für die Parameter, dessen Pflichtparameter `page`, `id` und `ids` die angezeigte Seite und ihre Auswahl ausfüllen; die Eigenschaften eines Symbols zeigen seine Element-ID) und die Befehlssuche | ein eigener Befehl / ein eigenes Werkzeug |
| Prüfung | fügt der Projektprüfung Meldungen hinzu | Bereich *Meldungen* | `check` |
| Bericht | aus dem Projekt erzeugte Tabelle, oder eine, die vom Projekt abhängt (`reg.report_source(…)`) oder ein Code-Schritt von Auswertungsdefinitionen (`reg.report_step(…)`) | Bereich *Berichte*, Berichtsseiten und Auswertungsblöcke | `report --kind <name>` |
| Exporter | aus dem Projekt erzeugte Datei | *Datei › Export* | `export --format <name>` |
| Importer | Projektdatei eines anderen Programms, als neues Projekt gelesen | *Datei › Import › Projekt eines anderen Programms importieren…* und *Datei › Öffnen* | `import_project` |
| Merger | Datei eines anderen Systems, deren Datensätze in das offene Projekt importiert werden, zuerst als Vorschlag gezeigt | *Datei › Import › In offenes Projekt importieren* | `import_into` |
| Prompt | Aufgabe für einen KI-Assistenten, aus dem Projekt und den Parametern geschrieben | `/name` im Bereich *KI-Assistent* | `list_prompts`, `get_prompt`; MCP `prompts/list`, `prompts/get` |
| Menüband-Schaltfläche | Schaltfläche mit einem Titel in einer Gruppe, die einen Befehl desselben Plugins startet (`Registry::ribbon_button`) | Registerkarte *Plugins* | aufgelistet von `plugins` |

Ein Importer liest die Bytes einer Datei und antwortet mit einem eigenen Projekt und, in
Sätzen, mit dem, was die Datei enthält und das Projekt nicht (`Registry::importer`, mit
den Dateiendungen, die er liest); die Frontends wählen ihn nach der Endung der Datei. Die
Parameter eines Importers (`Registry::importer_with`) sind das, was der Benutzer wählen
kann: Der Editor fragt vor dem Import nach ihnen, die Kommandozeile nimmt sie als
`--options`. Ein Importer kann außerdem sagen, was über eine Datei zu wissen ist, bevor
sie importiert wird (`Registry::notes`): Der Editor zeigt diese Sätze über den
Parametern, die Kommandozeile mit `import_project --inspect`. Das eingebaute Plugin
`project_imports` liest die Projekte von Elektroplanung (`.epr`) und die Projektexporte von EPLAN (`.epj`); bei
`.epr` nennt es auch die Blätter, die nicht auf ihre Seite passen.

Ein Merger (`Registry::merger`) liest eine Datei eines anderen Systems in Datensätze (`interchange::Incoming`: das System und je Datensatz seine fremde ID, sein Schlüssel und seine Felder) und schreibt nie. Der Host ordnet jeden Datensatz einem Objekt des offenen Projekts zu, zuerst über den Fremdschlüssel des Systems, dann über seinen Schlüssel (das Betriebsmittelkennzeichen), sonst ist er neu; ein Datensatz, der auf mehr als eine Weise passt, wird als mehrdeutig gelistet, nie geraten. `import_into` zeigt den Vorschlag (hinzugefügt, geändert mit altem und neuem Wert, unverändert, mehrdeutig) und macht ihn mit `dry_run` false zu einem Rückgängig-Schritt, der auch die Fremdschlüssel der neuen Objekte speichert. Das eingebaute Plugin `project_imports` hat `device_list`, eine Betriebsmittelliste als CSV (Spalten `tag`, `id`, `description`, `part`). Ein Importschema des Projekts (`set_import_scheme`, `list_import_schemes`, `remove_import_scheme`; *Importschema* in der Vorschau) liest eine Datei, deren Spalten anders heißen: die Spalte des Schlüssels, der fremden ID und jedes Felds, jeweils mit einer Umrechnung, einem Ausdruck der Formatsprache über den `value` der Spalte (`upper(trim(value))`, `"-" & value`, `regex_replace(value, "^=A1", "")`; ein leerer Wert bleibt leer; Schritte älterer Versionen wie `trim|upper|prefix:-` werden beim Lesen des Schemas in den Ausdruck umgewandelt; ein Feld, dessen Umrechnung sich nicht lesen lässt oder fehlschlägt, wird mit dem Status `invalid` und seinem `error` gelistet und ausgelassen, eine Schlüssel- oder ID-Spalte mit einer solchen Umrechnung bricht den Import ab), und was mit einem Objekt mit einem Schlüssel des Systems geschieht, das die Datei nicht mehr nennt (`leave`; `mark`: gelistet; `delete`: zum Löschen vorgeschlagen, erst gelöscht, wenn ausgewählt); `import_into` nimmt es als `scheme`. Ein Merger behält jede Spalte eines Datensatzes so, wie die Datei sie nennt, in `source`, das ein Schema liest. Dieselben Zeilen beschreiben zwei eingebaute Importe, die keine Merger sind: `import_integration` (ERP, PDM, PLM) antwortet mit ihnen in `rows` (ein Datensatz, der zu nichts passt, ist mehrdeutig) und speichert die Dokumentnummern der Seiten, die er ändert, als Fremdschlüssel des Connectors, sodass eine inzwischen umbenannte Seite über ihre Nummer gefunden wird; `import_automationml` mit `dry_run` antwortet mit einem Vorschlag, dessen `whole` true ist (er wird als Ganzes angewendet: Stationen, Bussysteme, Baugruppen), und speichert die ID jeder Baugruppe als Fremdschlüssel des Systems `automationml`, sodass eine Karte, deren Betriebsmittelkennzeichen sich geändert hat, wiedergefunden wird. Ein Projekt hat eine eigene ID (`ProjectInfo::id`, jedes neue Projekt bekommt eine; ein Projekt einer älteren Version hat keine): Die GUID eines Objekts in Austauschdateien wird aus ihr und der ID des Objekts abgeleitet (`objectid::guid`, `Project::guid`), bleibt also, wenn das Objekt umbenannt wird, und der Import findet das Objekt über sie, ohne einen Schlüssel zu speichern (`objectid::object_of_guid`), auch wenn es inzwischen gelöscht wurde (als mehrdeutig aufgeführt). Ein Projektordner hat die ID seines Projekts (ein Ordner einer älteren Version, dessen Projekt eine andere ID hat, lässt dem Projekt seine eigene, sodass zuvor geschriebene Austauschdateien ihre GUIDs behalten); *Speichern unter…* in eine andere Datei, *Projekt kopieren* und *Neue Projekt-ID* geben dem Projekt eine neue ID, sodass die GUIDs der Kopie nicht die des Originals sind, während ein Klon, eine Sicherung oder eine Arbeitskopie sie behält. Das System dieser IDs ist `openecraft` (`interchange::OWN`): Der Exporter `device_list` schreibt die Geräteliste standardmäßig mit ihnen (`system` nennt ein anderes System, dessen Schlüssel die Datei erhält, auch in einem Exportprofil), sodass eine anderswo bearbeitete Liste über den Merger `device_list` mit dem System `openecraft` zurückkommt; der AutomationML-Export gibt jeder Baugruppe die GUID ihres Geräts.

Ein Prompt (`Registry::prompt`) ist eine häufige Aufgabe für einen KI-Assistenten: Sein
Text, für das Modell und auf Englisch, wird aus dem Projekt und den Parametern des
Benutzers geschrieben. Das eingebaute Plugin `assistant_prompts` hat `review_project`,
`fix_errors`, `explain_page`, `draw_circuit` und `suggest_parts`.

Namen sind snake_case und unter allen Plugins eindeutig; Befehle dürfen nicht den Namen
eines eingebauten Werkzeugs tragen. Änderungen, die ein Befehl am Projekt vornimmt, sind
ein Rückgängig-Schritt: Jede Oberfläche führt einen Befehl als Transaktion des
Operationsprotokolls des Projekts aus (mit dem Namen des Befehls und der Oberfläche),
ein fehlgeschlagener Befehl ändert nichts, und die Nacharbeiten danach (Geräte folgen
Strukturrahmen und Regionen, Kabelverschraubungen) gehören zum selben Schritt. Das Projekt, das ein
externes Plugin zurückgibt, wird als Unterschied zu dem Projekt aufgezeichnet, das es
bekommen hat. Eine Änderung, die kein Rückgängig-Schritt werden kann (sie passt nicht zum
zuletzt übernommenen Projekt), wird abgelehnt: Der Befehl schlägt fehl und das Projekt bleibt, wie es war.
Befehle aller Plugins können als Stapel laufen (das Werkzeug `batch`, `Plugins::run_batch`): ein Schritt
für alle, die Auswertung, die folgenden Auswertungsseiten und das Schreiben eines Projektordners einmal
am Ende; schlägt einer fehl, wird der ganze Stapel zurückgenommen und der Fehler nennt seinen Schritt, ab 0 gezählt.
Mit `dry_run` (`output::preview_batch`) laufen die Befehle auf einer Kopie mit eigenem Verlauf: Das
Projekt und sein Verlauf bleiben, wie sie waren, und die Antwort führt die Änderungen jedes Objekts auf (`changes`)
und die typisierten Operationen des Schritts (`ops`, `output::ops_json`); über `output::PREVIEW_LIMIT` nennt sie nur die Anzahlen.

Ein Rust-Plugin kann einen Befehl mit `reg.command_ctx(name, help, params, body)`
statt `reg.command(…)` registrieren: Der Rumpf bekommt einen `Ctx` (`project`, `set`,
`create`, `delete`, `edit`) statt eines `&mut Project`, und was er ändert, wird als
typisierte Operationen aufgezeichnet, sodass Rückgängig und Wiederholen die Ids der
Dinge behalten, die der Befehl angelegt, gelöscht und verschoben hat. `Command` hat ein
neues öffentliches Feld `ctx` (`None` bei Befehlen, die `reg.command` registriert; die
Befehle externer Plugins haben eines) und wird von der
Registry gebaut; Code, der ein `Command { … }`-Literal baut, muss es ergänzen.
Der Tabellentyp `builtin::Spec` und `builtin::add_commands` von `openecraft-api` sind
entfernt: Ein eingebauter Befehl ist ein Eintrag `CtxSpec` (`add_ctx_commands`).
`openecraft-cli plugins` listet die geladenen Plugins,
*Werkzeuge › Plugins verwalten* im Editor aktiviert und deaktiviert sie (vom Editor
gemerkt).

Geben Sie in *Plugins › Plugins verwalten* einen Plugin-Ordner ein, der `plugin.json`
enthält, oder einen übergeordneten Ordner, dessen Unterordner Plugins enthalten, und
klicken Sie auf *Plugins laden*. Der Editor lädt sie für die aktuelle Sitzung und merkt
sich brauchbare Ordner für spätere Starts. Ein fehlgeschlagenes Nachbar-Plugin
verhindert nicht, dass geladene Plugins gemerkt werden. `OPENECRAFT_PLUGINS` bleibt für
die Konfiguration über die Umgebung verfügbar.

## Rust-Plugins

Eingebaute Plugins liegen in `crates/openecraft-api/src/builtin.rs` und seinen
Untermodulen und werden in jedes Frontend kompiliert (auch in die Web-Version): die
Projektprüfungen, Berichte und Exporte von `openecraft-core`, Projektstatistik,
Schaltschrankaufbau-Prüfungen, Schaltschrankfertigung, Artikel-Lebenszyklus und ein
Plugin je Bereich von Projektbefehlen (Seiten, Blätter, Zeichnung, Geräteboxen,
Betriebsmittel, Stecker, SPS, Potenziale, Verfahrenstechnik, Übersichtsschaltpläne,
Tabellen, Engineering, Elektrotechnik, Schaltschrankaufbau, Räume, Gebäude, Beleuchtung,
19-Zoll-Racks, Verlegung, Feldverdrahtung, Verdrahtung, Kabelbäume, Integration,
Sprachen, Bibliothekselemente, Struktur, Regionen, Eigenschaften, Konfigurator, Auswertungsblöcke, Projektverwaltung).
Ein Bereich listet seine Befehle in einer Tabelle `CTX_COMMANDS` von `CtxSpec`s
(`builtin/<area>.rs`), Rümpfen, die über einen `Ctx` laufen; die Kommandozeile und der MCP-Server bieten sie als Werkzeuge
neben den Sitzungswerkzeugen von `cli/` an. Die Werkzeuge, die eine Oberfläche mit
offenem Projekt selbst ausführt, weil sie ihre Rückgängig-Historie, ihre Datei oder den Computer
brauchen (`undo`, `redo`, `project_info`, `set_project_info`, `assign_part`,
`add_title_block_image`, `batch`, `run_code`), sind einmal in `openecraft_api::output::HOSTED` definiert, und was sie am
Projekt ändern, ist gemeinsam; der MCP-Server und der KI-Assistent des Editors führen sie am geöffneten Projekt aus,
jede Änderung dort ein Rückgängig-Schritt, und seine `find_tools` und `describe_tool` nennen die
Werkzeuge des Servers ohne Oberfläche, die er auslässt, mit dem Grund. Die Projektprüfungen selbst sind
Registry-Einträge von `openecraft_core::checks` (ein `Check` je Bereich, mit einem
snake_case-Namen), und die Arten, Parameter und Tabellen der Registry sind in
`openecraft_core::{ext, params, table}` definiert. Ein Plugin implementiert `Plugin`:

```rust
use openecraft_api::{param, Info, Kind, Plugin, Registry, Table, Text};
use openecraft_core::issue::{Issue, Severity};
use openecraft_i18n::tr_const;

pub struct Spares;

impl Plugin for Spares {
    fn info(&self) -> Info {
        Info { id: "spares".into(), name: Text::Borrowed(tr_const!("Spare parts")), version: "1.0".into(), description: Text::Borrowed("") }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.command("set_spares", tr_const!("Sets the spare quantity of a part"), vec![param("number", Kind::Str, tr_const!("Part number"))], |prj, args| {
            // change `prj`, return JSON
            Ok(serde_json::json!({ "part": args.req("number") }))
        })
        .check("spares_missing", tr_const!("Spare parts"), |prj, analysis| Ok(vec![Issue::plain(Severity::Info, "nothing missing", None)]))
        .report("spares", tr_const!("Spare parts"), |prj, analysis| Ok(Table::new([tr_const!("Part")])))
        .keywords(["IEC 60300-3-4", "Spares"])
        .exporter("spares_csv", tr_const!("Spare parts (CSV)"), "csv", |prj| Ok(String::new()));
        Ok(())
    }
}
```

`accepts` (nach einem `exporter_with`) gibt die Zeichen an, die das Ziel des zuletzt
hinzugefügten Exporters in Namen annimmt (`Charset`: `Charset::iec_identifier()` für
SPS-Variablen, `with_max_len`). Der Exporter bildet seine Namen mit `charset::Names` ab und
gibt sie mit der Datei als `Exported { content, changed }` zurück; der Editor zeigt die
geänderten Namen nach dem Export, `export` der Kommandozeile und von MCP listet sie unter
`changed`, und `list_exports` nennt das `accepts` jedes Exporters.

Ein Exportprofil des Projekts (`set_export_profile`, `list_export_profiles`,
`remove_export_profile`; unter *Exportprofile des Projekts* in Datei › Exportieren) ist ein
Export mit seinen Einstellungen für ein Ziel: der Exporter, die Sprache, die Werte seiner
Parameter als Text und die Zeichen, die das Ziel annimmt. `export` nimmt es als `profile`
(die anderen angegebenen Parameter haben Vorrang); ein Exporter mit `accepts` bekommt diese
Zeichen dann als Parameter `charset` (das JSON von `accepts`; `interchange::charset_of`) und
schreibt seine Namen in ihnen statt in seinen eigenen. Importschemata und
Exportprofile sind Bibliothekselemente (`import_scheme`, `export_profile`; `library/general/`):
ein Bibliotheksabgleich übernimmt sie aus der Stammbibliothek der Firma (`set_library_master`,
`sync_library`), und auf der Kommandozeile finden `import_into` und `export` auch eines der Stammbibliothek, das dem
Projekt fehlt (das eigene des Projekts mit demselben Namen hat Vorrang). Ein Ordner eines älteren
Layouts hält sie bis zum nächsten Speichern in seinem Index.

Die Zeichnungsexporte PDF, SVG, HTML, DXF und DWG nehmen eine eigene Revisionsmarkierung:
`style` (ein Revisionsstil des Projekts über seinen Namen; leer: der eingebaute) und `since`
(die Revision, seit der die Änderungen markiert werden; leer: die letzte freigegebene), die
Parameter `openecraft_core::exporters::{REVISION_STYLE, REVISION_SINCE}`. Ein Exporter eines
Rust-Plugins, der Seiten zeichnet, nimmt beide in seine Parameter auf und zeichnet über
`exporters::marked`, das ihm eine Kopie des Projekts mit dieser Markierung gibt
(`revision::set_marking`, das einen Namen ablehnt, den das Projekt nicht hat) und eine Analyse
mit den Änderungen der Kopie (`Analysis::with_changes`); ohne sie bekommt er das Projekt und
die Analyse, wie sie sind. Das Projekt und der Bildschirm ändern sich nie. Die Ergänzungen sind
abwärtskompatibel; `API_VERSION` bleibt unverändert.

`keywords` sind weitere Suchbegriffe des zuletzt hinzugefügten Berichts, nicht
übersetzt: die Normen, denen er folgt, und andere Namen. Der Bereich *Berichte*,
`list_reports` (`search`) und die Website finden einen Bericht über jedes Wort der Suche
in seinem Titel wie gezeigt, seinem Namen oder einem Schlüsselwort, ohne Rücksicht auf
Groß- und Kleinschreibung, Leerzeichen und Satzzeichen (`Report::matches`), sodass
`VDE 0100 600` das Prüfprotokoll über `DIN VDE 0100-600` findet.

Berichte, die vom Projekt abhängen, kommen von `reg.report_source(|prj, _steps| …)`: einer Funktion, die sie für das angefragte Projekt liefert, aufgeführt nach den festen Berichten von `Plugins::reports_of(&prj)` (und gefunden von `Plugins::report_of`) im Bereich *Berichte*, in `list_reports`, `report --kind`, auf Berichtsseiten, in Auswertungsblöcken und auf der Website. Ein Name, den ein fester Bericht schon hat, entfällt. Das eingebaute Plugin `project_reports` veröffentlicht so die Auswertungsdefinitionen des Projekts (`forms.report_defs`, Roadmap 3.20): `define_report` speichert eine, `list_report_definitions` listet sie auf und `delete_report` löscht eine; eine Definition läuft auf dem Projekt, für das sie angefragt wird, sodass ihre Tabelle jeder Änderung der Definition folgt. Ein externes Plugin bietet sie mit `"report_source": true` in seiner Antwort auf `describe` an: Der Host fragt dann `list_reports`.

Eine Auswertungsdefinition kann in einem Code-Schritt enden (`ReportDef::code`): `reg.report_step(name, title, |prj, an, table| …)` erhält die Tabelle der Definition und liefert die angezeigte Tabelle, für das, was Formate nicht ausdrücken können (Diagramme, Berechnungen). Die Berichtsquelle von `project_reports` erhält die Schritte aller aktivierten Plugins (`reg.report_source(|prj, steps| …)`), sodass ein Schritt eines beliebigen Plugins die Definitionen jedes Projekts bedient; eine Definition, die einen Schritt nennt, den kein aktiviertes Plugin hat, oder deren Schritt fehlschlägt, liefert eine Tabelle, die das sagt (`Table::failed`: ihre Auswertungsblöcke behalten ihre Seiten), nie die Tabelle ohne den Schritt. Eine Zeile mit mehr Werten als Spalten wird abgelehnt, eine kürzere aufgefüllt. `list_report_steps` listet die Schritte auf. Ein externes Plugin deklariert sie mit `report_steps` in seiner Antwort auf `describe` und beantwortet die Anfrage `report_step`.

Ein mit `reg.report_step` registrierter Schritt liest alles, daher wird die Definition, die ihn nennt, bei jeder Analyse neu berechnet. `reg.report_step_reads(name, title, &[Area::…], |rd, table| …)` deklariert, was der Schritt liest: Er erhält die Tabelle und einen `Reader` dieser Bereiche (`Layout`, `Parts`, `Pages`, `Rest`, `Netlist`, `Open`, `Connections`, `Index`, `Ends`, `Forms`, `Template`, `Info`, `Printing`, `Routing`, `Field`), und die Tabelle der Definition bleibt erhalten, solange die Bereiche der Definition, die des Schritts und die Definition unverändert bleiben. Jede Registrierung eines Schritts ist für die Abfragen eine andere, sodass ein erneut geladenes Plugin nie eine Tabelle seines früheren Schritts liefert. `list_report_steps` gibt die Bereiche eines solchen Schritts als `reads` aus. Ein externes Plugin deklariert sie mit `reads` eines Schritts in `report_steps` (`layout`, `parts`, `pages`, `rest`, wie bei Berichten): Die Anfrage `report_step` enthält dann das Projekt nur mit diesen Bereichen; ohne `reads` oder mit einem Namen, den der Host nicht kennt, liest der Schritt alles.

Die Tabellen der Berichte sind Abfragen (`openecraft_core::report_queries`): Sie bleiben erhalten, solange Projekt und Sprache unverändert sind. Ein mit `reg.report(…)` hinzugefügter Bericht liest alles, seine Tabelle wird daher wie bisher bei jeder Analyse neu berechnet. Ein Bericht kann angeben, was er liest: `reg.report(…).reads(&[Area::Pages, Area::Rest, Area::Netlist], stamp, |rd| …)` (oder `Report::reads` und `Report::areas` eines eingebauten) gibt eine Funktion eines `Reader`, dessen `view(&[Area::Pages, Area::Rest])` das Projekt mit nur diesen Bereichen liefert (der Rest ist leer) und dessen `netlist()`, `open()`, `connections()`, `index()`, `ends()`, `routing()` (die 3D-Verlegung) und `field()` (die Feldplanung) liefern, was die Analyse abgeleitet hat; seine Tabelle bleibt dann erhalten, solange diese Bereiche, die Sprache und der optionale `stamp` (eine Zahl für das, was der Bericht außerdem liest, etwa die Gerätemodelle der Simulation) unverändert sind. Das Lesen eines nicht deklarierten Bereichs nennt `Analysis::reports_undeclared`; die Tests der Berichte prüfen, dass nichts genannt wird. Ein Bericht, dessen Funktionen für jedes Projekt neu entstehen (eine Berichtsquelle), setzt `Report::key`, eine Zahl für das, was er berechnet: Die Abfragen erkennen ihn dann an dieser Zahl statt an den Adressen seiner Funktionen, sodass seine Tabelle über Analysen hinweg erhalten bleibt. Eine Berichtsdefinition ohne Codeschritt gibt so an, was sie liest: `Area::Pages`, `Area::Rest` und `Area::Info` sowie die Bereiche der Analyse, die ihre Wurzel nimmt (`Area::Netlist` für Netze und SPS-Kanäle, `Area::Open` für Schläuche und Rohre, `Area::Index` für PLT-Stellen, `Area::Index` und `Area::Connections` für Beschriftungen und Anschlusspunkte, `Area::Connections` für Verbindungen, Klemmen, Steckerstifte und Kabeladern, `Area::Routing` für Verlegewege und Bündel, `Area::Field` für Feldkabel, `Area::Netlist` und `Area::Open` für Klemmenleisten, keine für Leistenelemente; der Potentialausgleich liest nur das Projekt); ihr Schlüssel ist die Definition selbst, sodass das Bearbeiten einer anderen Definition oder eines Schriftfelds ihre Tabelle erhält. Ihr `stamp` ist der der Einstellungen dieses Computers (`settings::stamp`), die ein Format zeigen kann. Eine Definition mit einem Codeschritt, der angibt, was er liest, nimmt dessen Bereiche dazu und seine Registrierung in den Schlüssel; mit einem anderen liest sie alles. Eine fehlgeschlagene Tabelle (ein Plugin ohne rechtzeitige Antwort, ein Fehler) bleibt nicht erhalten: Die nächste Analyse fragt erneut. Die portierten eingebauten Berichte von `project_reports` laufen aus Auswertungsdefinitionen, die mit dem Programm ausgeliefert werden (`report_def::shipped`: die SPS-Zuordnungsliste, die Rohr- / Schlauchmaterialliste, die PLT-Stellenübersicht, die Klemmen-, Stecker-, Geräte- und Kabelanschlusspläne, die Verlege- und Bündelliste, die Klemmenleistenübersicht und die Klemmenaufreihung), geben ihr Gelesenes wie die Definitionen eines Projekts an und behalten ihre Namen: Eine Definition eines Projekts mit einem dieser Namen wird abgelehnt, unter einem anderen Namen kann sie dieselben Zeilen zeigen. Prüfungen sind ebenso Abfragen: `reg.check(…)` liest alles und läuft bei jeder Analyse; `reg.check(…).check_reads(&[Area::Pages, Area::Rest, Area::Netlist], |rd| …)` (oder `Check::reading` einer eingebauten) findet die Meldungen über denselben `Reader`, und `Check::declared` vergleicht stattdessen einen Ausschnitt des Projekts; ihre Meldungen bleiben in den `CheckQueries` der `QueryDb` der Sitzung erhalten, solange das Gelesene und die Sprache unverändert sind. `Area::Ends` (die Aderenden der Analyse), `Area::Forms`, `Area::Template`, `Area::Info` (die Projektinformationen) und `Area::Printing` (die Ebenen und Revisionen, mit denen eine Seite gedruckt wird) dienen Berichten und Prüfungen gleichermaßen. Das Lesen eines Bereichs, den eine Prüfung nicht deklariert hat, nennt `CheckQueries::undeclared`. Ein Eintrag der Registry ist die Einheit der Abfrage; kein Frontend hält daneben einen eigenen Cache. Ein Bericht eines externen Plugins gibt mit `reads` in seinem Eintrag von `describe` an, was er liest: eine Liste aus `layout`, `parts`, `pages` und `rest`. Die Anfrage `report` enthält dann das Projekt mit nur diesen Bereichen, und die Tabelle bleibt erhalten, solange sie unverändert sind; ohne `reads` oder mit einem Namen, den der Host nicht kennt, liest der Bericht alles. Ein externes Plugin hat keinen `stamp`. Eine Prüfung eines externen Plugins gibt ebenso mit `reads` in ihrem Eintrag von `describe` an, was sie liest: Die Anfrage `check` enthält dann das Projekt mit nur diesen Bereichen, und ihre Meldungen bleiben erhalten, solange diese unverändert sind.

Als `&'static str` angegebene Texte sind englische Katalogeinträge (`tr_const!`, siehe
AGENTS.md) und werden übersetzt gezeigt. Meldungen einer Prüfung tragen entweder einen
fertigen Text (`Issue::plain`) oder, wie die eingebauten Prüfungen, einen Katalogeintrag
mit seinen Argumenten
(`openecraft_core::issue!(Severity::Warning, target, "Cable {} defined {} times", tag, n)`),
den `Issue::message()` in der aktuellen Sprache ausgibt; das Werkzeug `check` meldet die
Vorlage als `key` neben der Meldung.

Ein **Schema von Kennbuchstaben** legt fest, wie die Buchstaben der
Betriebsmittelkennzeichen geschrieben werden: den Code jeder Objektklasse von
`openecraft_core::letter_codes::CLASSES` (`relay`, `contactor`, `fuse`, `motor`,
`cable`, …), weitere zulässige Codes nach `|`:

```rust
use openecraft_api::LetterScheme;

reg.letter_scheme(LetterScheme {
    name: "company_x".into(),
    title: "Company X".into(),
    description: "Two letters, contactors as KM".into(),
    codes: [("contactor".to_string(), "KM|QA".to_string()), ("relay".to_string(), "KA".to_string()), ("winch".to_string(), "MW".to_string())].into(),
    classes: [("winch".to_string(), "Winch".to_string())].into(),
    one_letter: false,
});
```

Ein Projekt, das das Schema wählt (*Strukturkennzeichenverwaltung › Kennbuchstaben*,
`letter_schemes`), speichert es mit seinen Codes, sodass es ohne das Plugin lesbar
bleibt: Neue Betriebsmittel erhalten den ersten Code ihrer Klasse, die Prüfung
*Kennbuchstaben der Betriebsmittelkennzeichen* meldet Kennzeichen, deren Buchstaben zu
keinem der Codes passen (eine gröbere oder feinere Ebene zählt, `Q` und `QAA` passen zu
`QA`), und die Umstellung benennt sie um. Eine Klasse ohne Code behält die Buchstaben
des Symbols (mit `one_letter` nur den ersten). Die eingebauten Schemata (IEC
81346-2:2009 mit einem oder zwei Buchstaben, IEC 81346-2:2019, DIN 40719-2) sind
Einträge des Plugins `structure`; `letter_schemes` mit `codes` listet die Klassen.

Ein Schema kann eigene Klassen mitbringen (`classes`, Schlüssel → Titel) samt ihren
Codes: Betriebsmittel erhalten sie wie die eingebauten über die für sie gesetzte
Klasse (Eigenschaft `device.letter_class`), ein Benutzersymbol oder die Produktgruppe
ihres Artikels; die Prüfung meldet ein Betriebsmittel einer Klasse, die das Projekt
nicht kennt.

Eine **Ansicht** ist ein Navigator oder eine Liste von Objekten als Definition: die
Objekte einer Art (`root`, bisher Betriebsmittel), die `filter` behält, Ebene für Ebene
gruppiert, mit einem Text je Spalte. Sie besteht nur aus Daten; der Host wertet sie aus:

```rust
use openecraft_core::forms::{LevelKey, ReportRoot, ViewDef, ViewLevel};

reg.view(ViewDef {
    name: "devices_by_location".into(),
    title: "Devices by location".into(),
    root: ReportRoot::Device,
    levels: vec![ViewLevel { by: LevelKey::Format("device.location".into()) }],
    ..Default::default()
});
```

Eine Ebene gruppiert nach der Struktur (`LevelKey::Structure`, als JSON
`{"by": "structure"}`), nach dem Typ (`{"by": "type"}`) oder nach dem Wert eines Formats
(`{"by": {"format": "…"}}`); ohne Ebenen ist die Ansicht eine Liste. `leaf` ist der Titel
eines Objekts als Format, `sorts` geben die Reihenfolge, und jede der `inputs` ist ein Text,
der die Objekte behält, bei denen eines ihrer Formate (`of`) ihn enthält. Das eingebaute
Plugin `project_views` bringt `devices_by_structure` und `devices_by_type` mit, für die Seiten
`pages` und `pages_by_structure` (Ebenen `section`, `page_tree` und `panel_layout`) sowie `connections` und `cables`.
Die Wurzel `wire_unit` listet die Nummerierungseinheiten der Verbindungen, aus der Analyse; eine
Einheit ist das Objekt `wire:<id>` ihrer ersten Leitung, und ihre Formate lesen `wire.number`,
`wire.points` und `wire.name`. Die Ansichten `messages` (Wurzel `issue`: die Meldungen der Prüfung nach der
Kategorie ihrer Prüfung, jede das Objekt `issue:<key>` ihres Befunds; Namen `issue.severity`, `issue.check`,
`issue.message`, `issue.code`, `issue.page`, `issue.object`, `issue.category`, `issue.accepted`) und `comments`
(Wurzel `comment`: die Kommentare des Reviews, `comment:<id>`; Namen `comment.number`, `comment.status`,
`comment.page`, `comment.author`, `comment.date`, `comment.text`, `comment.done`) zeigen der Bereich Meldungen
und die Liste des Bereichs Kommentare. Ein Projekt
hält eigene Ansichten (`forms.view_defs`), die `define_view` speichert und `delete_view`
löscht. `Plugins::views_of(&prj)` listet die Ansichten der Plugins, dann die des Projekts
(`Plugins::view_of` findet eine nach ihrem Namen); ein schon aufgeführter Name entfällt.
`list_views` listet sie auf, und `run_view` zeigt eine Gruppe einer Ansicht: die Gruppen
darunter, jede mit ihrem `path` und der Anzahl ihrer Objekte, und die Objekte direkt darin
(ab `offset`, höchstens `limit`). Ein `path`, als `group` angegeben, zeigt diese Gruppe. Ein
externes Plugin deklariert sie mit `views` in seiner Antwort auf `describe`.

Ein **Gerätemodell** sagt der Simulation, was ein platziertes Symbol in der Schaltung
ist: die Pfade zwischen seinen Anschlüssen (Kontakte, Verbraucher, Quellen) und was sein
Betriebsmittel bewegt. Es ist eine Funktion vom platzierten Symbol zu seiner `Shape`,
`None` für ein Symbol, das es nicht kennt:

```rust
use openecraft_api::DeviceModel;
use openecraft_core::parts::FnKind;
use openecraft_core::simulation::{Drive, Path, Shape};

reg.device_model(DeviceModel::new("beacons", "Beacons of company X", |_, symbol, _| {
    let lamp = Shape::new(FnKind::Signal, vec![Path::Load { a: 0, b: 1 }], Drive::None);
    (symbol.sym == "x_beacon").then(|| Shape { power: Some(12.0), voltage: Some(24.0), ..lamp })
}));
```

Die Simulation fragt das zuletzt registrierte Modell zuerst, sodass ein Plugin ersetzen
kann, was ein eingebautes Modell aus einem Symbol macht (Plugin `simulation`: `contacts`,
`switches`, `protective_devices`, `loads`, `sources`, `passing_devices`). `power` (W) und
`voltage` (V) gelten, wo das Projekt keine Daten des Betriebsmittels hat. Das Kommando
`simulate`, die Prüfung *Simulationsszenarien*, die Berichte der Simulation und das
Werkzeug `simulation_step` bauen die Schaltung mit den Modellen aller aktivierten
Plugins.

## Externe Plugins

Ein externes Plugin ist ein Programm in beliebiger Sprache in einem eigenen Ordner:

```
my_plugin/
  plugin.json
  main.py
```

```json
{
  "id": "my_plugin",
  "name": "My plugin",
  "version": "1.0",
  "description": "What it does",
  "api": 1,
  "run": ["python3", "main.py"]
}
```

`plugin.json` kann auch `"graphics": false` sagen: Kein Eintrag des Plugins liest die Zeichnungen der Seiten, sofern er nichts anderes sagt (`graphics` von `describe`, unten).

Die Ordner, die Plugin-Ordner enthalten, werden in der Umgebungsvariable
`OPENECRAFT_PLUGINS` (getrennt wie `PATH`) für den Editor und die Kommandozeile
angegeben, oder mit `openecraft-cli --plugins <folder>`. Externe Plugins brauchen
Prozesse und sind im Browser nicht verfügbar.

### Protokoll

Für jede Anfrage startet OpenECraft das Programm (`run`, im Plugin-Ordner), schreibt ein
JSON-Objekt auf dessen stdin und liest ein JSON-Objekt von dessen stdout, beide in UTF-8
(Python wird mit `PYTHONUTF8=1` und `PYTHONIOENCODING=utf-8` gestartet; wo `python3`
nicht installiert ist, wie unter Windows, wird stattdessen `python` gestartet). Jede
Anfrage hat `"api": 2`, eine `method` und `lang`, den Code der Sprache, in der der Host seine Texte schreibt (`en`, `de`, `fr`, …), für Texte, die ein Plugin in der Sprache des Benutzers schreibt. Eine Antwort `{"error": "message"}` (oder ein
Exit-Code ungleich null, mit der Meldung auf stderr) ist ein Fehler. Eine Fehlerantwort kann die Art des Fehlers mit einem optionalen `code` nennen, einem der Codes der [Kommandozeile](command-line.md#fehlercodes-und-die-protokolldatei) (`{"error": "No pump P9", "code": "not_found"}`); der Host gibt ihn an die Kommandozeile, den MCP-Server und den Editor weiter, ein unbekannter oder fehlender Code ist `failed`. Ein Rust-Plugin nennt ihn mit `openecraft_api::coded(ErrorKind::NotFound, message)`, ein Frontend liest ihn mit `openecraft_api::kind_of`; `API_VERSION` bleibt gleich. `project` ist das
Projekt wie in einer `.oec`-Datei. Ein Programm, das nach 5 Minuten nicht geantwortet
hat, wird beendet und die Anfrage schlägt fehl. Plugins laufen mit den Rechten des
Benutzers: Laden Sie nur Plugin-Ordner, denen Sie vertrauen.

Anfragen enthalten außerdem `project_features`, ein Array, das die Modellunterstützung
des laufenden Hosts bekannt gibt (`PROJECT_FEATURES` in `openecraft-api`); jedes Merkmal
ist mit den Daten beschrieben, die es betrifft, zum Beispiel `directional_pin_contacts`,
`explicit_wire_junctions`, `directed_junction_paths`, `fluid_port_roles`,
`wire_hide_labels` und `scoped_connections`; mit `simulation_scenarios` hält das Projekt die Szenarien der
Simulation (`simulation.scenarios`). Importer können Merkmale verlangen, bevor
sie ein geändertes Projekt zurückgeben; die Verwendung einer getrennten aktualisierten
CLI gibt einem älteren Editor diese Merkmale nicht.

| Anfrage | Antwort |
| --- | --- |
| `{"method": "describe"}` | `{"commands": [{"name", "help", "params": [{"name", "kind", "required", "help"}], "effect", "needs_project", "graphics", "right"}], "checks": [{"name", "title", "explanation", "scope", "pages", "reads": ["…"], "graphics", "trade"}], "reports": [{"name", "title", "keywords": ["…"], "reads": ["…"], "graphics"}], "exporters": [{"name", "title", "extension", "params", "accepts", "graphics"}], "importers": [{"name", "title", "extensions": ["…"], "params", "notes"}], "mergers": [{"name", "title", "extensions": ["…"], "params"}], "letter_schemes": [{"name", "title", "description", "codes": {"<class>": "QA\|FC"}, "classes": {"<class>": "<title>"}, "one_letter"}], "views": [{"name", "title", "root": "device", "filter", "levels": [{"by"}], "leaf", "sorts": [{"format", "descending"}], "columns": [{"header", "format", "width"}], "inputs": [{"name", "label", "of": ["…"]}]}], "prompts": [{"name", "title", "help", "params", "graphics"}], "device_models": [{"name", "title", "symbols": ["…"], "kind", "drive", "latching", "paths": [{"type", "a", "b"}], "power", "voltage"}], "ribbon": [{"command", "title", "group"}], "panes": [{"name", "title", "help"}], "symbols": [<user symbol>], "events": ["changed", {"event": "changed", "areas": ["…"], "kinds": ["…"], "objects": ["…"], "interval"}], "report_source", "report_steps": [{"name", "title", "reads": ["…"]}], "translators": [{"name", "title", "help"}], "plc_gateways": [{"name", "title", "run": ["…"], "params"}]}` (`report_source`: das Plugin beantwortet `list_reports`; `report_steps`: Code-Schritte von Auswertungsdefinitionen, beantwortet von `report_step`; ein Host, der sie nicht kennt, übergeht sie) (alle Listen optional, `params` von Exportern und `keywords` von Berichten und `scope` von Prüfungen ebenfalls: `"local"`, wenn die Befunde nur von den abgefragten Objekten und ihren Nachbarn abhängen, `"global"` (Standard), wenn sie vom ganzen Projekt abhängen, etwa bei doppelten Namen; ein Host, der `scope` nicht kennt, ignoriert es; `explanation` einer Prüfung sagt, was ihre Meldungen bedeuten und wie man sie behebt, gezeigt mit jeder Meldung im Bereich Meldungen und ausgegeben von den Werkzeugen `check` und `list_checks`; `notes` eines Importers ist `true`, wenn das Plugin `import_notes` beantwortet; Schemata von Kennbuchstaben und Ansichten sind nur Daten, es folgt keine Anfrage; `graphics` eines Befehls, einer Prüfung, eines Berichts, eines Exporters oder eines Prompts ist `false` für einen, der keine Zeichnung liest, siehe unten; eine Ansicht, die der Host nicht auswerten kann, etwa mit einem fehlerhaften Format, weist das Plugin ab) |
| `{"method": "command", "name", "params": {…}, "project": {…}}` | `{"result": <any JSON>, "project": {…}}` – `project` nur, wenn der Befehl es geändert hat |
| `{"method": "check", "name", "project"}` | `{"issues": [{"severity": "error" \| "warning" \| "info", "message", "page": <page index>, "item": <item id>, "objects": [<id>, …], "discriminator", "fix": {"title", "command", "args"}}]}` – `page` / `item` / `objects` / `discriminator` / `fix` optional; `page` allein zeigt auf die Seite, eine Seite, die das Projekt nicht hat, auf nichts. `objects` nennt weitere Objekte der Meldung und `discriminator` unterscheidet Meldungen zu denselben Objekten: Beide bilden ihren Schlüssel, an dem eine akzeptierte Meldung wiedererkannt wird (ohne `discriminator` unterscheidet sie der Text). `fix` bietet eine Schnellkorrektur an: den Befehl `command` der Plugins mit seinen `args`, im Bereich Meldungen als `title` angeboten und vom Werkzeug `check` ausgegeben. Eine Prüfung, die in `describe` `"pages": true` angibt, ist lokal und wird bei einem Lauf über einige Seiten in einer Anfrage mit `"pages": [<page index>, …]` gefragt: Sie antwortet mit den Meldungen auf diesen Seiten (der Host behält nur diese) |
| `{"method": "report", "name", "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page": <page index>, "item": <item id>}]}` – `targets` optional, eines je Zeile (`null`: keines): wohin die Zeile führt, ein Link auf der Auswertungsseite und im PDF; `item` optional, eine Seite, die das Projekt nicht hat, führt nirgendwohin |
| `{"method": "list_reports", "project"}` | `{"reports": [{"name", "title", "keywords": ["…"], "reads": ["…"]}]}` – nur bei einem Plugin mit `"report_source": true` angefragt: die Berichte, die es für dieses Projekt anbietet, jeder wie ein fester mit `report` ausgeführt; ein Name, den ein fester Bericht schon hat, oder einer, der nicht snake_case ist, entfällt, und ein Fehler liefert keine |
| `{"method": "report_step", "name", "headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths": [1.0], "sum_rows": 1, "not_summed": [<column>], "tag_columns": [<column>], "device_link_columns": [<column>], "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths", "sum_rows", "not_summed", "tag_columns", "device_link_columns"}` – nur bei einem Plugin mit `report_steps` angefragt: die Tabelle einer Auswertungsdefinition, die den Schritt nennt, übersetzte Überschriften, `targets` eines je Zeile (`null`: keines); die Antwort ist die angezeigte Tabelle, gelesen wie die Antwort auf `report`; `widths` (relative Spaltenbreiten), `sum_rows` (wie viele der letzten Zeilen Summen sind, keine Daten), `not_summed` (Spalten, deren Wert dort keine Summe ist), `tag_columns` (Spalten mit Betriebsmittelkennzeichen) und `device_link_columns` (Spalten, deren Kennzeichen zu ihren Betriebsmitteln verweisen) sind optional: Fehlen sie, gelten die der Anfrage weiter, wenn die Überschriften gleich sind |
| `{"method": "pane", "name", "project"}` | wie `report`: die Tabelle, die das Fenster zeigt |
| `{"method": "event", "event": "changed", "revision", "pages", "enclosures", "areas", "everything", "steps": [{"seq", "kind", "origin", "command"}], "objects": {"<change>": {"<object>": [<id>, …]}}}` | beliebige Antwort; ein `error` wird angezeigt, die Änderung bleibt |
| `{"method": "events", "event": "changed", "since", "events": [{"revision", "pages", "enclosures", "areas", "everything", "steps", "objects"}]}` | beliebige Antwort; ein `error` kommt mit dem nächsten Ereignis, und die Ereignisse werden mit der nächsten Anfrage erneut gesendet |
| `{"method": "export", "name", "params": {…}, "project"}` | `{"content": "file content", "changed": [{"from", "to"}]}` (Text; `changed` optional: die Namen, die das Plugin geändert hat, weil das Ziel sie nicht annimmt, wie es `accepts` von `describe` angibt (`{"extra": "_", "replacement": "_", "unicode", "max_len", "no_leading_digit", "collapse"}`); die Frontends zeigen sie an; `params` enthält, was das Frontend übergeben hat: nach Konvention `page`, der Name einer Seite, und `file`, der Dateiname; `charset`, die Zeichen eines Exportprofils, an einen Exporter mit `accepts`) |
| `{"method": "import", "name", "params": {…}, "data": "<base64>"}` | `{"project": {…}, "left_out": ["…"]}` – `data` ist der Inhalt der Datei, base64-kodiert; `left_out` (optional) sagt in Sätzen, was die Datei enthält und das Projekt nicht |
| `{"method": "import_notes", "name", "data": "<base64>"}` | `{"notes": ["…"]}` – nur bei einem Importer, der mit `"notes": true` beschrieben ist: was über die Datei zu wissen ist, bevor sie importiert wird, in Sätzen; auf einen Satz können Zeilen mit Einzelheiten folgen (nach `\n`), die der Editor darunter auflistet |
| `{"method": "merge", "name", "params": {…}, "data": "<base64>"}` | `{"system": "…", "records": [{"kind": "device", "foreign": "…", "key": "…", "fields": {"description": "…", "part": "…"}, "source": {"<column>": "…"}}], "left_out": ["…"]}` – nur an einen Merger gestellt, der unter `mergers` steht; `source` (optional): die Spalten des Datensatzes, wie die Datei sie nennt, von einem Importschema gelesen; `left_out` (optional) wie bei `import` |
| `{"method": "prompt", "name", "params": {…}, "project"}` | `{"text": "die Anfrage für das Modell"}` – nur für einen Prompt von `describe` |
| `{"method": "translate", "name", "lines": ["…"], "source", "target"}` | `{"translations": ["…", null]}` – nur für einen Übersetzer von `describe`: eine Übersetzung je Zeile, in der Reihenfolge von `lines` (`null`: keine); die Anfrage enthält die Zeilen und die Sprachcodes, nie das Projekt |

Eine Menüband-Schaltfläche von `ribbon` ist Daten: der `command` des Plugins, den sie startet
(einer, den das Plugin beschreibt, sonst wird das Plugin nicht geladen), ihr `title`
(Standard: der Name des Befehls) und ihre `group` (Standard: der Name des Plugins). Der Editor
zeigt die Schaltflächen auf der Registerkarte Plugins des Menübands; `plugins` listet sie
auf. Es folgt keine Anfrage.

Ein Fenster von `panes` ist eine Tabelle des geöffneten Projekts: sein `name`, `title`
(Standard: der Name) und `help` (was es zeigt). Der Editor zeigt es unter Ansicht › Fenster ›
Plugin-Fenster und fragt es nach jeder Änderung des Projekts erneut an (`pane`, beantwortet wie
`report`); `plugin_pane` liest es auf der Befehlszeile und im MCP. Ein eingebautes Plugin fügt
eines mit `reg.pane(name, title, help, |prj| …)` hinzu.

Ein Symbol von `symbols` ist ein Benutzersymbol, wie eine Projektdatei es speichert
(`UserSymbol`: `key`, `name`, `library`, `letter`, `prims`, …); sein Schlüssel beginnt mit
`user:`, und kein anderes Plugin hat ihn. Ein Befehl, der es als `symbol` nennt
(`place_symbol`), legt die Definition im selben Schritt in die Bibliothek des Projekts, und
Plugin-Symbole hinzufügen auf der Registerkarte Plugins fügt alle hinzu, sodass das Projekt sie
ohne das Plugin zeichnet. Das Projekt behält seine Definition: Weder eine spätere Version des
Plugins noch ein Symbol des Plugins unter einem Schlüssel, den das Projekt hat, ersetzt sie;
verwenden Sie deshalb eigene Schlüssel (`user:<plugin>_…`). `plugins` listet ihre Schlüssel.
Ein eingebautes Plugin fügt eines mit `reg.symbol(…)` hinzu.

Ein Ereignis von `events` meldet dem Plugin, dass sich das Projekt geändert hat: `changed` ist
bisher das einzige (ein anderer Name lässt das Plugin nicht laden). Es kommt, nachdem die
Änderung übernommen ist, eines für einen Schritt, einen Stapel oder ein Rückgängigmachen, aus
dem Editor, der Befehlszeile und MCP gleichermaßen, und ein geöffnetes Projekt ist keine
Änderung. Es nennt, was sich geändert hat, nie die Werte: die verborgenen IDs der `pages` und
`enclosures`, die anderen `areas` (`pages`, `layout` oder ein Feld des Projekts) oder
`everything`. Es trägt kein Projekt, damit ein Ereignis wenig kostet; das Plugin liest das
Projekt mit seinem nächsten Befehl. Ein Fehler, den das Plugin antwortet, wird angezeigt, und
die Änderung bleibt. Der Editor wartet nicht auf das Plugin: Was sich ändert, während es läuft,
ist danach ein Ereignis. Die Befehlszeile und MCP warten. Ein Programm, das ein Ereignis nach
30 Sekunden nicht beantwortet hat, wird beendet. Ein eingebautes Plugin fügt einen Handler mit
`reg.on_change(name, |prj, event| …)` hinzu, der das Projekt liest und es nicht ändern kann.

Ein Eintrag von `events` kann auch ein Objekt sein, `{"event": "changed", "areas": ["layout"]}`:
Das Plugin erfährt dann nur von diesen Bereichen, `pages` (die IDs der Seiten und die Liste der
Seiten), `layout` (die IDs der Gehäuse und der Aufbau) oder dem Namen eines Felds (`devices`,
`parts`, `structures` …), und bekommt kein Ereignis für eine Änderung ohne sie; ein Ereignis von
`everything` kommt zu jedem Plugin. `steps` listet die Schritte des Protokolls, die die Änderung
gemacht haben, die ältesten zuerst: `kind` (`do`, `undo` oder `redo`), `origin` (`editor`, `cli`,
`mcp`, `plugin` oder `import`) und `command` (leer für eine Bearbeitung im Editor). Ein
eingebautes Plugin abonniert mit `reg.on_change_of(name, Subscription::areas(&["layout"]), |prj, event| …)`. Ein Host
davor kennt die Objektform nicht und weist das ganze `describe` ab: ein Plugin, das sie nutzt,
gibt `"api": 2` in `plugin.json` an, damit ein Host vor API 2 meldet, dass es ein neueres
OpenECraft braucht. Ein Host davor sendet keine `steps`; `API_VERSION` bleibt gleich.

`objects` enthält die IDs der Objekte nach Art der Änderung, `created`, `changed`, `moved` (ein
Symbol an eine andere Stelle seiner Seite gesetzt oder ein Objekt auf eine andere Seite
verschoben) oder `deleted`, und nach Art des Objekts: `page`, `symbol`, `wire`, `text`, `shape`,
`dimension`, `image`, `ref_drawing`, `conn_def`, `cable_def`, `junction`, `structure_box`,
`macro_box`, `region` oder `device`. Ein Stapel von 1.000 Verschiebungen ist ein Ereignis mit
1.000 IDs. Haben die Schritte Objekte geändert, die sie nicht nennen (das Zusammenführen eines
gemeinsamen Projekts, eine umbenannte Ebene der Struktur), sagt das Ereignis `everything`.
`kinds` und `objects` eines Eintrags von `events` abonnieren diese Arten der Änderung und des
Objekts (jeweils leer für alle): Das Plugin erfährt nur von ihren IDs und von den `areas`, die
es daneben nennt; ein falsch geschriebener Name weist das Plugin ab. Ohne `kinds` und `objects`
behält das Ereignis alle seine `objects`. Ein eingebautes Plugin abonniert mit
`reg.on_change_of(name, Subscription::objects(&["moved"], &["symbol"]), |prj, event| …)`. Die
Objekte einer erstellten oder gelöschten Seite stehen mit ihr in der Liste.

Ein Eintrag von `events` mit `"interval": 2` (Sekunden, 1 bis 3.600) sammelt die Ereignisse: Das
Plugin bekommt höchstens einmal in dieser Zeit eine Anfrage `events` mit den Ereignissen in ihrer
Reihenfolge. Zehn schnelle Änderungen sind eine Anfrage mit zehn Ereignissen. Jeder Schritt hat
`seq`, seine Nummer im Protokoll; `since` ist der letzte Schritt, den das Plugin zuvor bekam. Eine
Anfrage, die scheitert, wird mit den nächsten Ereignissen und demselben `since` erneut gesendet,
so dass keines verloren geht; ihr Fehler wird mit dem nächsten Ereignis gezeigt. Mehr als 200
wartende Ereignisse (die Schritte, die das Protokoll behält) werden eines von `everything`. Wird
das Plugin entladen oder endet das Programm, wird das Gesammelte sofort gesendet. Ein Host davor
übergeht `interval` und sendet Anfragen `event`.

Parameterarten: `str`, `int`, `num`, `bool`, `ids` (Liste von Element-IDs), `points`
(Liste von `[x, y]` in mm), `object` (JSON-Objekt), `list` (JSON-Array; ein Host davor kennt es
nicht). `required` ist standardmäßig `true`. Ein Parameter kann außerdem
`values` (die feste Menge, die ein Text annehmen darf), `minimum` und `maximum`
(einer Zahl) und einen `default` angeben; der Host prüft sie und zeigt sie im
JSON-Schema des Werkzeugs (`enum`, `minimum`, `maximum`, `default`).

Ein Gerätemodell aus `device_models` besteht aus Daten: den `symbols` (Schlüssel), für
die es steht, der `kind` der Funktion wie in den Artikeln (`Coil`, `Signal`, `No`, …),
dem `drive` (`none`, `hand`, `sensor`, `overload`, `protection` oder `coil`: seine
Verbraucher sind die Spule, die das Betriebsmittel bewegt), `latching` für ein von Hand
betätigtes Betriebsmittel, das bleibt, wohin es gestellt wurde, und den `paths` zwischen
Anschlüssen, jeweils über Index oder Bezeichnung angegeben:
`{"type": "pole", "a": "13", "b": "14", "closes": true}` (ein Kontakt, geschlossen,
solange das Betriebsmittel ein ist, mit `"closes": false`, solange es aus ist),
`{"type": "link", "a", "b"}` (immer leitend), `{"type": "load", "a", "b"}`,
`{"type": "source", "plus", "minus"}` und `{"type": "diode", "anode", "cathode"}` (nur
von der Anode zur Kathode leitend). `power` (W) und `voltage` (V) gelten, wo das
Projekt keine Daten des Betriebsmittels hat. Ein Symbol, dessen Anschlüsse das Modell
nicht findet, bleibt den anderen Modellen überlassen; es folgt keine Anfrage.

Ein Befehl, der mit einem Fehler antwortet, lässt das Projekt unverändert, auch im
Editor und im MCP-Server.

Die Strukturkennzeichen stehen in `project.structures` in der Textform (`entries` je Aspekt, wie in einer Strukturvorlage), ohne die versteckten IDs ihrer Ebenen. Der Host überträgt die IDs auf das Projekt, mit dem ein Befehl antwortet, nach Aspekt und Kennzeichen; ein Projekt mit `segments`-Zeilen funktioniert ebenfalls. Ein Eintrag kann einen `sort_key` haben, den manuellen Platz des Kennzeichens unter denen seiner Ebene (`move_structure`): optional, Base-62-Zeichen (`0-9A-Za-z`), die nicht auf `0` enden, verglichen in einfacher Byte-Reihenfolge (`"10"` kommt vor `"2"`); Kennzeichen mit Schlüssel kommen vor denen ohne, die nach Text folgen, und eine Ebene mit einem Schlüssel, der diese Regeln verletzt, erhält bei ihrer nächsten Verschiebung neue Schlüssel. Ein Plugin, das die Schlüssel weglässt, behält die Reihenfolge des Hosts. `API_VERSION` bleibt gleich.

Die Nummer einer Verbindung steht an ihren Verbindungsdefinitionspunkten, `conn_defs[].number` (und `fixed`), der Quelle. Für früher geschriebene Plugins setzt der Host sie im gesendeten Projekt auch an jede Leitung der Verbindung, `wires[].number` (und `number_fixed: true`, wo sie von Hand gesetzt ist): ein Spiegel, der nicht mit dem Projekt gespeichert wird. Eine Leitungsnummer, die ein Befehl so zurückgibt, wie er sie bekam, ändert nichts; eine geänderte wird die Nummer ihrer Verbindung, gleich an welcher ihrer Leitungen sie steht (von mehreren geänderten Leitungen einer Verbindung die letzte); eine leere nimmt keine Nummer weg. `API_VERSION` bleibt gleich.

Die Reihenfolge der Klemmen einer Klemmleiste und der Stifte eines Steckers steht an ihren Symbolen, `pages[].symbols[].sort_key` (Roadmap 2.21): ein Schlüssel wie die von `structures`; ein Symbol ohne Schlüssel reiht sich nach seiner Bezeichnung zwischen die mit Schlüssel ein. `strips[].order` und `plugs[].order` gibt es nicht mehr; ein Projekt, mit dem ein für API 1 geschriebenes Plugin antwortet, bekommt sie in Schlüssel umgewandelt. `API_VERSION` ist ab dieser Änderung 2. Die Etage einer Klemme eines Mehrstockklemmenblocks ist `pages[].symbols[].level` (2 bis 9; fehlt: 1), und `block` die versteckte ID der Klemme, auf deren Block sie steht (fehlt: keiner); `strips[].levels` gibt es ebenfalls nicht mehr und wird auf dieselbe Weise in Etagen und Blöcke umgewandelt.

Die Brücken einer Klemmleiste sind Verbindungen zwischen ihren Klemmen, `strips[].links` (Roadmap 2.21): jede hat die Enden `a` und `b` (`symbol`, die ID des Symbols der Klemme, und `point`, die ID ihres Anschlusspunkts, weggelassen für die ganze Klemme) und `kind` (`PlugIn`, `Saddle`, `Wire` oder `Busbar`, weggelassen für `PlugIn`). Durch Verbindungen verbundene Klemmen sind eine Brücke; die Nummer, die `get_strip` zeigt, wird in der Reihenfolge der Leiste 1 … n gezählt und nicht gespeichert. `strips[].jumpers` und `strips[].jumper_kinds` (Brücken nach Nummer) werden aus älteren Projekten und aus der Antwort eines Plugins gelesen und in Verbindungen umgewandelt. `API_VERSION` bleibt 2.

Eine Revision hält das ganze Projekt ihrer Freigabe in `revisions[].project` (ohne Revisionen und Kommentierung), und ein von Hand gehaltener Stand des Projekts ist eine Revision mit dem `state` `checkpoint`, die keine Seiten sperrt und keinen Revisionsindex bekommt (#1178). `baselines` gibt es nicht mehr: Ein Projekt, mit dem ein Plugin mit `baselines` antwortet, bekommt sie in Revisionen umgewandelt. `API_VERSION` bleibt 2.

Die Nummernschemata des Revisionsindex sind `revision_marking.index_schemes` (Roadmap F19.4), Bibliothekselemente der Art `revision_index_scheme`: Jedes hat einen `name` und `elements`, ein Trennzeichen (`{"kind": "separator", "text": "Rev. "}`) oder den einen Zähler (`{"kind": "counter", "characters": "AKS", "width": 2, "filler": "0"}`, numerisch ohne `characters`). `revision_marking.index_scheme` ist die Bibliotheks-ID des Schemas, das das Projekt verwendet; leer zählt der Index wie bisher (A, B, ... Z, AA). `API_VERSION` bleibt 2.

Eigenschaftswerte sind SI (#1211): Die eingebauten Zahlen mit Einheit (`device.rated_power` in kW, Längen in mm, Zeiten in ms, Temperaturen in °C …) sind Größen, gehalten in `property_rows` in der SI-Einheit ihrer Gruppe und nicht mehr in den `values` ihres Objekts. `get_properties` gibt `value` in SI (`"5500"` für 5,5 kW) und `unit`, diese SI-Einheit (`"W"`; `null` für eine Eigenschaft, die keine Größe ist); `display` bleibt in der Einheit der Eigenschaft (`"5.5 kW"`). `set_properties`, `set_project_defaults` und die `values` einer Region nehmen eine Zahl in SI oder eine Zahl mit Einheit (`"5.5 kW"`). Auch jeder andere gespeicherte eingebaute Wert ist eine Zeile von `property_rows` (#1211, Schritt a2) und kein Eintrag von `values` mehr: Zahlen und Ja/Nein-Werte typisiert, andere Werte und ein Text, der sich nicht als sein Typ lesen lässt (`"007"`), als Text. Nur die Werte, die das Modell ohne das Projekt liest, bleiben in `values` (`page.explicit_wire_junctions`, `page.use_drawn_wire_targets`, `page.cable_per_connection`, `function.cable`, `function.connection_scope`, `function.unused_pins`, `function.plc_*`). `API_VERSION` bleibt 2.

Jede Seite von `project` hat eine Art `kind`: `"Schematic"`, `"Cover"`, `"Overview"`,
`"Graphic"` oder `"Document"`, und eine Seite, die etwas vom Projekt zeigt, dazu, was sie
zeigt: `{"Report": "terminal_diagram"}` (eine Auswertung mit ihrem Namen in
`list_reports`, auch die eines Plugins), `{"Mounting": 12}` und `{"Drilling": 12}` (die
ID des Gehäuses). Ein Projekt, das OpenECraft nicht lesen kann, wird mit der Stelle des
Fehlers abgelehnt (`pages[2].kind.Report: invalid type: unit variant, expected newtype variant`).

Eine Auswertungsseite einer Auswertung eines Plugins wird berechnet, wann immer sie
gezeichnet wird: im Editor und in jedem Export (PDF, SVG, DXF, DWG, das PDF eines
Archivs) eines Hosts, der das Plugin geladen hat. Wo das Plugin nicht geladen ist, zeigt
die Seite ihre eingefrorene Tabelle (`report.frozen` der Seite), wenn sie eine hat,
sonst einen Hinweis, dass die Auswertung nicht verfügbar ist. Eine eingefrorene Tabelle
behält in `links`, wohin ihre Zeilen führen: je Zeile `[<page id>, <item id>]` (Element
0: die Seite) oder `null`.

Ein Befehl, der eine Reihe von Seiten erstellt, füllt die Startseite eines neuen
Projekts (seine einzige Seite, eine Schaltplanseite ohne Inhalt;
`openecraft_core::ops::blank_page` in Rust) und behält ihren Namen, statt eine Seite
daneben anzulegen. Die Seiten, die er hinzufügt, bekommen Namen, die das Projekt noch
nicht hat: die Prüfung warnt vor einem doppelt vergebenen Seitennamen.

`effect` eines Befehls sagt, was er tut: `read` (er liest nur: das Projekt bleibt, wie es
ist), `add` (er fügt dem Projekt nur etwas hinzu) oder `change` (er kann ändern, ersetzen
oder entfernen, was da ist; der Standard). Der MCP-Server gibt es als Annotationen des
Werkzeugs weiter (`readOnlyHint`, `destructiveHint`), nach denen ein Client entscheidet,
ob er seinen Benutzer vor einem Aufruf fragt; ein Plugin in Rust sagt es mit
`.effect(Effect::Read)` nach `reg.command(…)`; `.scope(Scope::Local)` nach `reg.check(…)`
sagt, dass eine Prüfung nur liest, was in ihrer Nähe ist, und `Check::declared(name, title,
read, run)` macht eine Prüfung, die nur neu läuft, wenn sich ihr Ausschnitt des Projekts
(was `read` liefert) ändert; `.check_reads(areas, run)` nach `reg.check(…)` macht eine, die nur neu
läuft, wenn sich diese Bereiche ändern. Der Titel eines Werkzeugs ist sein Name
in Wörtern (`set_spares`: *Set spares*).

`needs_project` eines Befehls ist `false` für einen, der kein Projekt liest, nur eigene Daten
(die mitgelieferte Bibliothek, wie `library_items`): Editor (ohne geöffnetes Projekt), Kommandozeile und
MCP-Server führen ihn aus, bevor ein Projekt geöffnet ist, auf einem leeren Projekt, das danach
verworfen wird; der Standard ist `true`. Nur ein Befehl mit der Wirkung `read` darf das sagen: ein
Plugin, das es für einen anderen Befehl angibt, wird beim Laden abgelehnt, damit keine Änderung
wortlos verloren geht. Ein Plugin in Rust sagt es mit `.without_project()` nach `reg.command(…)` und `.effect(Effect::Read)`.

`right` eines Befehls nennt das Recht je Funktion, das er neben dem Recht braucht, das zu ändern, was er ändert
(Roadmap 4.11): `edit_library`, `edit_parts`, `generate`, `release` oder `export`; ein Plugin in Rust sagt es mit
`.right("edit_library")` nach `reg.command(…)`. Jeder Befehl läuft mit den Rechten des Benutzers am offenen Projekt
(`Plugins::set_rights`, ein geteiltes Projekt: vom Projektserver gegeben): ein fehlendes Recht, oder ein Schritt, der
eine Seite ohne `edit_pages` oder Projektdaten ohne `edit_project` ändert, wird mit der Fehlerart `refused` abgelehnt,
und das Projekt bleibt, wie es war, im Editor, in der Kommandozeile und in MCP gleich. Lesen braucht kein Recht je
Funktion, außer `export`. Prüfvermerke und Prüfergebnisse brauchen `review` oder ein Recht zum Bearbeiten, und eine
Revision zu beginnen, freizugeben oder zu entfernen (auch mit `start_revision`) braucht `release`.

`graphics` eines Befehls, einer Prüfung, eines Berichts, eines Exports oder eines Prompts von `describe` ist `false`
für einen, der keine Zeichnung liest (`document`, `shapes`, `dimensions`, `images` und `ref_drawings` einer Seite):
seine Anfragen erhalten `project` dann in der Engineering-Form, jede Seite ohne diese fünf Felder, auch die Seiten von
`revisions` und ihres `project` und die von `model_options` geparkten, sodass ein Projektordner, der die Zeichnung einer
Seite erst liest, wenn sie gebraucht wird, für ihn keine liest. `"graphics": false` in `plugin.json` ist die Vorgabe
jedes Eintrags des Plugins, auch seiner Bereiche, Berichtsschritte und Berichtsquelle, die kein eigenes `graphics`
haben; ohne beides erhält ein Eintrag wie bisher das ganze Projekt. Eine Seite des Projekts, mit
dem ein Befehl antwortet, behält die Zeichnung der mit ihrer `id` gesendeten Seite (geparkt oder nicht); eine unter
einer neuen `id` geantwortete Seite ist eine neue Seite und behält keine, während die Seite der alten `id` mit ihrer
Zeichnung gelöscht wird. Eine geantwortete Revision steht für die mit ihrem `name` gesendete (in ihrer
Reihenfolge, wo Namen sich wiederholen), sonst, wenn umbenannt, für die nächste gesendete, die kein Name genommen hat;
ihre Seiten und die ihres `project` behalten nur die Zeichnungen der Seiten dieser einen. Die Seiten einer Revision, die der
Befehl hinzufügt, behalten die des Projekts. Mit `"graphics": false` antwortet der Befehl seine Seiten ohne
Zeichnungen, und eine Zeichnung für eine ohne Zeichnung gesendete Seite ist ein Fehler, da sie eine Zeichnung ersetzen
würde, die das Plugin nie gesehen hat: Jede Seite wird ohne gesendet, also kann ein solcher Befehl einer vorhandenen
Seite keine Form, Bemaßung und kein Bild hinzufügen, auch einer ohne Gezeichnetes nicht, nur einer Seite, die er
hinzufügt; ein Befehl, der auf vorhandene Seiten zeichnet, sagt `"graphics": true` oder lässt das Feld weg. Sonst
behält eine Seite die gesendete Zeichnung, wo ihre Zeichnung diese ist, verglichen über den Hash ihrer Grafikdatei,
und eine für eine Seite geantwortete Zeichnung ersetzt die gesendete. Ein Befehl, der ein Feld einer Seite eines
Projektordners ändert, schreibt eine Seitendatei. `API_VERSION` bleibt gleich.

Jeder eingebaute Befehl mit der Wirkung `change` hat den Parameter `start_revision` (`openecraft_api::START_REVISION`, in der
Beschreibung des Befehls): Würde die Änderung freigegebene Seiten bearbeiten, startet der Host die nächste Revision genau
für diese Seiten und führt den Befehl noch einmal aus, im selben Undo-Schritt; ohne ihn schlägt der Befehl mit einem Fehler
fehl, der die Seiten und den Parameter nennt. Ein Befehl weist freigegebene Seiten mit `openecraft_core::model::released::Refusal`
ab (`refuse()` ist der Fehlertext); ein Plugin in Rust oder ein externes Plugin hat den Parameter nur, wenn es ihn selbst deklariert.

Prüfläufe mit Umfang (eine Seite, die Auswahl, ein Strukturknoten, ein Gerät, nur die akzeptierten
Meldungen; Werkzeug `check`) führen eine lokale Prüfung mit einem Einstieg für einige Seiten in einem Aufruf nur auf den Seiten des
Umfangs aus: `Check::on_pages(run)` oder `.check_pages(|prj, analysis, pages| …)` nach `reg.check(…)`
geben diesen Einstieg, `Plugins::check_run(prj, analysis, &CheckRun { … }, previous)` prüft einen Umfang.
Jede andere Prüfung läuft ganz, und nur ihre Meldungen auf den Seiten oder Objekten des Umfangs bleiben;
eine Meldung gehört zum Umfang durch ihre Seite oder durch jedes ihrer Objekte (ihr Element und `objects`),
eine Meldung ohne Seite und Objekte zu keinem Umfang außer dem ganzen Projekt.

Eine Prüfung nennt ihr Gewerk mit `Check::of_trade("fluid")` oder `.check_trade("fluid")` nach `reg.check(…)`, ein
externes Plugin mit `"trade"` in `describe` (`electrical`, `fluid`, `process`, `installation`, `mechanical`; leer, der
Standard: jedes Gewerk). Ein Prüfschema, das nur einige Gewerke behält (`set_check_scheme_trades`), führt die Prüfungen
der anderen nicht aus; eine Prüfung ohne Gewerk läuft unter jedem Schema. `list_checks` nennt das Gewerk jeder Prüfung.

`describe` wird einmal gefragt, wenn das Plugin geladen wird; Prüfungen laufen im Editor
nach jeder Änderung des Projekts, sollten also schnell antworten. Die
Prüfeinstellungen des Projekts gelten auch für die Meldungen von Plugins: Eine Prüfung
kann über ihren Namen abgeschaltet werden, und ihre einfachen Meldungen teilen sich den
Namen der Prüfung als Code (Änderungen der Stufe gelten dann für alle) und können
einzeln akzeptiert werden.

Artikel können `symbol` auf den Schlüssel einer Symboldefinition des Projekts setzen.
Die gemeinsame Logik zum Platzieren von Artikeln verwendet diese Definition in Editor,
CLI und MCP. Ein leerer Schlüssel behält die bisherige vorlagenbasierte Auswahl.
`source_data` an Artikeln und Symboldefinitionen kann Kennungen des Importers und
Herstellereigenschaften als JSON aufbewahren. `Project.import_sources` ordnet stabilen
Quell-IDs JSON-Datensätze zu, einschließlich Datensätzen, die keine eigene
Bearbeitungsoberfläche haben. Diese Felder sind für ältere Dateien optional.

Portable native Makro-Clips können `symbol_defs` tragen, ein Array von
Symboldefinitionen des Projekts. Das Einfügen eines Clips installiert fehlende
Definitionen und benennt kollidierende eingehende Schlüssel um, wobei lokale Änderungen
erhalten bleiben und die eingehenden Instanzen aktualisiert werden. Die optionale Map
`devices` und das Array `parts` tragen Betriebsmittelzuordnungen und Katalogdatensätze.
Das Einfügen benennt Betriebsmittelzuordnungen mit ihren Instanzen um und installiert
fehlende Artikel, ohne lokale Katalogdatensätze zu überschreiben. `Part.symbol` folgt
umbenannten Definitionen. Makrovorschauen lösen mitgelieferte Definitionen auf, bevor
sie das Zielprojekt befragen.
Der
Befehl `insert_macro` nimmt ein natives Makro als JSON-Zeichenkette sowie `page`, `x`
und `y` an. Ein Makro mit `autoconnect` (ein EPLAN-Fenstermakro, das keine Verbindungen
enthält) zeichnet die automatischen Verbindungen zwischen seinen eigenen Objekten, die zu
seinem Makrokasten gehören; das Ergebnis zählt sie in `wires`. Editor, CLI und MCP stellen denselben Befehl bereit. Große
CLI-Parameterobjekte können als `--json @parameters.json` übergeben werden, um die
Grenzen für Shell-Argumente zu umgehen.
Ein Makro kann `properties` tragen, die benutzerdefinierten Eigenschaftsdefinitionen,
die seine Werte verwenden (optional; ältere Makros haben keine). Beim Einfügen eines
Makros entscheidet die Projekteinstellung `accept_properties_from_macros` (`ask`,
`always`, `never`), ob Definitionen, die dem Projekt fehlen, in seine Eigenschaftsdatenbank
übernommen werden (nach ID, dann Schlüssel, wie `import_property_library`). `insert_macro`
behandelt `ask` wie `always`; nur der Editor fragt. Eine Definition, deren ID schon eine
andere Definition des Projekts hat, erhält eine neue ID. `set_accept_properties_from_macros`
(`value`: `ask`, `always` oder `never`; ohne `value` meldet es die Einstellung) ändert
die Einstellung.
Anschlüsse von Benutzersymbolen können `internal: true` für Anschlussknoten von Brücken
setzen. Sie nehmen weiterhin an lokalen Brücken teil, erscheinen aber nicht als
physische Endpunkte des Betriebsmittels. Ein Leiter, der durch einen internen Anschluss
läuft, verbindet sich mit ihm; andere Anschlüsse brauchen dort ein Leiterende.
`list_nets` gibt die native Zugehörigkeit nach Symbol-ID und nullbasiertem
Anschlussindex aus; sein Array `pins` enthält physische Endpunkte von Betriebsmitteln.
Das zusätzliche Array `connection_points` enthält Verbindungsknoten und interne
Anschlusspunkte von Brücken, die zu einem verdrahteten oder physischen Netz gehören,
ohne Endpunkte von Betriebsmitteln oder leere Netze hinzuzufügen. Importer können
Pfade, die an diesen Punkten enden, über denselben Befehl in Editor, CLI und MCP
prüfen.
`bridge_terminals` ist standardmäßig true und kann für einzelne Leiterzüge abgeschaltet
werden.
`list_connections` liefert physische Leiterziele von Anschluss zu Anschluss als Objekte
`from` und `to`, die eine Symbol-ID und einen nullbasierten Anschlussindex enthalten,
zusammen mit Potenzial, Leiternummer, Farbe, Querschnitt, Kabel und Ader. Interne
Brücken von Betriebsmitteln erhalten die elektrische Durchgängigkeit, ohne externe
Fertigungsleiter zu erzeugen.
Benutzersymbole für Verbindungsknoten können `directed_junction: true` setzen: Ihre
`bridges` beschreiben dann auch physische Zielpfade zwischen auseinanderliegenden
Anschlüssen. `set_symbol_junction_paths` nimmt einen Symbolschlüssel und
`paths: {"links": [[0, 1], [0, 2]], "directed": true}` an; der Symboleditor stellt
dieselben Pfade bereit. Die Seiteneigenschaft `page.use_drawn_wire_targets` erhält
explizite Abzweige an Anschlusspunkten von Betriebsmitteln und verfolgt Leiter durch die
internen Brücken von Betriebsmitteln. Auf solchen Seiten und auf Seiten mit expliziten
Verbindungsknoten zählen Anschlüsse eines Symbols an derselben Position als ein
Anschluss.
Benutzersymbole können `pin_directions` angeben, eine Map von nullbasierten
Anschlussindizes auf lokale Richtungsmasken (oben 1, rechts 2, unten 4, links 8).
Ausgelassene Einträge erlauben jede Seite; null schaltet automatische Seitenkontakte ab.
Richtungen folgen der Drehung und Spiegelung der Instanz. Gespeicherte Leiterendpunkte
verbinden immer. `set_pin_connection_directions` nimmt `symbol`, `pin` und `directions`
an (`"up,right"`, `"all"` oder `"none"`); der Symboleditor stellt dieselben Richtungen
bereit. Neue automatische Leiter verwenden diese Richtungen.
Benutzersymbole können außerdem `pin_label_sides` angeben, eine Map von nullbasierten
Anschlussindizes auf die Seite (`left`, `right`, `above`, `below`, in der eigenen
Ausrichtung des Symbols), die die automatische Platzierung für die Bezeichnung dieses
Anschlusspunkts zuerst versucht; ist sie belegt, folgen die anderen Seiten.
`set_pin_designation_side` nimmt `symbol`, `pin` und `side` an (eine davon oder `auto`);
der Symboleditor stellt dieselben Seiten bereit.
Die Seiteneigenschaft `page.explicit_wire_junctions` macht Kreuzungen von Endpunkt zu
Leiterinnerem nichtleitend, sofern kein Verbindungsknoten sie verbindet, und Anschlüsse
von Betriebsmitteln verbinden nur mit gezeichneten Leiterendpunkten. Interne
Schienenanschlüsse und Anschlüsse von Verbindungsknoten behalten Seitenkontakte.
Verbindungspunkte und Prüfungen offener Enden verwenden dieselben Regeln.
`device_box_roles` fügt Geräteboxen `SymbolInst.box_role` hinzu: `extension` fügt dem
Betriebsmittel des Kennzeichens der Box Anschlusspunkte hinzu, `view` zeigt Anschlusspunkte, die es schon hat, und verbindet sie über
Seiten hinweg nach Betriebsmittel und Bezeichnung; der Standard `device` wird in der Datei ausgelassen.
Eine Instanz eines Unterbrechungspunkts kann `function.connection_scope` in ihren
`values` speichern. Punkte verbinden und querverweisen nur andere mit demselben
Geltungsbereich und derselben Beschriftung; ein leerer Geltungsbereich behält das
bisherige projektweite Verhalten. Die Beschriftung bleibt der gezeigte Name. Diese
Eigenschaft ist über die Eigenschaftsdatenbank im Editor und die gemeinsamen
Eigenschaftsbefehle von CLI/MCP bearbeitbar.
Benutzersymbole können `fluid_ports` angeben, eine Map von nullbasierten
Anschlussindizes auf `supply`, `pressure`, `working`, `exhaust`, `return`, `pilot`,
`suction`, `leakage`, `measuring` oder `passage`. Ein ausgelassener Eintrag behält die
Ableitung aus der Bezeichnung. Diese Rollen überstehen Bibliothekskopien, portable
Makros und die Serialisierung des Projekts; `list_symbols` gibt sie aus und
`set_fluid_port_role` bearbeitet oder leert einen Eintrag (`role: "automatic"`) über den
Bereich Plugins des Editors, CLI und MCP. Der Symboleditor bietet die Rolle auch am
gewählten Fluidanschlusspunkt an.
`FieldKind::TagName` zeigt den Betriebsmittelnamen ohne geerbte Struktur und bleibt
dabei mit dem Kennzeichen der Instanz verknüpft. Plotrahmen können `visible: false`
setzen, wenn importierte Grafik ihren eigenen Rand und ihr eigenes Schriftfeld enthält;
die Papiergeometrie bleibt verfügbar. `ZeroBasedNumbers` wird für Spaltenbeschriftungen
von Quellzeichnungen unterstützt. PNG-Zeichnungsbilder, einschließlich Palettenbildern
und Transparenz, werden mit einer weichen Bildmaske nach PDF exportiert.
`Func::Graphic` hält dekorative Grafik aus der Betriebsmittelkennzeichnung und der
Netzlistenauswertung heraus und behält dabei bearbeitbare Symbolprimitive.

Symboldefinitionen des Projekts können ein Zeichnungsprimitiv `Image` enthalten. Es
trägt einen Datei-`name`, base64-kodierte `data` und vier `corners` in lokalen
Symbolkoordinaten, geordnet oben links, oben rechts, unten rechts, unten links.
Der Editor und die SVG-/PDF-Ausgabe wenden die Drehung und Spiegelung des Symbols auf
diese Ecken an. Bestehende Darstellungen von Zeichnungsprimitiven werden neben Bildern
unterstützt.

Benutzersymbole können eine `domain` von `Electrical`, `Fluid` oder `Process` angeben.
Ältere Symboldateien haben standardmäßig `Electrical`. Fluid- und Prozessanschlusspunkte
nehmen an Fluidnetzen teil, und ihre Verbindung mit einem elektrischen Anschluss wird
als gemischtes Netz gemeldet.

`Field`-Primitive nehmen einen optionalen `angle` in Grad an, mit derselben Konvention
wie Symboltext. Wird er ausgelassen, bleibt das bisherige Verhalten waagerechter
Beschriftungen. Ihr `kind` kann auch `{"Pin": 0}` sein (nullbasierter Anschlussindex),
das der Anschlussbezeichnung der platzierten Instanz folgt. Die gezeigte Bezeichnung
einer Klemme verwendet `Label`.

Die Funktion `Auxiliary` stellt eine zusätzliche Betriebsmittelfunktion mit elektrischen
Anschlüssen und einem Querverweis auf ihre Hauptfunktion dar, ohne einen Kontakttyp zu
erfinden. `Junction` hat kein Betriebsmittelkennzeichen und verbindet nur die in seinen
Brücken aufgeführten Pfade. Seine Anschlusspunkte sind lokale Routing-Knoten und sind
von den Endpunkten der Betriebsmittel in der Netzliste ausgenommen.

Leiter können `hide_labels: true` setzen, wenn ihre Leiternummern und
Kabel-/Aderbeschriftungen bereits als getrennte Anmerkungen gezeichnet sind. Elektrische
Eigenschaften und Berichte bleiben verfügbar. Das Feld der Leitereigenschaften und der
Befehl `update_wire` können die automatischen Beschriftungen wiederherstellen; neue
Leiter zeigen standardmäßig Beschriftungen.

Ein vollständiges Beispiel liegt in [`examples/plugins/page_notes`](../../examples/plugins/page_notes).

### CAD-Zeichnungskoordinaten

Die CLI/MCP-Werkzeuge `import_dxf` und `import_dwg` liefern `source_bounds` (Punkte
`min` und `max` in dekodierten Zeichnungsmillimetern, Y nach oben) und `page_origin`
(die Seitenposition der oberen linken Grenze der Quelle), neben `scale`. Für einen
importierten Seitenpunkt `p` sind seine Quellkoordinaten `source_bounds.min.x +
(p.x - page_origin.x) / scale` und `source_bounds.max.y -
(p.y - page_origin.y) / scale`. Dies schließt die Einheitenumrechnung der Zeichnung ein
und erlaubt externen Importern, ein gestaltetes Ansichtsfenster anzuwenden. Die
bestehende Seitenplatzierung und die Standardwerte der Parameter bleiben unverändert.

### EPLAN-Fenstermakros

Das Zeichnungs-Plugin nimmt PXF-Fenstermakro-XML mit `import_ema` an (Parameter `xml`). Sein Ergebnis listet native Symboldefinitionen, Funktionstypen, Varianten-IDs, Makros mit mehreren Betriebsmitteln und nicht aufgelöste Verweise. Ein erneuter Import erhält lokal bearbeitete Definitionen. Der Befehl `place_part` nimmt einen optionalen Symbolschlüssel `variant` an: eine importierte Variante des Artikels oder ein beliebiges Symbol des Projekts (gezeichnet oder aus KiCad importiert), dessen Anschlusspunkte die einer Funktion des Artikels sind. Das Dateiwerkzeug `import_eplan_symbols` von CLI und MCP liest ein EMA, ein EDZ, ein begleitendes Artikel-XML oder einen Herstellerordner mit einer gewählten Artikelnummer; ohne Artikelnummer importiert es jedes Fenstermakro unterhalb des Ordners, mit einem Bericht je Datei. Die Symbolbibliothek enthält keine 3D-Modelle: Ein 3D-Fenstermakro allein gibt sein Modell dem mit `part` genannten Projektartikel, sonst wird nur seine Größe gemeldet. Ein 2D-Fenstermakro verwendet `part` nicht.

`import_eplan_symbol_definitions` (Zeichnungs-Plugin) liest die Symboldefinitionen `user:eplan-lib:LIBRARY:NUMBER:VARIANT` eines EPLAN-Projektexports (Parameter `xml`, der PXF-Text). `symbols` nennt sie (`IEC_symbol/20/0`, `IEC_symbol/20` für alle Varianten); ohne Angabe liest der Befehl die Master, die die Makros der Artikel des Projekts nicht zuordnen konnten und die noch keine Definition haben, und mit `refresh` auch die Definitionen des Projekts. Sein Ergebnis nennt die gelesenen `keys`, die Anzahl `added`, die ersetzten Schlüssel `replaced` und die nicht gefundenen Symbole `not_found`. `import_eplan_symbols` gibt ihm eine Projektexportdatei weiter.

`product_designation_fields` gibt die Art `{"Product":N}` von `Prim::Field` bekannt. Sie zeigt die letzten N Ebenen der Produktkennzeichnung des aktuellen Instanzkennzeichens, ohne Funktions- und Ortsaspekt; null verhält sich wie eins. Das Feld aktualisiert sich nach dem Umbenennen und übersteht die Serialisierung von Symbolbibliothek und Projekt. Der Symboleditor stellt die Anzahl der Ebenen bereit; Plugins verwenden dasselbe serialisierte Primitiv über Symboldefinitionen. Hosts ohne dieses Merkmal können diese Feldvarianten nicht laden.

`function_text_fields` gibt die Art `"FunctionText"` von `Prim::Field` und den optionalen `default_function_text` von Benutzersymbolen bekannt. Das gemeinsame Platzieren initialisiert den nativen Funktionstext der Instanz aus dem Standard der Bibliothek. Felder geben den aktuellen Wert der Instanz aus, einschließlich transformiertem mehrzeiligem Text; der automatische Kennzeichenblock lässt einen doppelten Funktionstext aus, wenn ein explizites Feld existiert. `list_symbols` liefert den Standard der Bibliothek.

`function_part_selection` gibt funktionsspezifische Verweise auf zugewiesene Artikel bekannt. Die Eigenschaft `function.part_index` wählt eine einsbasierte Position in den Artikeln des Betriebsmittels und hält deren Artikelnummer in `SymbolInst.values["function.part_number"]` fest. Das Entfernen früherer Artikel ändert diesen Verweis nicht. Ein entfernter gewählter Artikel ergibt eine leere Auswahl, Position null und eine Projektmeldung; das Setzen einer vorhandenen Position repariert dies, während das Leeren der Position die automatische Auswahl des ersten Artikels zurücksetzt. Eigenschaften `part.*` an einer Funktion lesen nur ihren gewählten Artikel; Eigenschaften des Betriebsmittels behalten ihr aggregiertes Verhalten. `function.manufacturer` unterstützt eine explizite bearbeitbare Überschreibung mit Rückfall auf den gewählten Artikel, und `function.selection_text` behält gestalteten Auswahltext unabhängig von den Typnummern des Katalogs. Der registrierte Befehl `list_function_parts` liefert den gewählten Artikel und die bearbeitbaren Attributwerte jeder Funktion zur Stapelprüfung.

`property_blocks` gibt `Prim::PropertyBlock` bekannt, mit geordneten Zeilen `Property(key)`, `Field(FieldKind)` und `Text(value)`, lokalen Vektoren `pos` und `step`, Schrift-`size`, waagerechtem `anchor`, Text-`angle`, `align` (`Start`, `Middle`, `End`) und optionaler RGB-`color`. Der gemeinsame Renderer von Zeichenfläche und Export löst Eigenschaften an der ursprünglichen Funktion mit vollem Kennzeichen auf, überspringt leere Werte und lässt jede Zeile fließen, bevor er Symboltransformationen anwendet. `default_values` von Benutzersymbolen initialisiert bearbeitbare Instanzeigenschaften beim gemeinsamen Platzieren; `list_symbols` gibt Standardwerte und Blöcke aus. Der Symboleditor unterstützt das Erstellen und Bearbeiten von Blöcken und Standardeigenschaften.

Das Projektmerkmal `wire_type` erhält den Leiteraufbau in `Wire.wire_type`.
`update_wire` nimmt `wire_type` an; `list_connections` liefert ihn für jede physische
Verbindung. Die bearbeitbare Verbindungstabelle hängt Leitertyp nach ihren
ursprünglichen neun Spalten an; Verbindungsberichte enthalten denselben Wert. Leer
bedeutet nicht angegeben.

Verbindungsklassen (`Project.connection_classes`: `name`, `color`, `cross_section`,
`wire_type`, `description`) geben Verbindungen gemeinsame Werte, ohne ihre Netze zu
verbinden. Eine Verbindung bezieht sich über den Namen auf eine Klasse (`Wire.class`), ein
Verbindungsdefinitionspunkt gibt seiner Verbindung die Klasse, die er trägt
(`ConnDef.class`); beide sind leer und fehlen in der Datei, solange keine Klasse verwendet
wird. Farbe und Querschnitt einer Verbindung kommen aus der Projektvorgabe, dann dem
Potenzial, dann der Klasse (der eigenen, sonst der einer mit ihr verbundenen
Verbindung), dann dem, was an der Verbindung, einer mit ihr verbundenen Verbindung oder
ihrem Definitionspunkt gesetzt ist; das Nächste gewinnt. Das Umbenennen oder Entfernen
einer Klasse, deren Verbindungen auf freigegebenen Seiten liegen, wird ohne
`start_revision` abgelehnt. `get_page` (`resulting_color`,
`resulting_cross_section`), die Verbindungsliste, die Verbindungsfarben auf den Seiten und die Farb- und Querschnittsbeschriftungen der Verbindungen lesen
sie ebenso, und `list_connections` nimmt den `wire_type` der Klasse, wo die Verbindung
keinen hat. Kabeladern behalten die Werte ihres Kabels. `list_connection_classes` listet
die Klassen mit der Zahl ihrer Verbindungen auf, `set_connection_class` legt eine an oder
ändert sie (`new_name` benennt sie samt ihren Verbindungen um), `remove_connection_class`
entfernt eine: Ihre Verbindungen und Definitionspunkte verlieren die Klasse und
übernehmen ihre Werte wieder vom Potenzial oder der Vorgabe (`wires_released`).
`update_wire` und `add_connection_definition` nehmen `class` an (leer: keine; ein
unbekannter Name wird abgelehnt).

Das Merkmal `physical_wire_routes` gibt die kontaktbewusste Leiterverfolgung bekannt.
`list_connections` enthält `route_traced` und `wires` (native Seiten-ID und Leiter-ID).
Jede Verbindung hat außerdem einen `key`, ihre beiden Anschlüsse sortiert, geschrieben
`<Symbol-ID>:<Anschluss>-<Symbol-ID>:<Anschluss>` (Anschlussindex ab 0): Das Tauschen der
Enden, ein Umbenennen und ein Verschieben behalten ihn, das Umklemmen eines Endes ändert ihn.
Die Anschlüsse eines Netzes mit drei oder mehr Anschlüssen ohne gezeichnete Wege
(`route_traced` ist false) werden in ihrer Reihenfolge auf den Seiten und in den Schränken
verkettet: Ein weiteres Betriebsmittel im Netz, eine andere Reihenfolge der Seiten oder ein
anderer Platz kann andere Paare und damit andere Schlüssel ergeben. Parallele Kabeladern
zwischen denselben zwei Anschlüssen sind Verbindungen mit demselben `key`. Das Objekt
`connection:<key>` benennt das Paar der Anschlüsse; es hat nur in einer
Auswertungsdefinition mit `"root": "connection"` Eigenschaften (`from`, `connection.from`, …).
Ein Verbindungsdefinitionspunkt (`ConnDef`) ist an seine Linie gebunden: `line` ist die ID
seines Leiters und `t` der Anteil der gezeichneten Länge des Leiters ab seinem Ende `a` (0 bis 1);
`pos` bleibt daneben für Versionen, die die Bindung nicht kennen, und ein Punkt ohne Linie
wird beim Öffnen des Projekts über seine Lage gebunden. Verschieben, Strecken, Biegen oder
Neuverlegen des Leiters, sein Auftrennen durch ein eingefügtes Symbol und das
Zusammenfassen mit einem Leiter in einer Flucht halten den Punkt auf seinem Stück der
Linie; einen Punkt auf keiner Linie meldet die Prüfung `orphan_definition_point`.
`targets` bleibt in der Datei erhalten, `fixed` hält eine von Hand gesetzte Nummer; `targets` wertet noch
nichts aus.
`place_definition_point` setzt einen Punkt über `line` und `t` (abgelehnt außerhalb von 0
bis 1 oder für einen Leiter, der nicht auf der Seite liegt); es nimmt die Werte von
`add_connection_definition`. Mit `line` 0 setzt es einen Punkt auf keiner Linie, der die
Verbindung zwischen `from` und `to` vorplant, zwei Anschlüssen in der Form
`<Symbol-ID>:<Anschluss>` (abgelehnt für einen unbekannten oder zweimal denselben):
`list_connections` führt diese Verbindung mit den Werten des Punkts und ohne `wires`, solange
keine gezeichnete Verbindung ihren Schlüssel hat, und einen Punkt, dessen Anschluss fehlt,
meldet `orphan_definition_point`. Dieselbe Verbindung erneut zu planen ändert ihren
Punkt; einen geplanten Punkt, dessen Verbindung gezeichnet ist, meldet
`conflicting_definition_points`. Die automatische Nummerierung vergibt seine Nummer an
keine andere Verbindung.
Die Adern eines Kabels führen Verbindungen über deren Schlüssel (Roadmap 2.29): `assign_core`
(`cable`, `core`, `connection` als `key` aus `list_connections`; ohne ihn wird die Ader
freigegeben) lehnt eine Verbindung ab, die eine andere Ader führt, `set_core_spare` markiert
eine Reserveader, `add_shield` (`extent` `all`, `group` mit den `cores`, die er umfasst, oder
`external`) und `remove_shield` bearbeiten die Schirme, und `list_cable_cores` listet Adern und
Schirme mit ihren IDs. Ein eingefügtes Kabel führt keine Verbindung. Die Prüfung `cable_cores`
meldet eine Ader, deren Verbindung nicht gezeichnet ist, eine Verbindung, die zwei Adern führen,
und Daten oder einen Gruppenschirm an einer Ader, die das Kabel nicht hat. Leiter behalten
`cable` und `core`, bis stattdessen die Adern gelesen werden.
Die Nummer einer Verbindung steht auf ihren Definitionspunkten (gesetzte Punkte zuerst: auf
einer Verbindung zwischen zwei Anschlüssen der entlang der Leiter näher an ihrer Quelle,
sonst die kleinste ID); die Prüfung `conflicting_definition_points` meldet eine Verbindung,
deren gesetzte Punkte verschiedene Werte geben (sie ersetzt die Prüfung
`connection_definitions`). Auf ihren Leitern steht keine Nummer: Setzen oder Ändern eines Punkts schreibt seine
übrigen Werte auf die Leiter (`wires_changed` zählt sie), nicht aber seine Nummer.
`update_wire number=` und die Leiternummerierung schreiben die Nummer auf die Punkte der
Verbindung; eine Verbindung ohne Punkt erhält einen Punkt für ihre Nummer (`hidden: true`,
nur als Leiternummer gezeichnet). Die Leiternummern einer älteren Datei gehen beim Öffnen
auf solche Punkte über.
`get_page`, `trace_wire_routes` und `update_wire` antworten mit der Nummer der Punkte.
Wenn `route_traced` false ist, ist die Leiterliste der bisherige netzweite
Geltungsbereich der Eigenschaften, kein nachgewiesener Pfad von Punkt zu Punkt. Seiten
mit expliziten Verbindungsknoten halten leiterlokale Eckpunkte getrennt, bis ein
gültiger Endpunkt, Verbindungsknoten oder gerichteter Anschlusskontakt sie verbindet.
Diese Regeln gelten auch, wenn eine Kreuzung über einen anderen Weg zu einem Netz
gehört.

`trace_wire_routes` nimmt `routes: {"pairs": [{"from": {"symbol": 12, "pin": 0},
"to": {"symbol": 34, "pin": 0}}]}` an und liefert ein geordnetes Ergebnis für jedes
Paar. Es verfolgt exakte lokale gezeichnete Endpunkte, einschließlich virtueller
Unterbrechungspunkte, ohne zwischen gleichen Potenzial- oder Unterbrechungsnamen zu
springen. Jedes Ergebnis hat `route_traced` und `wires` mit nativen Seiten-/Segment-IDs
und ihren Leitereigenschaften. Dies prüft einen bestimmten Abzweig, auch wenn die
physische Verdrahtungsliste einen anderen gültigen Pfad durch ein benanntes Netz wählt.
Ein ungültiger oder nicht verbundener Endpunkt hat keinen verfolgten Weg.

### Vollständige SPS-Modulkanäle

Das Projektmerkmal `multi_channel_plc` gibt `UserSymbol.plc_channels` bekannt, das auch `list_symbols` ausgibt. Jede Kanaldefinition enthält einen stabilen `key`, einen nullbasierten richtungsbezogenen `index`, eine optionale Richtung `input`, `analog`, `data_type`, `designation`, nullbasierte physische `pins` und einen optionalen `signal_pin`. Bestehende einkanalige Metadaten `plc_channel` werden weiter unterstützt. Ein einzelner SPS-Anschlusspunkt ohne Kanäle (`plc_in`, `plc_out`, `plc_ai`, `plc_ao` und ihre Kopien) gibt Richtung und Signal in `UserSymbol.plc_point` an: `digital_input`, `digital_output`, `analog_input` oder `analog_output`, das auch `list_symbols` ausgibt.

Instanzwerte von Kanälen verwenden die einsbasierten Eigenschaftsschlüssel `function.plc_address[1]`, `function.plc_symbol[1]`, `function.plc_comment[1]` und `function.plc_data_type[1]`. Bibliotheksdefinitionen sollten konfigurierte Adressen und Signalnamen leer lassen. Eigenschaftsblöcke können auf diese Schlüssel verweisen, um die aktuelle Konfiguration zu zeigen. `get_plc_points` liefert eine Zeile je Kanal mit seinen physischen Anschlussindizes; `set_plc_channel` bearbeitet einen Kanal über eine Symbol-ID und einen nullbasierten Kanalindex. Zeilenschlüssel der SPS-Tabelle verwenden `symbol_id:channel_index` für vollständige Module und behalten numerische Symbol-IDs für einzelne Punkte alter Art. Leere und richtungslose Kanäle sind von SPS-Variablenexporten ausgenommen.

### Verknüpfte Darstellungen von SPS-Kanälen

Das Merkmal `linked_plc_channels` fügt `SymbolInst.plc_bindings` hinzu, eine Map von nullbasierten Kanalindizes auf `{group, primary}`. Eine nicht leere Gruppe kennzeichnet denselben logischen Kanal über Darstellungen mit demselben vollen Betriebsmittelkennzeichen hinweg. Setzen Sie `primary` an der elektrischen Darstellung, deren physische Anschlüsse und Ort für die E/A-Navigation verwendet werden sollen. Verschiedene volle Betriebsmittelkennzeichen halten kopierte Betriebsmittel unabhängig.

Die SPS-Übersicht, Hardwarezählungen, Tabellen und Variablenexporte verwenden logische Kanäle. Kanalbearbeitungen, Bearbeitungen indizierter Kanaleigenschaften, die Neuadressierung von Karten und der Import von Symboltabellen aktualisieren alle verknüpften Ansichten; eine freigegebene Ansicht weist die ganze Kanalbearbeitung zurück. Bestehende gestaltete Werte bleiben an jeder Ansicht gespeichert. Leere gezeigte Felder können auf eine andere verknüpfte Ansicht zurückfallen. `get_plc_points` liefert standardmäßig logische E/A-Zeilen; `representations:true` liefert alle Schaltplandarstellungen mit ihren eigenen gespeicherten Werten, physischen Anschlussindizes und Bindungsmetadaten zur verlustfreien Importprüfung.

Das Merkmal `plc_channel_indices` fügt den optionalen `ChannelBinding.index` hinzu, die kartenbezogene Hardware-Kanalnummer. Speichern Sie die Hardwarenummer der Modulübersicht an jeder verknüpften Ansicht, auch wenn eine elektrische Ansicht nur einen lokalen Kanal enthält. `get_plc_points.hardware_index` gibt diese Nummer getrennt vom symbollokalen Index `channel` aus, den `set_plc_channel` verwendet. Die Neuadressierung und die logische Kanalbezeichnung verwenden die Hardwarenummer. Ältere Bindungen ohne explizite Nummer fallen auf die vollständigste verknüpfte Moduldefinition zurück, sodass fortgeführte Projekte nach dem Umordnen von Blättern nutzbar bleiben.

Artikel, die vollständige SPS-Module darstellen, verwenden ein `FunctionTemplate` je Kanal, mit `PlcInput`, `PlcOutput`, `PlcAnalogInput` oder `PlcAnalogOutput` und den physischen Anschlussbezeichnungen dieses Kanals. Lassen Sie wiederverwendbare Signalbeschreibungen leer. Die native Funktionsverwendung und Reserveberechnungen zählen verknüpfte Schaltplankanäle einmal und schließen Schaltschrankgrafik aus. `list_device_descriptions` enthält analoge Funktionskapazitäten; `list_unplaced` erkennt belegte Modulkanäle über die Hardware-Identität, unabhängig vom konfigurierten Adresstext.

`set_plc_card` erhält gestaltete Kanaladressen bei Änderungen, die nur Metadaten betreffen. Die Angabe von `start_byte`, `output_byte`, `readdress:true` oder eines Rockwell-`slot` baut die Adressen aus der Konfiguration neu auf. Eine importierte Kopfbeschreibung mit leeren Ports und ohne konfigurierten Bus behält eine leere Portliste; sie erhält keine abgeleitete PROFINET-Schnittstelle.

Baugruppenträger sind Zeilen ihrer Station (`racks` einer Station in `get_plc_hardware`: Nummer, Steckplätze, Teil). `set_rack` legt einen an oder ändert ihn, `remove_rack` entfernt ihn und lässt seine Karten ohne Baugruppenträger an der Station. Eine Karte verweist über eine verborgene ID auf ihren Baugruppenträger; `set_plc_card` nimmt die Nummer des Baugruppenträgers der Station der Karte und legt ihn an, wenn die Station keinen mit dieser Nummer hat. `plc_hardware` meldet eine Karte auf einem Baugruppenträger, den ihre Station nicht hat, und einen Steckplatz jenseits der Steckplätze ihres Baugruppenträgers.

Adressbereiche (`areas` eines Moduls in `get_plc_hardware`, als `I0:16`: Eingänge oder Ausgänge, Anfangsbyte, Größe in Bit) werden aus den Anfangsbytes und der Beschreibung einer Karte abgeleitet. `set_plc_card` nimmt `areas`, um sie zu speichern, was auch die Anfangsbytes setzt; ein neues Anfangsbyte verschiebt gespeicherte Bereiche mit, und ein leerer Text kehrt zu den abgeleiteten zurück. `plc_hardware` meldet zwei Karten eines Adressraums, deren Bereiche ein Bit teilen. `terminal_strips_and_plc` meldet eine symbolische Adresse, die von mehr als einem Punkt eines Adressraums verwendet wird, ohne Rücksicht auf Groß- und Kleinschreibung.

Die Umwandlung des Stationsschemas schließt digitale Kanäle vollständiger Module und ihre verknüpften Darstellungen ein. Sie behält jeden konfigurierten Adressversatz und Signalnamen. Eigener Adresstext, der keine unterstützte digitale Adresse ist, bleibt unverändert.

Das Merkmal `explicit_panel_mounts` unterstützt `EnclosureKind::Assembly`, eine offene Montagefläche ohne implizite Hüllen- oder Plattengeometrie, und `ItemKind::MountingPlate`, ein explizites Element mit gestalteter Position, Größe und Dicke. Explizite Plattenelemente unterdrücken auch die Standardplatte eines Schaltschranks. Koordinaten bleiben im gemeinsamen Bezugssystem des Gehäuses. `PanelItem.mounted_on` verweist auf ein anderes Element im selben Gehäuse; `mounting_explicit:true` unterscheidet ein explizit freies Element von der abgeleiteten Schienenplatzierung alter Art. `rail_mount_override:true` behält den Bezugspunkt der Instanz über das native Laden und die Artikelaktualisierung hinweg. `rail_vertical:true` misst den Bezugspunkt quer zur Schiene entlang x statt y.

Verwenden Sie `add_enclosure` / `set_enclosure` mit `assembly:true`, `place_mounting_plate` und `set_panel_item` mit `mounted_on`, Abmessungen, `rail_offset`, `clip_on`, `rail_vertical` und `rail_mount_override`. Verschiebungen und Tiefenänderungen des Trägers nehmen Nachkommen einmal mit, einschließlich verschachtelter Träger. Explizit gelöste Elemente behalten ihre Position. Elementlisten geben die Montagefelder aus. Portable Kopien und Musterkopien ordnen interne Montageverweise neu zu; das Löschen eines Trägers löst überlebende Kinder. Sowohl waagerechte als auch senkrechte Schienen unterstützen Fangen und Anordnen. Ursprüngliche Projektdaten ohne diese optionalen Felder behalten das Verhalten alter Art.

Das Merkmal `individual_panel_terminals` fügt `PanelItem.terminal` hinzu: Eine nicht leere Bezeichnung bindet eine Grundfläche und ihren eigenen Artikel an eine Klemme einer Leiste. Leer behält das Layout der ganzen Leiste. Physische Punkte, 3D-Netze, virtuelle Verdrahtung und 3D-Kabelendpunkte lösen jede Klemme getrennt auf; mehrdeutige wiederholte Platzierungen wählen kein beliebiges Element. Funktionsspezifisch gewählte Artikel bestimmen auch das Layout der Klemmenleiste. `place_panel_device` erstellt ein explizit bemaßtes Betriebsmittel oder eine Klemme; `set_panel_item` kann seine Klemmenbezeichnung bearbeiten. `get_panel_points` gibt erzeugte oder exakte physische Punkte über die gemeinsame API aus.

Das Merkmal `explicit_panel_geometry` behält `PanelItem.single_part`: Die Grundfläche stellt nur ihren eigenen Katalogartikel dar, auch ohne Klemmenbezeichnung. Fehlende Katalogabmessungen können mit der Grundfläche der Instanz nicht exakte Anschlusspunkte erzeugen, ohne den Katalog umzuschreiben. Mehrere physische Ansichten werden nur dann über den gewählten Artikel aufgelöst, wenn er eindeutig ist. `Enclosure.no_implicit_plate` unterdrückt die Standardplatte, während `mounting_origin: [x,y,z]` einen expliziten Bezugspunkt der Montagefläche in Gehäusekoordinaten angibt. Offene Baugruppen haben standardmäßig den Bezugspunkt null und die volle Ausdehnung der Fläche; ihre Verlegeräume haben keine Schaltschrankwände. Die Befehle zum Hinzufügen/Setzen von Gehäusen stellen `implicit_plate`, `mounting_origin` (Objekt mit x/y/z; leer setzt zurück), `mounting_size` (Objekt mit width/height für eine Platte, die nicht zentriert ist; leer setzt zurück) und `door_hinge` (`left` oder `right`, die Kante, an der die Tür von vorn gesehen angeschlagen ist) bereit, und die Befehle zum Platzieren/Bearbeiten von Betriebsmitteln stellen `single_part` bereit. Explizite Platten tragen ihren eigenen Artikel zur Materialliste bei.

Das Merkmal `mounting_planes` behält `Enclosure.planes`, die Montageebenen eines Schaltschranks (`id`, `name`, `kind` `plate`, `partition` oder `swing_frame`, die Fläche `base`, zu der sie parallel liegen, `x`, `y`, `w`, `h`, `distance`, `thickness`, `part`, `standoff` (leer: der Katalog-Abstandsbolzen in der Länge von `distance`), `hinge`), und den Flächenwert `{"Plane":[id, side]}` der Elemente auf Seite 0 oder 1 einer solchen Ebene; ihre Koordinaten werden auf dem Blech gemessen, wie diese Seite gesehen wird. Verwenden Sie `add_mounting_plane`, `set_mounting_plane`, `remove_mounting_plane` und `list_mounting_planes` sowie die Flächenschlüssel `plane1a`, `plane1b`, … überall, wo ein Befehl eine `face` annimmt; `mount_in_rack` nimmt `side` `rear` für die hinteren Schienen eines 19-Zoll-Racks an. Ein Host ohne das Merkmal kann ein Projekt mit Montageebenen nicht lesen.

Das Merkmal `internal_separation` ergänzt die Ebenenart `barrier` (eine Abdeckung aus Isolierstoff, die den Schrank wie eine `partition` unterteilt) und `Enclosure.separation`, die Form der inneren Unterteilung eines Schranks nach IEC 61439-2 (`Form1`, `Form2a`, `Form2b`, `Form3a`, `Form3b`, `Form4a`, `Form4b`; fehlt: nicht angegeben). Dazu dienen `set_enclosure` mit `separation` (`2b`, leer zum Entfernen) und `list_compartments`; die Prüfung `separation` meldet, was die Form nicht zulässt. Ein Host ohne das Merkmal kann ein Projekt mit Abdeckungen nicht lesen.


Das Merkmal `cached_impossible_routes` fügt `layout.routing.reuse_failed_searches` hinzu (Standard false), das auch der Befehl `routing_rules` bereitstellt. Ein Projekt kann unmögliche Ergebnisse der Vorabsuche nach Änderungen der Kanalfüllung ausdrücklich behalten, statt erschöpfende Suchen zu wiederholen. Gewöhnliche Projekte behalten das bisherige Wiederholungsverhalten. Erfolgreiche zwischengespeicherte Wege erfordern weiterhin Kapazitäts- und Abstandsprüfungen.

Das Merkmal `literal_part_quantities` fügt `PartRef.total` hinzu. Ein Wert true macht
`count` zur wörtlichen Menge für das ganze Betriebsmittel bzw. die ganze Leiste
(einschließlich einer expliziten Null), statt Klemmenartikel mit den Positionen der
Leiste zu multiplizieren. Der Standard false erhält die Zählung alter Art,
einschließlich des alten Standards, null als eins zu werten. Primäre automatische und
zusätzliche wörtliche Verweise können dieselbe Artikelnummer verwenden; ihre Mengen
addieren sich, sodass neu gezeichnete Klemmen weiterhin das primäre Material erhöhen,
ohne Reserven zu multiplizieren. Wörtliche reine Materialbetriebsmittel erscheinen auch
in `list_devices` und der Stückliste. Die gemeinsamen Befehle `add_device_part` und
`set_device_part_quantity` stellen sowohl Anzahl als auch Modus bereit; letzterer
verwendet einen 1-basierten Zuordnungsindex. Der Editor der Betriebsmittelartikel stellt
auch das Kennzeichen Gesamtmenge bereit. Wörtliche Verweise mit null tragen keine
Funktionskapazität, Stücke, Gewicht, Verlustleistung oder Materialmenge bei.

Jeder `PartRef` ist eine Zeile seines Geräts mit einer eigenen `id` (Roadmap 2.22), einer
`role` (`main`, `further` oder `accessory`; höchstens ein `main` je Gerät) und, bei Zubehör,
`accessory_of`, der ID der Zeile, zu der es gehört. Eine Zeile ohne ID erhält eine, wenn das
Projekt seine IDs abgleicht, mit ihrer Rolle aus den Artikeldaten. `list_devices` gibt `id`
und `role` jeder Zeile aus. `replace_device_part` gibt einer Zeile einen anderen Artikel und
behält ihre ID; `remove_device_part` entfernt eine Zeile mit ihrem Zubehör. Ein Projekt mit
Artikelreferenzen wird im neuesten Dateiformat geschrieben. Die `required_accessories` eines
Artikels (eine Teilmenge seiner `accessories`) kommen mit ihm: `select_part` fügt die, die
seiner Hauptzeile fehlen, als ihre Zubehörzeilen hinzu, außer die Einstellung
`project.skip_required_accessories` ist an, und gibt sie als `accessories` aus;
`add_accessories` fügt die hinzu, die einem Gerät noch fehlen; die Prüfung
`required_accessories` meldet einen Artikel ohne eines davon. `replace_part` und
`replace_device_part` fügen die des neuen Artikels ebenso hinzu.

Eine Funktion behält die Funktionsschablone, mit der sie gepaart wurde: `template` ihres
Symbols, die Nummer der Schablone unter den Schablonen der Artikel des Geräts (ab 1; 0 oder
fehlend heißt keine). Die Paarung nimmt sie vor den Anschlussbezeichnungen, und `select_part`
setzt sie an den Funktionen, die es paart. `open_templates` listet die Schablonen, die keine
Funktion füllt, jeweils mit ihrer `template`-Nummer; `unpaired_functions` listet die
Funktionen, die keine Schablone bereitstellt; `place_open_template` platziert eine Funktion aus
einer offenen Schablone (ohne `template` die erste) an `page`, `x` und `y`, mit den
Bezeichnungen der Schablone, und setzt ihr `template`. Ein Projekt mit einer solchen Funktion
wird im neuesten Dateiformat geschrieben.

`Enclosure.device_tag` bindet einen physischen Körper an seine primäre
Betriebsmittelzuordnung, wie das `tag` an einem strukturellen Element des
Schaltschrankaufbaus. Ihr primärer automatischer Artikel wird vom physischen Layout
gezählt, zusätzliche wörtliche Artikel werden getrennt gezählt. Das Ändern des
physischen Artikels über `set_enclosure`, `set_panel_item` oder den Profilaustausch
aktualisiert seine primäre Zuordnung und die Artikelbindungen der Funktionen und behält
dabei wörtliche Reserven. Die Befehle zum Hinzufügen/Setzen von Gehäusen stellen
`device_tag` bereit; Elementbearbeitungen stellen `part` bereit.

Das Merkmal `material_ownership` fügt Elementen des Schaltschrankaufbaus und Gehäusen
`owner_device` und `bom_excluded` hinzu, bereitgestellt von den Abfrage- und
Bearbeitungsbefehlen des Schaltschrankaufbaus. Die Eigentümerschaft hält das
Betriebsmittel fest, das einen Artikel verbucht, und ändert nie `mounted_on`. Ein
Ausschluss einer Platzierung unterdrückt nur ihren physischen Materialeintrag; die
bearbeitbaren Betriebsmitteleigenschaften `device.material_owner` und
`device.exclude_from_bom` behalten reine Materialbetriebsmittel und können alles einem
Betriebsmittel zugewiesene Material unterdrücken. Eigentümerverweise folgen dem
Umbenennen von Betriebsmitteln. Wiederverwendbare Schaltschrankmakros leeren externe
Eigentümerkennzeichen und behalten den expliziten Ausschluss der Platzierung. Abfragen
des Schaltschrankaufbaus geben `mounting_height` über dem expliziten Träger aus (null,
wenn unbekannt); erzeugte Abstandshalter von Schienen auf einem expliziten Träger
verwenden diese Höhe und erfordern
`layout.hardware`, statt die Dicke des Trägers als Abstandshalter zu behandeln.

Betriebsmittelbindungen des Schaltschranks nehmen auch an `list_devices` und der
Materialliste teil, wenn keine Schaltplanfunktion gezeichnet ist, unabhängig von
zusätzlichen Artikeln. Eine einzeln platzierte Klemme, die noch nicht im Schaltplan
dargestellt ist, trägt ihren primären Artikel einmal je Klemmenbezeichnung bei.
Wiederholte physische Ansichten und das neue Zeichnen derselben Klemme fügen kein
weiteres Stück hinzu. Die bestehende Platzierung ganzer Leisten behält ihre Erweiterung
um die Schaltplanklemmen.

Das Merkmal `portable_macro_materials` garantiert, dass das Einfügen portabler Makros
Eigenschaftswerte von Betriebsmitteln und getrennte automatische
und wörtliche Verweise auf denselben Artikel erhält, einschließlich null. Beim Erweitern
eines vorhandenen Betriebsmittels werden fehlende Verweismodi und Eigenschaften
aufgefüllt, während lokale Mengen und Eigenschaftswerte unverändert bleiben. Artikel,
die das Betriebsmittel nicht verwendet, werden
nur hinzugefügt, wenn es noch keine hat oder wenn eine Funktion des Clips sie wählt, sofern unten nicht ausdrücklich zugestimmt wird. Materialeigentümer innerhalb eines Clips
folgen der Seitenstruktur des Ziels und dem Umbenennen bei Kollisionen; externe
Eigentümer werden geleert. Eingehende Betriebsmittelkennzeichen werden reserviert, bevor
Ersatz vergeben wird, einschließlich vorhandener reiner Materialkennzeichen. Leitende
Hilfsansichten folgen ihrem Hauptkennzeichen. Platzhalter für
Betriebsmitteleigenschaften werden zusammen mit Makrokennzeichen und Artikelnummern
aufgelöst.

Das Merkmal `explicit_macro_part_additions` fügt die optionalen `Clip.device_part_additions` hinzu, eine Map von Betriebsmittelkennzeichen auf Arrays von Artikelnummern. Sie fordert ausdrücklich an, fehlende **wörtliche** Zubehörverweise hinzuzufügen, die in den passenden `devices[tag].parts` des Clips bereits vorhanden sind. Sie kann keinen nicht zugewiesenen Artikel und keinen automatischen Verweis hinzufügen, keinen vorhandenen Artikel ersetzen und keine lokale Menge überschreiben. Ohne diese Map behalten Einfügen und Makroeinfügung die obigen Regeln für vorhandene Betriebsmittel. Kennzeichen und Nummern unterstützen Makroparameter, Zielstruktur und Umbenennen bei Kollisionen. Dies ist eine Einfügeabsicht, keine Anweisung, die gewöhnlichen Standardwerte des Projekts für Kopieren/Einfügen zu ändern.

Das Merkmal `per_wire_junctions` fügt die optionalen `Wire.explicit_junctions` hinzu:
ausgelassen erbt `page.explicit_wire_junctions`, true erfordert gezeichnete
Verbindungsknotenkontakte, und false erlaubt implizite T-Kontakte. Implizite
Verbindungen von Leiter zu Leiterinnerem erfordern, dass beide Leiter sie erlauben;
explizite Verbindungsknoten und gespeicherte Endpunkte verbinden weiterhin. Anschlüsse
an der Anschlussseite verwenden die Regel des einzelnen Leiters. Ein expliziter Leiter
aktiviert außerdem gezeichnete physische Ziele in seinem elektrischen Netz.
Die gemeinsamen Befehle add_wire, connect, route und update_wire nehmen
`junction_policy: inherit|explicit|implicit` an. update_wire liefert diese Regel;
Seitenabfragen und portable Clips behalten das optionale native Feld. Der Editor bietet
dieselben Wahlmöglichkeiten in den Leitereigenschaften. Das Einfügen eines expliziten
Makros ändert nie die Seiteneinstellung oder andere Leiter. Das Zwischenspeichern der
Abtastung verfolgt Regeländerungen, und das Bereinigen von Leitern sowie das
Zusammenführen kollinearer Leiter erhalten unterschiedliche Regeln und Eigenschaften.

`apply_cable_part` (`cable`, `part`) wendet einen Artikel des Projekts oder des
eingebauten Katalogs auf ein vorhandenes Kabel an. Es verwendet dieselbe Operation wie
der Editor, einschließlich Typ, gelieferter Adernamen und Querschnitt, und
`Outer diameter` aus den technischen Daten in Millimetern. Fehlende oder ungültige
Durchmesser setzen die Überschreibung auf null zurück, sodass die Verlegung ihre
Schätzung verwendet. Es liefert die konfigurierten Kabelfelder und `diameter_mm` (null
bedeutet geschätzt) und weist unbekannte Kabel- oder Artikelnamen zurück, ohne den
Zustand zu ändern.

`list_cable_parts` nimmt keine Parameter und liefert die verfügbaren Kabelartikel aus
den Projektartikeln und dem eingebauten Katalog, nach Nummer sortiert und ohne
Duplikate. Projektdefinitionen haben Vorrang, einschließlich einer lokalen Änderung der
Produktgruppe. Zeilen enthalten Nummer, Typ, Beschreibung, Hersteller, gelieferte Adern
und Querschnitt sowie einen positiven angegebenen `diameter_mm` oder null. Der Editor
verwendet denselben Vorrang mit seiner konfigurierten Artikeldatenbank.

Das Merkmal `portable_cables` trägt Kabelbestände und ihre referenzierten lokalen
Artikel in `Clip.cables`. Kopieren/Einfügen und Makroeinfügung vergeben frische
Kabel-IDs und kollisionsfreie Kennzeichen in der Zielstruktur und ordnen
Markierungssymbole, Leiter, Verbindungsdefinitionen und Kabeldefinitionslinien
einheitlich neu zu. Aderzuordnungen werden nur für Kabel behalten, die dem Clip
gehören. Clips alter Art ohne Kabeldefinitionen leeren weiterhin Leiter-/Aderverweise.
Kabeltextfelder unterstützen auch native Makroplatzhalter. Dieses Verhalten teilen sich
alle Frontends.

Ein expliziter Verweis auf einen Funktionsartikel kann den passenden Kabelartikel
auflösen, wenn dasselbe Kennzeichen auch einen gewöhnlichen Materialdatensatz eines
Betriebsmittels hat. Der gewählte Artikel muss zu einer tatsächlichen Zuordnung passen;
unbekannte Verweise bleiben ungültig. Kabelmaterial bleibt im Kabelbestand, statt in der
gewöhnlichen Stückliste der Betriebsmittel doppelt geführt zu werden.

Ergebnisse physischer Verbindungen können dasselbe Endpunktpaar mehr als einmal
enthalten, wenn getrennte Kabeladern unterschiedliche einfache gezeichnete Wege haben.
Jede Verbindung behält ihre eigenen Leiter-IDs und Kabel-/Adereigenschaften für Berichte
und Verlegung. Ein loser Stich wird nicht als zusätzliche vollständige Verbindung
behandelt. Die bestehenden Verbindungsbefehle und die Berichts-Registry stellen dieses
Verhalten in jedem Frontend bereit.

Der gemeinsame Befehl `apply_cable_part` aktualisiert explizite Verweise platzierter
Funktionen, die nur zum vorherigen Kabelartikel gehörten. Verweise auf einen
gewöhnlichen Betriebsmittelartikel unter demselben Kennzeichen sowie ungültige oder
nicht zugehörige explizite Verweise bleiben erhalten. Der Kabeleditor verwendet dieselbe
Kernoperation für Verweise bei der Katalogauswahl und bei direkten Bearbeitungen der
Artikelnummer. Länge und Leiterzuordnungen bleiben beim Anwenden von Katalogkabeldaten
erhalten.

Das Host-Merkmal `macro_definition_parameters` erweitert native Makroplatzhalter auf
Buchstaben portabler Symboldefinitionen, Standardbeschriftungen, Standardfunktionstexte
und Standardeigenschaften, Anschlussbeschriftungen, Textprimitive und wörtliche Zeilen von
Attributblöcken. Symbolschlüssel, Eigenschaftsschlüssel, kodierte Bilder und rohe
Quellmetadaten behalten ihre Identität. Die Auflösung arbeitet vor der Installation auf
einer Kopie des Clips und wird von Desktop, CLI und MCP geteilt. Importer, die
Parameter von Quellvorlagen umwandeln, sollten dieses Merkmal verlangen, damit ältere
Hosts keine statische Grafik hinterlassen, die nicht zu den aufgelösten Instanzen passt.

`insert_macro` nimmt optionale `values` an, ein Objekt, das Platzhalternamen auf
Zeichenketten abbildet. Es löst Instanzfelder und Felder portabler Definitionen vor dem
Einfügen zusammen auf; unbekannte Platzhalter bleiben wörtlich. Ungültige Werte, die
keine Zeichenketten sind, schlagen vor jeder Bearbeitung fehl. Wird der Parameter
ausgelassen, bleibt bestehender nicht aufgelöster Vorlagentext erhalten. Diese Option
ist über die gemeinsame Registry in jedem Frontend verfügbar.

`macro` kann auch eine Makrobibliothek sein (der JSON-Export des Editors): `name` wählt
das Makro, das entfallen kann, wenn die Bibliothek nur eines enthält, und `variant` eine
seiner Varianten (Standard die erste). Ein Fenstermakro wird bei `x` / `y` eingefügt und
als Makrokasten festgehalten (`macro_box` der Antwort), wie beim Platzieren im Editor;
ein Seitenmakro wird als neue Seite nach `page` eingefügt (`page` der Antwort).
`make_macro` gibt das Makro aus Elementen einer Seite (`ids`) oder der ganzen Seite mit
den Symboldefinitionen, Betriebsmitteln, Kabeln und Artikeln zurück, die es verwendet,
ohne das Projekt zu ändern.

Das Host-Merkmal `parallel_cable_cores` bestätigt, dass Verbraucher physischer
Verbindungen getrennte gestaltete parallele Aderwege behalten. Importer müssen den
laufenden Host ebenso prüfen wie eine getrennte Prüf-CLI, bevor sie Stromkreise mit
zugewiesenen Kabeladern annehmen; ein neuerer Prüfer kann die Berichts-Engine eines
älteren Editors nicht aktualisieren.

Das Merkmal `page_property_blocks` löst Projekt-/Seiteneigenschaften in
Attributblöcken von Symbolen über ihren platzierten Zeichnungskontext auf. Andere Felder
behalten die Funktionsauswahl, einschließlich des gewählten Artikels. Das
schreibgeschützte `page.local_name` liefert die Seitennummer ohne ihr Abschnittspräfix;
`page.section_pages` zählt die Seiten im selben Abschnitt (Seiten der obersten Ebene
bilden Abschnitt null). Beide aktualisieren sich nach Bearbeitungen.

Das Merkmal `page_template_values` behält die Map `values` einer Seitenvorlage beim
Speichern, Austauschen und Einfügen. Leere Maps alter Art bleiben kompatibel. Der
gemeinsame Befehl list_page_templates liefert diese Standardwerte, und jedes Frontend
wendet sie über dieselbe Einfügeoperation an. Importer sollten beide Merkmale prüfen,
bevor sie wiederverwendbare Quellrahmen mit bearbeitbaren Kontextfeldern liefern.

Das Merkmal `page_frame_fields` fügt die berechneten Eigenschaften
`page.section_last_number`, `page.previous_local_name` und `page.next_local_name` hinzu.
Die letzte Nummer verwendet die natürliche Sortierung; benachbarte Seiten folgen der
bearbeitbaren Reihenfolge ihres Abschnitts, mit leeren Werten an beiden Enden. Für die
Blätter 11 bis 23 ist die Seitenzahl 13, während die letzte Nummer 23 ist. Einfügungen,
Löschungen und Neunummerierung aktualisieren diese Felder. `page.function_designation`
und `page.location_designation` enthalten die Aspektzeichen `=` und `+`, einschließlich
bloßer Zeichen für einen nicht konfigurierten Aspekt.
Diese schreibgeschützten Eigenschaften sind über die gemeinsame Eigenschafts-Registry,
Attributblöcke von Symbolen, Freitext-Platzhalter und Schriftfeldformulare verfügbar.


Das Host-Merkmal `function_cable_references` stellt die bearbeitbare Eigenschaft
`function.cable` der Klasse Funktion bereit, die das volle Kabelkennzeichen für eine
platzierte Markierung enthält. Das Umbenennen des Kabels über die Kabeltabelle oder den
Editor aktualisiert diese Verweise, passende Markierungskennzeichen, Leiterzuordnungen,
Anschlusspunkte und Definitionslinien, einschließlich inaktiver Modelloptionen.
Gewöhnliche Betriebsmittelsymbole mit demselben Kennzeichen bleiben getrennt. Das
Löschen des Bestandseintrags leert seine explizite Markierungszuordnung und seine
Aderzuordnungen, entfernt seine eigenen Weg- und Zubehördefinitionen und behält
gewöhnliche Endpunktstellen von Betriebsmitteln. Portabler Makro-/Zwischenablageinhalt trägt das referenzierte Kabel
und bildet die Zuordnung auf das frisch eingefügte Kabelkennzeichen ab. Verwenden Sie
`set_properties` auf `function:<symbol id>`, um die Zuordnung zu bearbeiten; bestehende
Registry-Operationen gelten gleichermaßen für Desktop, CLI und MCP.


Zellen mit Kabelkennzeichen (`table_set`, Tabelle `cables`, Spalte `Cable`) und die
Kabelverwaltung verwenden dieselbe atomare Operation `ops::rename_project_cable`. Sie
kürzt das eingegebene Kennzeichen, prüft seine Bezeichnung, lehnt Duplikate und
Änderungen an freigegebenen Zeichnungen ab und aktualisiert Verweise erst nach der
Prüfung. Die Kabelverwaltung hält Entwurfstext außerhalb des Projekts bis zur
Eingabetaste oder zum Verlust des Fokus; Esc verwirft den Entwurf.

Eine Funktion mit einem expliziten Verweis `function.cable` löst ihren gewählten und
zugewiesenen primären Artikel über diesen Eintrag des Kabelbestands auf. Ein geänderter,
geleerter oder fehlender Kabelartikel wird sofort wiedergegeben, einschließlich direkter
Bearbeitungen von Kabeleigenschaften und Tabellen. Zwischengespeicherte Artikelauswahlen
von Funktionen verdecken diese Zuordnung nicht. Die gewöhnliche Artikelauswahl von
Funktionen behält ihre bestehenden Regeln für explizite Verweise.


Das Merkmal `cable_property_blocks` löst Zeilen der Klasse Kabel in Attributblöcken von
Symbolen gegen den expliziten Verweis `function.cable` des Symbols auf. Ein fehlendes
explizites Ziel bleibt unaufgelöst; Symbole ohne diesen Verweis behalten den
Kabelkontext alter Art über dasselbe Kennzeichen. Dieser Kontext gilt auch für
platzierte Kabeleigenschaften und wird von Zeichenfläche und Exporten geteilt. Der
Symboleditor bietet Eigenschaften der Klasse Kabel an. Platzierte Eigenschaften der
Klasse Artikel lösen den gewählten Katalogartikel der Funktion auf, einschließlich des
aktuell verknüpften Kabelartikels und nicht primärer Betriebsmittelzuordnungen.

Hosts, die `placed_wire_labels` bekannt geben, behalten `Wire.labels`, auch wenn
`hide_labels` automatische Beschriftungen unterdrückt. Jedes Layout enthält `kind`
(`Core`, `Cable`, `Number`, `Color` oder `CrossSection`), den Befestigungsanteil `along` (0..1 von a
nach b), `offset` in Zeichnungs-mm, `size`, `anchor`, `angle` und optionale RGB-`color`.
Der Text kommt vom aktuell besitzenden Leiter; `Color` und `CrossSection` zeigen den
resultierenden Wert, `resulting_color` und `resulting_cross_section` von `get_page`:
den des Leiters selbst, sonst einen an einem anderen Leiter seines Zugs gesetzten, sonst
bei einer Kabelader den aus Kabel und Aderbezeichnung, sonst den des Potentials, sonst
die Leitervorgaben (PE nimmt nie die Vorgabefarbe, und ein definiertes Potential ohne
Farbe fällt nicht auf die Vorgaben zurück). Hosts, die `wire_cross_section_labels`
bekannt geben, kennen die Art `CrossSection` und zeichnen diese resultierenden Werte;
Hosts ohne diese Funktion können ein Projekt mit dieser Art nicht laden. Eine sonst
unbekannte Art wird als `Unknown` geladen und zeichnet nichts. `update_wire` nimmt
`labels: {"items": [...]}` an, um die Layouts zu ersetzen, oder ein leeres Array items,
um sie zu entfernen. Ungültige Layouts weisen den ganzen Befehl zurück. Beschriftungen
folgen ihrem Leiter beim Bearbeiten und werden einmal neu verteilt, wenn die Verlegung
neue Abschnitte erzeugt.

Nicht angehängte Adermarkierungen können unabhängigen bearbeitbaren Text in den
indizierten Eigenschaften `function.cable_core[1]` bis `[64]` behalten. Importer sollten
platzierte Leiterbeschriftungen für Markierungen verwenden, die auf einen tatsächlichen
physischen Leiter verweisen, sodass Bearbeitungen der Leiterader den gezeigten Text
automatisch ändern.

`rename_symbol_device` nimmt die `id` eines platzierten Symbols und `new_tag` an. Ein
expliziter Verweis `function.cable`, der zu seinem gezeigten Kennzeichen passt, wählt
den Kabelbestand; gewöhnliche Betriebsmittel mit geteiltem Kennzeichen bleiben
unabhängig. Fehlende Kabelziele, doppelte Kabelkennzeichen und Verweise auf freigegebene
Zeichnungen weisen die Operation zurück. Das Umbenennen der gewählten Funktion im Editor
verwendet dieselbe Operation. `rename_device` folgt dem Kabelbestand, wenn keine
gewöhnliche Betriebsmittelidentität dieses Kennzeichen teilt. Verweise auf
Materialeigentümer folgen Kabelbearbeitungen nur, solange das alte Kennzeichen keine
gewöhnliche Betriebsmittelidentität hat.
Das Umbenennen eines Betriebsmittels oder Kabels kann ein unverändertes importiertes
Präfix mit Leerzeichen behalten; der neue endgültige Betriebsmittelname folgt weiterhin
den normalen Prüfregeln für Kennzeichen.

Eine Änderung des Kennzeichens hat zwei Bereiche (Issue #1132). `update_symbol` mit
`tag` ändert das Betriebsmittel nur dieser Funktion: sie verlässt ihr Betriebsmittel
und tritt dem Betriebsmittel des neuen Kennzeichens bei, das bei Bedarf angelegt wird,
mit dem, was an ihr gesetzt ist (Eigenschaften, Anschlüsse, weitere Platzierungen und,
als Hauptfunktion, die Artikel des Betriebsmittels und sein Platz im Aufbau). Ein
Betriebsmittel ohne Funktionen wird im selben Rückgängig-Schritt gelöscht; ein
Betriebsmittel, dessen einzige Funktion zu einem freien Kennzeichen wechselt, wird
umbenannt und behält seine ID. Der Beitritt zu einem vorhandenen Betriebsmittel ist ein
Rückgängig-Schritt, und die Prüfungen melden, was nicht passt (zwei Hauptfunktionen,
Hilfsfunktionen ohne Hauptfunktion). `rename_device` und `rename_symbol_device` benennen
das Betriebsmittel um: jede Funktion, jeder Artikel, jeder Platz im Aufbau und jedes
Kabelende folgt ihm.

`delete_device` nimmt das Kennzeichen `tag` eines Betriebsmittels an und löscht es aus
dem ganzen Projekt: seine Funktionen auf allen Seiten, seine Plätze im Aufbau und seine
Betriebsmitteldaten. Seiten, die nicht bearbeitet werden können, behalten ihre Funktionen
(`kept`). Vollständig löschen im Editor (Ctrl+Delete) verwendet dieselbe Operation; eine
dort gewählte Klemme wird allein gelöscht.

### Explizite Ausrichtung im Schaltschrank

Hosts, die `explicit_panel_rotations` bekannt geben, erhalten optionale numerische Werte
`PanelItem.rotation` von 0, 90, 180 und 270 (im Uhrzeigersinn in der Ebene der Fläche).
Negative Vielfache von 90 werden angenommen und normalisiert. Fehlende Werte erhalten
die Ableitung aus den Abmessungen alter Art; eine explizite Null unterdrückt diese
Ableitung. Die gespeicherten `x`, `y`, `w`, `h` bleiben die bereits ausgerichtete
Grundfläche. Importer dürfen diese Abmessungen nicht ein zweites Mal drehen. Grafik,
3D-Netze, Positionen und Austrittsrichtungen von Anschlusspunkten, Montagezubehör und
exakte Bohrbilder folgen dem Winkel.

`set_panel_item(rotation: ...)` ändert die Ausrichtung, ohne die Grundfläche zu
verschieben oder in der Größe zu ändern. `infer_rotation: true` leert den expliziten
Winkel; beides anzugeben ist ein Fehler. Elementabfragen liefern `rotation` und
`effective_rotation`.
`arrange_panel_items(action: "rotate")` dreht gewählte Elemente um 90 Grad um ihre
Mittelpunkte und tauscht Breite und Höhe, passend zur Aktion Drehen des Editors.

Optionale boolesche Parameter im Editor bieten Plugin-Standard verwenden, Aktiviert und
Deaktiviert an. Das erste lässt das Argument aus, sodass externe Plugins ihre
dokumentierten Standardwerte behalten; ein explizites false bleibt in jedem Frontend von
der Auslassung verschieden.

### Revisionen von Symboldefinitionen

`merge_symbol_definitions` nimmt `definitions: {"items": [<UserSymbol>, ...]}` an.
Der vollständige Stapel wird vor jeder Änderung deserialisiert und geprüft. Es liefert
`keys`, einen aufgelösten Schlüssel je Eingabe in Quellreihenfolge, und `added`, die
Anzahl neuer Definitionen. Identische typisierte Definitionen verwenden ihren
vorhandenen Schlüssel wieder. Konflikte versuchen `<original>_import_1`, `_import_2`
und so weiter und verwenden eine gleiche vorhandene Revision wieder. Vorhandene
Definitionen und Seiteninstanzen bleiben unverändert. Zwei Eingaben mit demselben
ursprünglichen Schlüssel können verschiedene Revisionsschlüssel liefern, daher sollten
Importer Verweise innerhalb jedes eingehenden Clips abbilden, statt eine globale Map der
ursprünglichen Schlüssel aufzubauen.

Editor, CLI, MCP und externe Plugins verwenden alle denselben registrierten Befehl.
Die native Typisierung normalisiert Standardfelder und numerische Genauigkeit vor dem
Vergleich; Importer sollten diese Operation verwenden, statt rohe gespeicherte
JSON-Objekte zu vergleichen. Dies ist dieselbe Kernoperation, die beim Einfügen
portabler Makrodefinitionen verwendet wird.

### Selbst gestaltete Plotrahmen

Hosts, die `plot_frame_artwork` bekannt geben, nehmen `forms.frames[].artwork` an, ein
Array von Symbol-Zeichnungsprimitiven in Papiermillimetern. Nicht leere Grafik ersetzt
den erzeugten Rand und das erzeugte Schriftfeld; `visible` steuert die gesamte
Rahmenzeichnung. Eigenschaftsblöcke lösen aktuelle Projekt- und Seiteneigenschaften für
jede Seite auf, die ihn verwendet. Die Grafik gehört zum wiederverwendbaren Rahmen und
ist kein auswählbarer Schaltungsinhalt. Primitive mit einer `color` (Pfade, Kreise, Texte, Eigenschaftsblöcke: ein farbiges Logo) behalten sie; die anderen werden in der Rahmenfarbe gezeichnet.
Der gemeinsame Befehl `set_frame` nimmt optionales JSON `artwork: {"items": [...]}` an; ein leeres Array items
stellt den erzeugten Rahmen wieder her. `list_frames` enthält die Grafik. Zeichenfläche,
Rahmenvorschau und Exporte verwenden denselben Renderer. Ältere Projektdateien behalten
erzeugte Rahmen.
Texte der Grafik füllen die Platzhalter der Schriftfelder und `{frame.column}` /
`{frame.row}` (Spalte und Zeile am Text). Hosts, die `plot_frame_numbering` bekannt geben,
nehmen `forms.frames[].column_numbering` an: `"page"`
(weggelassen), `"project"` oder `{"structure": "Function"}` (ein Aspekt: Die Spalten zählen
über die Seiten mit denselben Kennzeichen dieses Aspekts und der Aspekte darüber weiter);
`set_frame` und `list_frames` nehmen und geben es als `page`, `project` oder den Schlüssel
eines Aspekts (`function`, `location` …). Das Feld ist optional; `API_VERSION` bleibt
unverändert.

### Schriftfeldbilder und Textstile

Hosts, die `title_block_images` bekannt geben, nehmen Elemente `Image` in Schriftfeldern
(`forms.title_blocks[].items`) und in gezeichneten Auswertungsformularen
(`layout.header`, `layout.row`) an:
`{"type": "Image", "a": {…}, "b": {…}, "picture": {"file": {"name", "data"}, "px": [w, h]}}`
mit einem base64-kodierten PNG oder JPEG, das unter Beibehaltung seines
Seitenverhältnisses in das Rechteck `a`..`b` eingepasst wird. Ohne `picture` zeigt das
Element `info.logo` (gleiche Form wie `picture`), das Projektlogo, das auch das
Deckblatt zeigt: über dem Projektnamen oder eingepasst in `info.cover_logo` (`x`, `y`,
`width`, `height` in mm von der oberen linken Ecke der Zeichenfläche; Befehl
`set_cover_logo`). Elemente `Text` nehmen optional `bold`, `italic`, `angle` (Grad,
gegen den Uhrzeigersinn) und `width_factor` an (0,1 … 10, weggelassen: 1). Die Platzhalter `{page.previous}`, `{page.next}` und
`{rev.N.name|date|author|description}` (N-letzte freigegebene Revision) werden wie die
anderen gefüllt. Die gemeinsamen Befehle `list_title_blocks`, `set_title_block`
(Elemente als `items: {"items": [...]}`), `rename_title_block` (die Seiten, Seitenvorlagen, Plotrahmen und Seitentypen, die
das Schriftfeld gewählt haben, folgen), `delete_title_block` (sie erhalten den
Standard), `set_default_title_block`, `title_block_from_dxf` (gelesen aus dem `content` einer
DXF-Zeichnung) und `set_page` (`title_block`) bearbeiten sie; die Kommandozeile fügt
`add_title_block_image` und `set_project_info` (`logo`) für Bilddateien und
`title_block_from_file` für ein aus einer DXF- oder DWG-Datei gelesenes Schriftfeld
hinzu.

### Formularbedingungen, Stile, QR-Codes und Stempel

Hosts, die `form_customization` bekannt geben, nehmen diese weiteren Felder von
`forms` an (alle optional, ältere Dateien und Plugins lassen sie aus):

- Jedes Element eines Schriftfelds oder gezeichneten Formulars nimmt
  `show: {"filled": "…", "page_types": [...]}` an: Es wird nur gezeichnet, wenn `filled`
  (mit Platzhaltern) nicht leer ist, und nur auf Seiten der angegebenen Typen
  (`schematic`, `cover`, `report`, `mounting`, `drilling`, `overview`, `graphic`, `document`).
  `Line`, `Rect` und `Text` nehmen `color: [r, g, b]` an, `Line` und `Rect` `dashed`.
  `{"type": "Qr", "a": {…}, "size": mm, "text": "…"}` zeichnet einen QR-Code
  (Byte-Modus, Stufe M) des gefüllten Texts.
- `forms.page_type_title_blocks` ordnet Seitentypen Schriftfeldnamen zu, und
  `forms.frames[].title_block` nennt das Schriftfeld eines Plotrahmens. Eine Seite
  verwendet ihr eigenes Schriftfeld, sonst das ihres Typs, ihres Rahmens, den
  Projektstandard, Standard.
  `forms.frames[].title_height` ist die Höhe, die der Rahmen für sein Schriftfeld
  freihält, in mm bei 400 mm Rahmenbreite (fehlt oder 0: 32 mm), z. B. 16 für ein
  einzeiliges Schriftfeld.
  `forms.frames[].margin_y` ist der Abstand des Rahmens vom oberen und unteren
  Papierrand (fehlt: `margin`, dann der Abstand auf allen Seiten); `right_strip` und
  `bottom_strip` wiederholen die Zeilenbeschriftung rechts der Zeichenfläche und die
  Spaltenbeschriftung darunter (fehlt: false). `set_frame` speichert für null oder den
  Wert von `margin` kein `margin_y`, und `list_frames` gibt für einen Rahmen ohne es null an.
- `forms.stamp` (`draft`, `review`, `approved`, `released`, `size`, `angle`, `color`)
  ist ein Text, der je nach Zustand des Revisionsablaufs quer über jede Seite gezeichnet
  wird; die Platzhalter `{rev.status}`, `{rev.approved_by}`, `{rev.approved_date}` und
  `{rev.N.approved_by|approved_date}` geben den Zustand an und wer eine Revision
  freigegeben hat.
- Auswertungsformulare nehmen `totals` (unter der letzten Zeile summierte Spalten),
  `hide_sums` (lässt die Summen weg, die die Auswertung selbst bildet, die Preise der
  Stückliste je Währung; sonst nimmt ein Formular sie anstelle der eigenen Summenzeilen
  der Auswertung in seine Summenzeile auf), `shade_rows` und `align` (`{column: "Left" | "Center" | "Right"}`) an; eingefrorene
  Berichtsseiten behalten sie in `totals`, `shade_rows` und `align` ihrer Tabelle.

Befehle: `set_stamp`, `set_default_title_block` (`page_type`), `set_frame`
(`title_block`, `title_height`, `margin_y`, `right_strip`, `bottom_strip`); `set_title_block` nimmt die neuen Elementfelder an. Die
Formularbibliothek (Datei und die Bibliothek `forms` des Artikelservers, `GET` /
`PUT /api/v1/libraries/forms`) trägt auch `frames`; die Kommandozeile lädt und
veröffentlicht sie mit `parts_company_forms` (mit `publish`).

### Live-Felder für Funktionsverweise

Hosts, die `function_cross_references` bekannt geben, lösen die schreibgeschützte
Eigenschaft `function.cross_references` aus dem aktuellen nativen Index der
Betriebsmittel und Unterbrechungspunkte und den Verweiseinstellungen auf. Zeilen von
Eigenschaftsblöcken behalten die gestaltete Platzierung und den Fluss, während ihr Text
umbenannten Seiten, Abschnitten und geänderten Betriebsmittelzielen folgt.
Ihre Links auf die Zielseite je Zeile überstehen den PDF-Export; Text auf der
Zeichenfläche und im SVG verwendet denselben Resolver. Ein explizites Feld ersetzt
den automatischen Verweistext; gewöhnliche Symbole behalten automatische Anmerkungen.
Bibliotheks-/Geistervorschauen ohne Projektkontext lassen die Verweiszeile leer.

Der gemeinsame Befehl `list_cross_references` liefert für jede Funktion `id`, `page`,
`tag`, mehrzeiligen `text` und `references` (`text`, Zielseite `page`, null für fehlende
Ziele, und `id`, das Symbol, zu dem er führt, null bei einem verknüpften Fluidgerät). Eine
mehrfach gezeichnete Funktion listet ihre weiteren Platzierungen nach den anderen Funktionen,
nach Darstellungsart (je eine mit `first_only`); eine Platzierung verweist auf ihre Funktion. Die optionalen Filter `id` und `page` verwenden native Symbol-IDs und
Seitennamen. Die Eigenschaft ist auch über `get_properties` und Eigenschaftsauswahlen
verfügbar; `set_properties` weist Versuche zurück, ihren berechneten Wert einzufrieren.

### Eigenschaftspfade und Abfragen

Ein Eigenschaftspfad benennt eine Eigenschaft eines Objekts: `device.rated_power` (vollständiger Name), `rated_power` (Kurzname innerhalb der Objektart), `device.supplementary[2]` (Index) oder `device.part.manufacturer` (Sprünge `.part.` und `.device.` zum zugehörigen Artikel oder Gerät). Eine fehlende Beziehung hat keinen Wert; ein Name, den keine Eigenschaft hat, ist ein Fehler.

`query_property` liefert die Objekte einer `kind` (Vorgabe: der erste Name des `path`), deren Eigenschaft einen Wert hat oder `compare` erfüllt: ein Operator (`=`, `!=`, `<`, `<=`, `>`, `>=`, `~` für enthält) und ein Wert, der im Typ der Eigenschaft gelesen wird. Eine Größe nimmt eine Einheit ihrer Gruppe (`> 5 kW`; ohne Einheit die SI-Basiseinheit) und wird in SI verglichen; eine Einheit einer anderen Gruppe ist ein Fehler.

```json
{"path": "device.drive_power", "compare": "> 5 kW", "kind": "device"}
```

Jedes Ergebnis hat `object` (wie `get_properties` es liest), `title` und `value`. `define_property` nimmt auch `id` (diese Eigenschaft ändern), `kinds` (Objektklassen durch Kommas getrennt), `unit_group` (z. B. `power`), `bounds` (`min..max`) und `pattern` sowie den Typ `quantity`; `list_property_definitions` zeigt `id`, `kinds` und `unit_group`; `rename_property` gibt einer Benutzereigenschaft einen neuen Schlüssel und behält `id`, Werte und Platzierungen. IDs von Eigenschaften werden als `"client.counter"` geschrieben (Format 2026.12.21): `list_property_definitions` zeigt auch `id_text`, die ID in dieser Form (`"0.65536"`), und `rename_property` nimmt sie als `property`; `id` bleibt die ganze Zahl der ID (eine eigene Eigenschaft des Clients `c` mit der Nummer `(c + 1) × 65536 + k` hat jetzt die von `"c.(65536 + k)"`, für Client 0 dieselbe Zahl). Die Erweiterungen sind abwärtskompatibel; `API_VERSION` bleibt gleich. Später ergänzt: `define_property` nimmt `overrides` (die Ebenen, auf denen ein Wert gesetzt werden darf, durch Kommas getrennt: `project`, `function`, `object`; standardmäßig alle, `library` für keine), `set_properties` und `define_function` weisen einen Wert auf einer nicht erlaubten Ebene zurück, `set_project_defaults` setzt Werte für das ganze Projekt (die Ebene zwischen Teil und Vorgabe der Definition; `get_properties` zeigt `origin` `project` und `overridden`), und `reset_property` entfernt den Wert eines Objekts, sodass wieder der geerbte angezeigt wird. Ein Wert auf einer Ebene, die die Definition nicht mehr erlaubt, bleibt im Projekt, gilt aber nicht mehr, bis die Ebene wieder erlaubt ist; `get_properties` zeigt die erlaubten Ebenen `levels` und den geerbten Wert `inherited` (der ohne den eigenen Wert des Objekts angezeigt würde) jeder Eigenschaft, sowie mit `unapplied` den eigenen Wert des Objekts, der auf einer Ebene gespeichert ist, die die Definition nicht mehr erlaubt (`reset_property` entfernt ihn). Blockeigenschaften: `define_property` nimmt `format` (den Text eines Formats, das den Wert berechnet, in der Formatsprache; eine neue Definition ohne `format` behält das Format, ein leerer Text entfernt es), `list_property_definitions` zeigt es, `get_properties` zeigt `error`, wo ein Format fehlschlägt (der Wert ist dann `#ERR`), und der Befehl `eval_format` (`object`, `text`) liefert den Wert als `text`, seinen `type`, die benötigten `steps`, die gelesenen Eigenschaften `reads` und die `errors`. Der Befehl `check_format` (`text`, `class` der Eigenschaft, standardmäßig `device`) prüft den Text eines Formats, ohne es auszuwerten: `ok`, die `errors` (ein Syntaxfehler mit seiner Stelle, ein Name, den keine Eigenschaft hat), die gelesenen Eigenschaften `reads` und seine `cost`, die geschätzten Schritte (der aufwendigste Weg durch das übersetzte Format, ein Pfad durch eine Menge zählt mit der Größe, die die Menge im Projekt haben kann); `expensive` sagt, dass die Kosten über dem `limit` von 2000 Schritten liegen, was die Prüfung `expensive_formats` für die Formate der Eigenschaftsdefinitionen meldet. Jedes Format läuft übersetzt, und sein Programm wird nach dem gebundenen Text aufbewahrt. Ein Wert auf einer Überschreibungsebene, die die Definition erlaubt, gilt vor dem Format; ohne eine solche (`overrides` `library`) lehnt `set_properties` ihn ab. Formate, die einander lesen, teilen ein Budget von 10000 Schritten und schachteln höchstens 16 tief; ein Zyklus gibt jeder Eigenschaft darin einen Fehler. Reguläre Ausdrücke und Ersetzungstabellen: Formate haben `regex_match`, `regex_find`, `regex_find_all`, `regex_replace`, `regex_split` und `regex_captures` (auch Muster mit Rückverweisen und Look-arounds; ein Muster, das über die verbleibenden Schritte hinaus zurückläuft, gibt den Fehler eines Formats über seinem Budget) und `replace(value, table)`. Die Befehle `define_replacement_table` (`name`, `entries` als Objekt aus Werten und den Texten, die sie ersetzen, `level` `project` oder `global`, `fallback`) und `remove_replacement_table` (`name`, `level`) verwalten die Tabellen: die globalen werden mit der Eigenschaftsbibliothek exportiert und importiert, die des Projekts nicht. Eine Tabelle, die ein Format nennt, lässt sich nicht entfernen, solange sie die letzte ihres Namens ist, und `check_format` meldet ein Format, das eine Tabelle nennt, die keine Ebene hat. Die Ergänzungen sind abwärtskompatibel. Formaterweiterungen: Die Adressfunktionen `address_byte`, `address_bit`, `address_add(a, bits[, startbit, bitsize])`, `address_byte_add`, `address_word_add` und `address_next_even_byte` arbeiten mit SPS-Adressen der Form `byte.bit` (`2.3`, auch nach einem Operanden wie `I0.6` oder `%IX1.7`, den das Ergebnis behält; eine Zahl nur, wenn sie ganz ist; das Ergebnis ist eine Adresse als Text), `error(text)` beendet ein Format mit einem Fehlerwert (`#ERR`, der Text als Fehler der Eigenschaft: ihr Tooltip im Eigenschaftenfenster und `error` in `get_properties`; `on_error` fängt ihn ab), und der Befehl `freeze_property` (`object`, `keys`) schreibt den Wert, den das Format einer Eigenschaft berechnet, in einem Rückgängig-Schritt als eigenen Wert des Objekts, wo die Definition einen eigenen Wert an einem Objekt erlaubt und kein Wert des Objekts oder des Projekts Vorrang vor dem Format hat (`reset_property` lässt das Format wieder gelten). Die Ergänzungen sind abwärtskompatibel. `define_function` nimmt `through`, die Paare von Anschlusspunkten, durch die der Strom fließt (`1:2 3:4 5:6 N:N'`, getrennt durch Leerzeichen, Kommas oder Semikolons; ein Paar, das nicht aus zwei durch genau einen `:` verbundenen Bezeichnungen besteht, wird abgelehnt), und die Funktionsdefinitionen, die `list_function_definitions` auflistet und `define_function` zurückgibt, zeigen es; ein leerer Wert gibt keine an. Ein Paar, das einen Anschlusspunkt nennt, den die Bezeichnungen der Definition, sonst ihr Symbol, nicht haben, wird abgelehnt (ein Anschlusspunkt ohne Bezeichnung lässt sich nicht nennen: Die Definition braucht dann eigene Bezeichnungen), ebenso ein Paar aus einem Punkt, ein Punkt in zwei Paaren und Paare einer Definition, deren Funktionsvorlage kein Messgerät und keine generische Funktion ist (Paare, die sie schon hat, bleiben ungenutzt, bis ihre Vorlage den Strom wieder durchlässt). Ohne `through` behält eine Definition die Paare ihrer Grundlage, auch Paare, die nicht mehr passen; ein Aufruf, der `symbol` oder `pins` setzt, verwirft diese (gibt keine an) und lehnt in `through` angegebene Paare ab, die nicht passen; Paare, die die eingebauten des Symbols der Grundlage sind, folgen einem neuen Symbol mit eigenen eingebauten Paaren oder neuen Anschlusspunkten. `through_inherited` ist `true` für eine Zähler- oder generische Definition ohne eigene Paare (eine eingebaute außer den Energiezählern `fn.energy_meter` und `fn.energy_meter_ct`, die eigene Paare haben, eine Kopie davon oder eine, die gespeichert wurde, bevor sie Paare angab; sie erbt weiter, wenn sich ihr Symbol oder ihre Anschlusspunkte ändern): Sie übernimmt die der eingebauten Definition des Symbols, auf dem sie platziert ist, die die Anschlusspunkte nach den Beschriftungen dieses Symbols benennen, welche Bezeichnungen die Definition auch hat, und `through` zeigt die ihres eigenen Symbols. Eigene Paare benennen die Bezeichnungen der Definition: Werden die Bezeichnungen in anderer Reihenfolge geschrieben, müssen die Paare neu geschrieben werden. Wandlerzähler (`kwh3_ct`) haben eine eigene eingebaute Definition, `fn.energy_meter_ct`. Die Ergänzungen sind abwärtskompatibel. Prüfung: `set_properties` und `set_project_defaults` weisen einen Wert außerhalb der `bounds` seiner Definition zurück (eine Größe in SI verglichen) und einen, der nicht ganz zu ihrem `pattern` passt; `define_property` weist ein `pattern` zurück, das kein regulärer Ausdruck ist, und nimmt `protection` (`none`, `read_only`: nur Importe, Skripte und Plugins ändern die Werte, der Editor zeigt sie als nicht bearbeitbar; `locked`: jede Änderung eines Werts wird abgewiesen; eine neue Definition ohne diesen Parameter behält den Schutz), das `list_property_definitions` zeigt. Die Ergänzungen sind abwärtskompatibel. Schutz: Der Befehl `set_protection` (`object`: `page:<name>`, `function:<id>` oder `device:<tag>`; `off`; `source` `manual` oder `automatic`) schützt eine Seite, eine Funktion oder ein Betriebsmittel oder hebt den Schutz auf; ein Befehl oder eine Bearbeitung, die eine geschützte Seite (mit allem darauf) oder Funktion ändert oder löscht, die Artikel eines geschützten Betriebsmittels ändert oder eine seiner Funktionen löscht, wird mit dem Grund abgelehnt und ändert nichts; nur `set_protection` ändert den Schutz, und ein `automatic` hebt nie einen `manual` Schutz auf. Die Erweiterung ist abwärtskompatibel. `define_function` nimmt `residual_release` (ein Leitungsschutzschalter mit Fehlerstromauslöser, ein FI/LS-Schalter; abgelehnt für eine Definition, die kein Leitungsschutzschalter ist; ohne Angabe wie es die eingebaute Definition seines Symbols vorsieht), und die Funktionsdefinitionen, die `list_function_definitions` auflistet und `define_function` zurückgibt, zeigen es. Die Erweiterung ist abwärtskompatibel. Die Prüfung `values_at_disallowed_levels` listet je Eigenschaft und Ebene die Werte, die auf einer Ebene stehen, die die Definition einer Benutzereigenschaft nicht mehr erlaubt (Roadmap 2.14); ihre Schnellkorrektur, der Befehl `remove_disallowed_values`, entfernt sie in einem Rückgängig-Schritt und gibt `removed` und `values` (`key`, `level`, `count`) zurück. Die Erweiterung ist abwärtskompatibel.

Regionen (Roadmap 2.37): Das eingebaute Plugin `regions` hat die Befehle `add_region` (`page`, `points`, `name`, `kind`, die sechs Aspekte, `values`), `update_region`, `delete_region`, `list_regions` und `get_regions_at` (`x` und `y` oder `symbol`). `define_property` nimmt `inherit_from_region`: Ein Objekt ohne eigenen Wert erhält den Wert der innersten umgebenden Region, die einen hat. Weggelassen behält eine Neudefinition das Merkmal; verlangt wird es abgelehnt für andere Klassen als Betriebsmittel, Funktion, Klemme und SPS-Anschluss, für ein Format und für eine Definition, die keinen Wert je Objekt erlaubt, und eine Neudefinition, die es behält, wo es nicht mehr gelten kann, lässt es fallen. `list_property_definitions` zeigt `inherit_from_region`, `get_properties` zeigt `origin` `region`, und `get_page` listet die `regions` der Seite. Ein leerer Wert in `values` entfernt den Wert immer; ein Array oder Objekt als Wert wird abgelehnt. `points` darf die erste Ecke am Ende wiederholen (sie wird weggelassen); eine Ecke mehr als 1000000 mm vom Ursprung wird abgelehnt. `assign_model_option` lässt Regionen aus (sie folgen ihrer Seite) und antwortet mit `skipped_regions` und einer `note`. Die Erweiterungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Fehlende Wörter (Roadmap 2.35): Das eingebaute Plugin `languages` hat den Befehl `missing_words` (optional `language`): je Zielsprache des Projekts (oder der angegebenen) `language` und `words`, die verschiedenen Zeilen der Projekttexte ohne Übersetzung, jede mit ihren `places` (`kind`: `project`, `page`, `symbol`, `text`, `device`, `cable`, `plc_card`, `harness`, `potential`, `pct_loop` oder `revision`; `page`; `object`, ihre ID oder ihr Kennzeichen; `field`). `define_property` nimmt `translate`: Die Werte einer Text- oder mehrzeiligen Texteigenschaft sind Texte in der Quellsprache, die das Wörterbuch in Ausgaben einer anderen Sprache übersetzt und `missing_words` auflistet. Für einen anderen Typ wird es abgelehnt, eine Neudefinition ohne es behält die Markierung, und eine Definition, die einen anderen Typ bekommt, verliert sie. `list_property_definitions` zeigt `translate`. Die Prüfung `translations` gibt an, was sie liest. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Systemwörterbuch (Roadmap 3.11): ein Wörterbuch, das alle Projekte eines Rechners teilen, im CSV des Wörterbuchexports (erste Spalte die Quellzeile, eine Spalte je Sprachcode, Semikolons oder Tabulatoren) in der Datei, die `OPENECRAFT_DICTIONARY` nennt, sonst `dictionary.csv` im Datenordner des Editors; Editor und Befehlszeile lesen es beim Start. `OPENECRAFT_DICTIONARY` muss einen absoluten Pfad nennen; ein Schreiben ersetzt die Datei als Ganzes durch Umbenennen, sodass ein Programm, das sie währenddessen liest, das alte oder das neue Wörterbuch sieht. Der Sprachcode über der ersten Spalte bleibt bei jeder Zeile (`import_system_dictionary` zählt Zeilen als `imported`): eine Zeile, die das Wörterbuch in einer anderen Sprache und nicht in der Quellsprache des Projekts hat, bekommt keine Übersetzung. Es ändert kein Projekt von sich aus: `missing_words` gibt jeder Zeile die Übersetzung, die es hat, als `system` (ein Code mit Region, `de-de`, dient `de` und umgekehrt), und der Befehl `take_system_translations` von `languages` übernimmt diese als ein Rückgängig-Schritt in das Projektwörterbuch (`taken`). Die Befehlszeilenwerkzeuge `import_system_dictionary` (`path` oder `csv`, optional `file`) fügen ihm die Übersetzungen eines CSV hinzu, wobei die neuen gewinnen, und `system_dictionary` (optional `file`) zeigt seine `file`, `entries` und `languages`; der MCP-Server des Editors überlässt beide dem kopflosen. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Maschinelle Übersetzung (Roadmap 4.13): Der Befehl `fill_translations` von `languages` (`language`, `translations`: ein Objekt aus Quellzeile und Übersetzung) übernimmt die Übersetzungen einer Maschine, eines MCP-Agenten, der `missing_words` gelesen hat, oder eines Übersetzungsdienstes, als ein Rückgängig-Schritt in das Projektwörterbuch (`filled`, `skipped`). Er füllt nur Zeilen ohne Übersetzung in diese Sprache: Eine Übersetzung, die eine Person gemacht hat, bleibt. Die gefüllten Übersetzungen sind als maschinell markiert, bis eine Person sie wieder setzt (`set_translation`, ein CSV-Import, das Systemwörterbuch oder der Bereich Sprachen, der sie in der Warnfarbe zeigt). `list_dictionary` gibt jeder Zeile die Sprachen ihrer maschinellen Übersetzungen als `machine` und nimmt `machine` (einen Sprachcode), um nur diese Zeilen zu listen. Die Projektdatei hält die Markierungen als `machine` in `data/languages.json`, ausgelassen, wenn es keine gibt. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Übersetzer (Roadmap 4.13): `reg.translator(name, title, help, |lines, source, target| …)` fügt eine maschinelle Übersetzung der Projekttexte hinzu, die je Zeile eine Übersetzung antwortet (`None`: keine); ein externes Plugin listet sie unter `translators` von `describe` und beantwortet die Anfrage `translate`. Der Befehl `machine_translate` von `languages` (`language`, optional `translator`: leer der erste) sendet ihr die Zeilen ohne Übersetzung in diese Sprache und füllt ihre Antworten wie `fill_translations` ein, als ein Rückgängig-Schritt (`filled`, `skipped`, `translator`). Der Bereich Sprachen des Editors hat für jede Zielsprache eine Schaltfläche *Maschinelle Übersetzung*, wenn ein Plugin einen Übersetzer anbietet, und führt ihn neben dem Fenster aus. Ein Übersetzer bekommt nur die Zeilen und die Sprachcodes und läuft nur auf einen solchen Befehl oder Klick; ein Dienst, den er aufruft, hält seine Adresse und seinen Schlüssel in den Einstellungen seines Plugins, nie im Projekt. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Vorschläge beim Tippen (Roadmap 4.13): Der Befehl `suggest_translations` von `languages` (`text`, optional `limit`, ohne Angabe 10) listet die Zeilen des Projekt- und des Systemwörterbuchs, die den Text enthalten, ohne Beachtung der Groß- und Kleinschreibung, und eine Übersetzung in eine Zielsprache haben: die, die mit ihm beginnen, zuerst. Jede hat `text`, `translations` (Sprachcode zu Übersetzung, die des Projekts vor der des Systems) und `system` (wahr für eine Zeile, die nur das Systemwörterbuch hat). Der Funktionstext, die Seitenbeschreibung und die freien Texte des Editors bieten sie beim Tippen in einem Popup unter dem Feld an; die Wahl eines Vorschlags setzt den Text und kopiert die Übersetzungen, die das Projektwörterbuch nicht hat, hinein, als ein Rückgängig-Schritt. Nur die Wörterbücher werden gelesen: Beim Tippen verlässt nichts den Computer. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Platzierte Eigenschaftstexte: Der Befehl `remove_placed_property` (`id`, `key`) des eingebauten Plugins `properties` entfernt den Text des Schlüssels, jede Kopie davon, und antwortet mit `removed` und `placed`; ein Schlüssel, der am Symbol nicht platziert ist, und ein Schlüssel, an den ein anderer Text des Symbols angedockt ist, werden abgelehnt. `get_page` listet die `placed_properties` jedes Symbols: `key`, `dx`, `dy`, `size`, `hidden` und `dock_to`. `place_property` und `remove_placed_property` ignorieren Leerzeichen um `key`. Die Erweiterungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Weitere Platzierungen: ein Symbol, das eine anderswo gezeichnete Funktion zeigt (Roadmap 2.19), hat in `get_page` `placement_of`, die Element-ID des Symbols dieser Funktion; `label` und `function_text` sind die der Funktion. `update_symbol` mit `label` oder `function_text` und die Befehle für Eigenschaften ändern die Funktion und werden abgelehnt, wo sie auf einer freigegebenen Seite gezeichnet ist.

Operationen für Platzierungen (Roadmap 2.19): Das eingebaute Plugin `drawing` hat fünf Befehle für die Symbole eines Betriebsmittels. `id` ist die Element-ID eines Symbols; `list_placements` gibt zu jedem Symbol auch `function` an, die ID des Symbols, das seine Funktion hält, und `main`, ob diese Funktion die Hauptfunktion des Betriebsmittels ist oder sein könnte. `place_function` (`id`, `page`, `symbol`, `x`, `y`, optional `rotation` und `mirror`) zeichnet die Funktion von `id`, einer Funktion oder einer ihrer Platzierungen, noch einmal. Das neue Symbol ist eine weitere Platzierung und muss ein einpoliges Symbol oder ein Übersichtssymbol sein; auf einer Übersichtsseite geht jedes Symbol außer einem R&I-Symbol. Eine nur einpolig gezeichnete Funktion nimmt auf einer Schaltplanseite ihr mehrpoliges Symbol an: Dann ist das neue Symbol die Funktion und das alte ihre Platzierung, und die Antwort nennt dies in `function_moved` (`from`, `to`). Das lehnt der Befehl ab, wenn ein anderes Symbol die Hauptfunktion des Betriebsmittels hat (eine Hilfsfunktion bleibt daneben Hilfsfunktion), wenn die einzige Hauptfunktion zu einem Kontakt würde, und bei einem R&I-Symbol. `move_placement` (`id`, `x`, `y`, optional `page`) verschiebt ein Symbol, auch auf eine andere Seite; es behält seine ID, sein Kennzeichen und seine Verknüpfungen, und die Leitungen der Seite, die es verlässt, bleiben dort. Beide lehnen eine Grafikseite, eine nicht aktive Darstellungsart und eine zweite Platzierung einer anderen Art als `overview` ab; `move_placement` hält auch die Funktion selbst von einer Übersichtsseite fern, außer ihr Symbol ist ein Übersichtssymbol, ebenso die einzige Hauptfunktion eines Betriebsmittels, die einpolig gezeichnet ist. `replace_symbol` (`id`, `symbol`) tauscht das Symbol gegen eines mit derselben Anzahl von Anschlusspunkten und lehnt eine andere Anzahl ab, die `update_symbol` annimmt; eine weitere Platzierung bleibt bei beiden eine. Ein Tausch, der die Darstellungsart ändert, wird wie ein Verschieben geprüft und abgelehnt, wenn das Betriebsmittel danach keine Hauptfunktion hätte. Diese drei antworten mit dem Symbol, seiner `page` und seiner Darstellungsart (`type`), die ersten beiden auch mit `wires_cut`, wenn das Symbol in Leitungen eingefügt wurde. `remove_placement` (`id`) entfernt ein Symbol und antwortet mit `removed`, `tag` und `function`, dem Symbol, das die Funktion jetzt hält, oder `null`, wenn die Funktion mit ihrem einzigen Symbol entfallen ist. Es lehnt die einzige Platzierung der Hauptfunktion ab; eine Übersicht oder ein Element des Schaltschrankaufbaus zählt nicht als weitere. `set_main_function` (`id`) macht die Funktion zur Hauptfunktion ihres Betriebsmittels: Dessen andere Symbole einer Hauptfunktion werden Hilfsfunktionen. Es antwortet mit `tag`, `main` und `auxiliary` (deren IDs) und lehnt eine Funktion ab, die in keiner Darstellung steht, die die Hauptfunktion halten kann, und neben anderen Funktionen ein Symbol, das keine Hauptfunktion zeichnet, etwa einen Kontakt. Ein Betriebsmittel, dem nur Hilfsfunktionen bleiben (seine Hauptfunktion gelöscht oder mit anderem Kennzeichen, eine Kopie), erhält die erste davon als Hauptfunktion. Alle fünf lehnen ein Symbol ab, das zu keinem Betriebsmittel gehört, eine Tragschiene, einen Kanal oder ein anderes Element des Schaltschrankaufbaus, das kein Betriebsmittel ist, und eine Änderung auf einer freigegebenen Seite. Die Darstellungsart ergibt sich aus der Seite und dem Symbol. Die Projekteinstellung `project.active_representation_types` nennt die aktiven Arten, ihre Schlüssel durch Kommas getrennt (`multi_line`, `single_line`, `overview`, `pid`, `fluid`, …; leer: alle), und lehnt einen unbekannten Schlüssel ab; die Prüfung `representation_types` warnt vor Symbolen von Betriebsmitteln, die in einer anderen Art gezeichnet sind. Geht eine Funktion auf ein anderes Symbol über, durch `remove_placement`, `place_function` oder das Löschen ihres Symbols, ist von da an dieses Symbol mit seiner eigenen Element-ID die Funktion: Lesen Sie die ID aus der Antwort oder erneut aus `list_placements`. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert. `link_placement` (`id`, `function`) macht das Symbol `id` zu einer weiteren Platzierung der anderswo gezeichneten Funktion `function` seines Geräts: ein einpoliges oder Übersichtssymbol, oder eine mehrpolige Darstellung auf einer Schaltplanseite mit derselben Art von Funktion und denselben Anschlussbezeichnungen, die ihr Paarverweis wird (Typ `pair_cross_reference`, wie in EPLAN). Ein Paarverweis hat keine Verbindungen: `link_placement` lehnt eine Darstellung mit Verbindungen ab und nennt ihre verbundenen Anschlüsse. Die verbundene Funktion und ihr Paarverweis verweisen aufeinander, und die Hauptfunktion des Geräts führt diese Funktion nicht mehr auf. Mit `function` 0 ist das Symbol wieder eine eigene Funktion. Es antwortet mit `id`, `function` und dem Darstellungstyp (`type`). Die Projektprüfung meldet Anschlussbezeichnungen eines Geräts, die zwei seiner gleich dargestellten Funktionen verwenden, und bietet `link_placement` als Schnellkorrektur an.

Platzierungen im Schaltschrankaufbau (Roadmap 2.19): ein Element eines ganzen Betriebsmittels ist die Platzierung `panel_2d` der Hauptfunktion seines Betriebsmittels. `list_placements` gibt auch dafür `function` und `main` an; `function` ist `null` bei einer einzeln platzierten Klemme oder einem einzeln platzierten Artikel und bei einem Betriebsmittel ohne Hauptfunktion. Gespeichert wird dafür nichts: nach `set_main_function` gehört das Element zur neuen Hauptfunktion, und `rename_device` benennt das Element mit dem Betriebsmittel um. `place_function` mit `enclosure` (optional `face`) statt `page` und `symbol` platziert dort das Betriebsmittel der Hauptfunktion `id` (`id` darf auch das Element eines ganzen Betriebsmittels im Schaltschrankaufbau sein: es steht für seine Funktion), mit Artikel und Größe aus seinen Artikeln, und antwortet mit dem Element, seinem `enclosure`, `type` und `function`. Es lehnt eine Funktion ab, die nicht die Hauptfunktion ist, ein Betriebsmittel, das schon im Schaltschrankaufbau steht (auch mit seiner Gerätegruppe oder seinem Ventil), einen Raum sowie `page`, `symbol`, `rotation` oder `mirror` neben `enclosure`. `remove_placement` nimmt das Element `id` eines Betriebsmittels aus dem Schaltschrankaufbau; was darauf montiert ist, bleibt. Sein `function` ist die Funktion, die das Element gezeigt hat und die im Stromlaufplan bleibt, oder `null`, wo `list_placements` `null` angibt. `move_placement`, `set_main_function` und `replace_symbol` lehnen ein Element des Schaltschrankaufbaus ab: `set_panel_item` verschiebt es. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

Gegenstecker (Roadmap 2.21): eine Zeile von `project.plugs` kann `mate` haben, die verborgene ID des Betriebsmittels ihres Gegensteckers (sein Kennzeichen ist der Schlüssel dieser ID in `device_ids`); die Pins eines Steckers und seines Gegensteckers mit derselben Bezeichnung sind gesteckt, wenn beide Zeilen einander nennen. Das eingebaute Plugin `plugs` hat die Befehle `couple_plugs` (`plug`, `counterpart`; ein zuvor gekoppelter Stecker wird von seinem bisherigen Gegenstecker gelöst, ein Kennzeichen, das kein Stecker ist, wird abgelehnt) und `uncouple_plugs` (`plug`), jeder ein Rückgängig-Schritt für beide Stecker, und `get_plug` zeigt `counterpart` (`id` und `plug`, `null` ohne Gegenstecker). Die Steckerzeilen haben sich geändert, daher ist `API_VERSION` 2; ein für 1 geschriebenes Plugin läuft weiter, und ein Projekt, mit dem es antwortet, behält `mate`, wie es es bekam.

### Geordnete Normen

Hosts, die `library_standards` bekannt geben, halten `standards` im Projekt: `order` (die Normen vor General, die erste mit einem Schlüssel gewinnt), `kinds` (Listen einzelner Arten), `pins` (nach Art und Schlüssel die Norm, bei der ein Element bleibt) und `libraries` (nach Norm ihre `plot_frame`, `macro`, `page_template` und `plot_style_table`). Ein Plotrahmen, ein 3D-Makro, eine Seitenvorlage oder die Plotstiltabelle wird über seinen Schlüssel in den Normen der Liste bis hinunter zu General, den eigenen Elementen des Projekts, gesucht. Ein Projekt, dessen Normen Elemente enthalten, wird im Dateiformat 9 geschrieben, eines ohne im Format 8. Ein Plugin, das mit einem Projekt antwortet, behält `standards`, wie es sie bekommen hat; Felder und Arten, die der Host nicht kennt, bleiben ebenfalls erhalten.

Das eingebaute Plugin `standards` hat die Befehle `list_standards`, `set_standards` (`order`, `kind`), `copy_library_item`, `remove_library_item`, `pin_library_item` (ein leeres `standard` nimmt das Anheften zurück; abgelehnt, wenn es keines gibt) und `resolve_library_item` (`kind`, `key`). `set_library_master` (`folder`; leer nimmt sie zurück) legt die Stammbibliothek von General fest, einen Ordner des Unternehmens, den `sync_library` als `source` nimmt, wenn keine genannt ist, und mit dem der Editor beim Öffnen des Projekts vergleicht (`masters` von `list_standards`). `set_library_follow` (`mode`: `offer` oder `apply`; `followed` von `list_standards`) legt fest, wie das Projekt dieser Stammbibliothek folgt: Mit `apply` übernimmt der Editor die in der Stammbibliothek neueren Elemente ohne Rückfrage als ein Rückgängig-Schritt, wenn das Projekt geöffnet wird und bei *Bibliothek abgleichen…*, und bietet nur den Rest an (nie ein neues Element, ein auf beiden Seiten geändertes, eine neuere Kopie des Projekts oder ein angeheftetes Element); ohne Stammbibliothek abgelehnt, und das Zurücknehmen der Stammbibliothek nimmt den Modus mit. `set_standards` und `remove_library_item` werden unter Nennung der Seiten abgelehnt, wenn ein Plotrahmen, den die Seiten verwenden, nicht mehr gefunden würde. Das Bearbeiten oder Löschen eines Elements, das eine Norm verdeckt, lehnen `set_frame`, `delete_frame`, `save_page_template`, `delete_page_template`, `save_panel_macro` und `import_plot_styles` ab; `list_page_templates` gibt `standard` an (die Norm, aus der eine Vorlage kommt) und zählt eine Vorlage nur als `builtin`, solange keine Norm sie hat; `parts_company_forms` lässt die Plotrahmen aus, die eine Norm verdeckt, und nennt sie in `shadowed`. Die Prüfung `standards` listet die Plotrahmen der Seiten, die aus einer Norm weiter unten in der Liste kommen als die erste, die ihre Art hat. Namen von Normen werden kleingeschrieben und enthalten nur Buchstaben, Ziffern, `_`, `-` und `.`; Namen in einer Projektdatei werden beim Lesen ebenso vereinheitlicht (`general` ist General: seine Elemente in `libraries` entfallen). `copy_library_item` kopiert nur in eine Norm der Liste der Art. Ein geteiltes Projekt geht auf dem Projektserver nur in das Format 9 über, solange keine andere Sitzung es geöffnet hat (das Speichern wird abgelehnt, bis sie schließen), da Sitzungen älterer Versionen die Änderung nicht bemerken würden. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

### Elementnummern des Projekts

Die Symbole und Funktionsdefinitionen des Projekts haben eine eigene Elementnummer (Roadmap 3.7) nach dem Nummerierungsschema ihrer Art (`list_numbering_schemes`): `number` eines Symbols und einer Funktionsdefinition in der Projektdatei, weggelassen, wenn leer (ein Projekt mit einer solchen Nummer wird im Format 2026.12.21 geschrieben). `set_item_number` (Plugin `numbering`; `kind` `symbol` oder `function_definition`, `key`, `number`, leer nimmt sie zurück) vergibt sie in einem Rückgängig-Schritt und lehnt eine Nummer ab, die nicht zum Schema passt, die ein anderes Element der Art hat (bei einer Funktionsdefinition auch ein mitgeliefertes) oder deren Segment der Anschlusspunkte (das fünfte; `n` für eine beliebige Zahl) von den Anschlusspunkten des Elements abweicht; `list_item_numbers` (`kind`, optional) listet die Elemente mit ihrer `number` (`null`: keine). `list_function_definitions` und `define_function` zeigen `number` (eine mitgelieferte Definition ihre abgeleitete); eine Kopie unter einem anderen Schlüssel (`from`) übernimmt die Nummer ihrer Vorlage nicht. Die Prüfung `item_numbers` meldet solche Nummern, die von Hand in die Dateien geschrieben wurden. Die Ergänzungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

### Hashes der Bibliothekselemente

`list_library_items` (Plugin `library`, nur lesend) listet die Bibliothekselemente des
Projekts (Artikel, Symbole, Schriftfelder, Plotrahmen, Makros, Auswertungsschemata und die
übrigen Arten, die ein Projektordner als Dateien von `library/` schreibt), jedes mit `kind`,
`key`, `id` und `hash`. `kind` listet nur die Elemente einer Art: `part`, `symbol`, `title_block`, `plot_frame`, `macro`, `report_scheme`, `property_scheme`, `function_definition`, `property`, `table`, `page_template`, `layer`, `report_form`, `rule_set`, `plot_style_table`, `dictionary`, `labeling_scheme`, `page_type`, `report_definition`, `check_scheme`, `view_definition`, `revision_style`, `revision_index_scheme`, `segment_definition`; ein
anderer Name ist ein Fehler, der diese aufzählt.

`pin_library_revision` (`kind`, `key`; `unpin` nimmt es zurück) heftet ein Bibliothekselement
auf dem Stand des Projekts an: `sync_library` und der Dialog *Bibliothek abgleichen* führen es
mit dem Fall `pinned` auf und ersetzen oder entfernen es nicht, auch wenn die Quelle neuer ist,
und ein `take` davon wird abgelehnt. Die Anheftungen stehen in `standards.revision_pins` (je Art
die IDs der Elemente, sodass eine Anheftung einer Umbenennung folgt); `list_library_items` gibt
sie als `revision_pins` aus. `unpin` nimmt eine solche ID auch als `key`: die Anheftung eines
Elements, das es nicht mehr gibt, findet kein Schlüssel.

Der Hash ist der BLAKE3-Hash, in 64 Hexadezimalziffern, des Inhalts des Elements in einer
Normalform: das `item` seiner Datei als JSON ohne Leerraum, die Schlüssel jedes Objekts nach
ihren UTF-8-Bytes sortiert. In Zeichenketten werden nur `"` und `\` maskiert (`\"`, `\\`)
und die Steuerzeichen U+0000 bis U+001F als `\b`, `\f`, `\n`, `\r`, `\t` oder sonst
`\u00xx` mit kleinen Hexadezimalziffern; jedes andere Zeichen bleibt UTF-8. Eine ganze Zahl
von 64 Bit (eine Zahl ohne `.` und Exponent, von -2^63 bis 2^64-1) wird genau mit ihren
Ziffern geschrieben, auch über 2^53. Eine ganze Gleitkommazahl innerhalb von 2^53 wird als
ganze Zahl geschrieben (`60.0` als `60`), außer -0.0, die ihr Vorzeichen behält und als
`-0.0` geschrieben wird. Jede andere Gleitkommazahl wird in der kürzesten Form geschrieben,
die als derselbe Wert zurückgelesen wird, wie serde_json 1.0.154 sie schreibt (mit zmij):
mit Dezimalpunkt, wenn ihre erste Ziffer zwischen 10^-5 und 10^15 liegt (`0.00001`,
`123.456`), sonst mit einem Exponenten mit Vorzeichen und ohne führende Nullen (`1e-7`,
`1e+21`, `1.5e+300`).

ID, Schlüssel und Name der Hülle werden nicht gehasht. Wo das Element seinen Namen enthält
(`key` eines Symbols, `number` eines Artikels, `name` eines Schriftfelds), ändert ein
Umbenennen dieses Feld und damit den Hash; das Formular einer Auswertungsart (`report_form`)
enthält die Auswertung nicht, für die es gilt, daher behält es beim Umbenennen seinen Hash.
Die ID sagt, dass zwei Elemente dasselbe sind. Der Hash ist der des Elements in seiner Datei,
und ein Speichern, das nichts ändert, behält ihn.

Ein Eintrag wird nicht gelistet, wenn sein Schlüssel leer ist, wenn ein anderer Eintrag seiner
Art denselben Schlüssel hat oder wenn sein Schlüssel den Dateinamen eines anderen Eintrags
ergibt; jeder solche Eintrag steht unter `skipped` mit `kind`, `key` und `reason`
(`empty_key`, `repeated_key`, `same_file`), ein wiederholter Schlüssel also einmal für jeden
Eintrag, der ihn teilt. Ein wiederholter Schlüssel oder ein geteilter Dateiname behält die
ganze Art in ihrer Datendatei statt einer Datei je Element, ebenso ein leerer Schlüssel bei
den Arten, die in einer Datendatei stehen; Artikel und Symbole schreiben einen Eintrag mit
leerem Schlüssel in eine eigene Datei. Die übrigen Einträge einer Art in ihrer Datendatei
werden trotzdem gelistet, mit dem Hash, den ihre eigene Datei hätte. Die Erweiterung ist
abwärtskompatibel; `API_VERSION` bleibt unverändert.

```json
{"items": [{"kind": "symbol", "key": "user:x", "id": "0193a4c2-…", "hash": "9f2c…"}], "skipped": [{"kind": "title_block", "key": "A3", "reason": "repeated_key"}, {"kind": "title_block", "key": "A3", "reason": "repeated_key"}]}
```

### Seitentypen

Jede Seite hat einen Seitentyp, ein Bibliothekselement (Art `page_type`), das bestimmt, wie sich die Seite verhält: `list_page_types` listet die eingebauten Typen (einer je Seitenart: `schematic`, `cover`, `report`, `mounting`, `drilling`, `overview`, `graphic`, `document`, `installation_plan`, `model_view`) und die des Projekts mit `key`, `name`, `base`, `flags` (`analysed`, `autoconnect`, `report`, `graphic`, `planning`, `topology`), `origin` und `document_kind`. `define_page_type` (`key`, `name`, `base`, `flags`, `remove`) fügt einen Typ des Projekts auf Basis eines eingebauten hinzu oder ändert ihn (ein neuer Typ beginnt mit den Merkmalen seiner Basis; ein Typ mit dem Schlüssel eines eingebauten tritt an dessen Stelle; eine Änderung, mit der die Seiten des Typs ihn nicht annehmen könnten, wird abgelehnt); `set_page_type` (`page`, `type`) gibt einer Seite einen Typ auf Basis des eingebauten Typs ihrer Art und lehnt einen Grafiktyp für eine Seite mit Funktionen ab. Die Netzliste, der Geräteindex, die Querverweise und die Nummerierung nehmen nur die Seiten eines Typs mit `analysed`; auf anderen Schaltplan- und Übersichtsseiten gehören nur die einpoligen Symbole und die Übersichtssymbole zu ihren Geräten. Die Erweiterungen sind abwärtskompatibel; `API_VERSION` bleibt unverändert.

### Quelle und Ziel von Verbindungen

Hosts, die `connection_source_target` bekannt geben, geben jeder Verbindung von
`list_connections` ihre Quelle als `from` und ihr Ziel als `to`. Die erste Regel, die
entscheidet, gewinnt: ein Vertauschen der Enden (`layout.connection_sources`, Paare aus
`source` und `target` als Anschlüsse wie `-K1:13`), eine Vorgabe an einem Anschluss einer
platzierten Funktion (`pin_ends` des Symbols, Anschlussindex auf `Source` oder `Target`; zwei
Enden mit derselben Vorgabe entscheiden nichts), die Quelle, die eine Zeichnung angibt
(gerichtete T-Verbindungen, gezeichnete Leitungsziele, die Kabel einer Seite mit einem Kabel
je Verbindung), danach die Projekteinstellung `wire_settings.source_by`: `Placement`
(Standard, das zuerst platzierte Ende: Seite, dann von links nach rechts, von oben nach
unten) oder `TagOrder` (das Ende, dessen BMK mit seinen Strukturkennzeichen zuerst kommt,
danach der Anschluss; Enden ohne BMK behalten die Platzierung). `wire_settings` nimmt
`source_by` (`placement` oder `tag_order`). `exchange_connection_ends` (Plugin `wiring`,
`from`, `to`) vertauscht die Enden einer Verbindung als ein Schritt; Abschlüsse und die
übrigen Daten jedes Endes werden je Anschluss gespeichert und wechseln so mit ihm die Rolle.
`set_connection_point_end` (`id`, `pin`, `end`: `source`, `target` oder `none`) setzt die
Vorgabe. Alte Dateien laden unverändert; die Erweiterungen sind abwärtskompatibel und
`API_VERSION` bleibt unverändert.

```json
{"source": "-K2:A1", "target": "-K1:A1"}
```

### SPS-Gateways

Ein Plugin kann die Simulation mit einer SPS außerhalb von ihr verbinden: TwinCAT, PLCSIM Advanced, eine Soft-SPS auf
einem anderen Rechner. Es führt **SPS-Gateways** unter `plc_gateways` von `describe` auf: `name`, `title`, `run` (das
Programm, gestartet im Ordner des Plugins wie dessen `run`) und `params` (seine Einstellungen, etwa eine AMS Net ID).
Der Host macht aus jedem ein SPS-Backend neben dem eingebauten Programm (`list_plc_backends`; ein Rust-Plugin fügt eines
mit `reg.plc_backend(PlcBackend { … })` und `PlcKind::Link` hinzu) und startet sein Programm einmal je Simulationslauf,
mit der Umgebungsvariablen `OPENECRAFT_PLC_GATEWAY` auf dem Namen des Gateways. Programm und Host tauschen dann ein
JSON-Objekt je Zeile über seine Standardeingabe und -ausgabe aus; Zeilen der Ausgabe, die kein JSON-Objekt sind,
werden übergangen, und das Ende dessen, was es auf stderr schreibt, steht beim Fehler, der den Lauf anhält.

```jsonc
// host -> gateway, once
{"hello": {"api": 1, "cycle": 0.01, "mode": "lockstep", "args": {"ams_net_id": "5.1.2.3.1.1"},
           "points": [{"name": "Start", "address": "%I0.0", "type": "BOOL", "input": true},
                      {"name": "Valve", "address": "%Q0.0", "type": "BOOL", "input": false}],
           "program": "Valve := Start;"}}
// gateway -> host, within 10 s
{"ready": {"modes": ["lockstep", "free"], "missing": []}}
// each cycle of the PLC, answered within 2 s
{"scan": {"time": 1.23, "inputs": {"Start": true}}}
{"outputs": {"Valve": true}}
// at the end; a program still running shortly after is stopped
{"stop": {}}
// instead of an answer: stops the run with the message
{"error": "ADS error 1861"}
```

- Werte: `BOOL` als `true` / `false`, `INT` als Rohwert (analog 0 bis 27648), `REAL` als Zahl (Volt). Die Namen sind
  die der Punkte; das Gateway qualifiziert sie, wie seine SPS es braucht (`GVL_IO.Start`, wie der Export
  `plc_twincat`). Ein Ausgang, den die Antwort auslässt, behält seinen Wert.
- `program` ist das SPS-Programm des Projekts in Strukturiertem Text, für ein Gateway, das es ausführt (eine Soft-SPS);
  eines, das eine SPS mit eigenem Programm anbindet, lässt es beiseite.
- `mode`: `lockstep` (die Vorgabe) ist ein Zyklus der SPS je `scan`: das Gateway schreibt die Eingänge, lässt die SPS
  einen Zyklus laufen und liest die Ausgänge (TwinCAT mit TC1701 External Control, PLCSIM Advanced). `free`: die SPS
  läuft mit ihrer eigenen Uhr, das Gateway schreibt die Eingänge und liest die Ausgänge, und die Simulation folgt der
  Uhr des Computers mit Geschwindigkeit 1. `ready.modes` sagt, was das Gateway kann; der Host lehnt einen Lauf in
  einer Betriebsart ab, die es nicht aufführt.
- `ready.missing`: Namen, die die SPS nicht kennt; der Lauf startet ohne sie und führt sie auf.
- Der Editor spricht auf einem Thread neben seinem Fenster mit dem Gateway, sodass eine SPS, die langsam oder gar nicht
  antwortet, ihn nie aufhält; die Kommandozeile wartet auf sie. `simulate` nimmt `plc`, `plc_args`, `plc_mode` und
  `all_scenarios`; der MCP-Server startet ein Gateway nur, wenn er mit `--allow-plc <names>` gestartet wurde. Die
  Projektprüfung spielt die Szenarien mit dem eingebauten Programm. Gateways gibt es im Browser nicht. Die Ergänzung
  ist abwärtskompatibel; `API_VERSION` bleibt unverändert.
