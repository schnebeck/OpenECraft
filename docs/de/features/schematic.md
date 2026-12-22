# Schaltplaneditor

Seiten, Betriebsmittel und ihre Struktur, mitlaufende Querverweise, Bearbeitungswerkzeuge, Navigatoren und Projektspeicherung. Die [Benutzeroberfläche](../user-interface.md) listet die Befehle und Tasten.

![Der Schaltplaneditor mit einem Stern-Dreieck-Hauptstromkreis, dem ausgewählten und hervorgehobenen Potenzial L1 und dessen automatischer Aderfarbe und Querschnitt](../../images/schematic.png)

## Projekte mit Seiten

Allpolige Schaltplanseiten (A3, 10 Spalten / 6 Zeilen, Schriftfeld),
Deckblatt und erzeugte Berichtsseiten. Seitennavigator mit Umsortieren.
Ein frei gezeichneter Plotrahmen kann eigene Pfadbereiche festlegen (Spalten und Zeilen
beliebiger Breite); seine Texte, die Querverweise und die Pfadnummern folgen ihnen.
Im Reiter des Plotrahmens macht **Pfadbereiche** › **Einzeln festlegen** aus den
gleichmäßigen Spalten und Zeilen Bereiche, deren Kanten und Größen sich ändern lassen
und über der Vorschau gezeigt werden; **Gleichmäßig** kehrt zum Raster zurück.
Die Prüfung *Pfadbereiche der Plotrahmen* (`plot_frame_areas`) warnt vor Bereichen, die
sich überlappen, außerhalb des Rahmens liegen oder keine Breite oder Höhe haben.

Das eingebaute Deckblatt (Titel, Beschreibung und ein Rahmen mit Firma, Ersteller, Datum,
Revision und Seitenanzahl) wird wie jede Seite bearbeitet: *Layout des Deckblatts bearbeiten*
im Reiter *Seitenvorlagen* des Bereichs *Formulare und Rahmen*, angezeigt, solange ein Deckblatt offen ist (Befehl
`edit_cover_layout`), legt seine Texte und seinen Rahmen als Elemente zum Verschieben, Ändern
oder Löschen auf die Seite und schaltet das eingebaute Layout für diese Seite aus
(Seiteneigenschaft *Layout des Deckblatts*); die Texte behalten Sondertexte wie `{company}` als
Werte und folgen so weiter dem Projekt. Die Kopierschaltfläche einer Zeile des Reiters
*Seitenvorlagen* macht aus jeder Seitenvorlage, auch einer eingebauten, eine Vorlage des Projekts
(Befehl `copy_page_template`); eine Kopie des Deckblatts erhält dieselben Elemente, so wird
ein eigenes Deckblatt der Firma einmal gestaltet und von dort eingefügt.

## Betriebsmittelorientiertes Arbeiten

Betriebsmittelkennzeichen (`-K1`, `-S3`, …) werden automatisch vergeben.
Hauptfunktion (Spule) + Hilfsfunktionen (Kontakte) bilden ein Betriebsmittel. Eine Spule
auswählen und Kontakte platzieren: Sie werden ihr zugeordnet und nummeriert (13/14,
21/22, …).

## Geräteboxen und Geräteanschlusspunkte

Netzteile, Messgeräte und Steuerbaugruppen ohne Bibliothekssymbol:
*Einfügen › Gerätebox* zeichnet einen gestrichelten Kasten beliebiger Größe als neues
Betriebsmittel (`-A1`, mit Funktionstext und Artikeln wie jedes andere Betriebsmittel;
ausgewählt wird er an den Griffen seiner Ecken und Kanten in der Größe geändert, die Punkte
auf einer verschobenen Kante gehen mit), *Einfügen › Geräteanschlusspunkt* platziert seine Anschlüsse Klick für Klick. Ein Punkt,
der auf dem Umriss einer Box platziert wird, gehört zum Betriebsmittel der Box, führt
von der Kante weg, auf der er liegt, und wird fortlaufend nummeriert (1, 2, 3 …; auf
`13` folgt `14`); seine Bezeichnung (`L`, `N`, `PE`, `+24V`, …) wird in seinen
Eigenschaften bearbeitet. Jeder Punkt ist ein eigener Anschluss, anders als bei Klemmen:
Zwei Punkte einer Box werden durch die Box nie verbunden, sie erscheinen als
`-A1:L`, `-A1:N` in den Verbindungs- und Geräteanschlussberichten, und die Prüfung meldet
eine Bezeichnung, die an einem Betriebsmittel doppelt verwendet wird. Die Eigenschaften
eines Punkts nennen seine Gerätebox (eine andere Box weist ihn jenem Betriebsmittel zu);
ein Punkt abseits seiner Box zeigt sein Betriebsmittelkennzeichen, auf seiner Box zeigt
es die Box. Seine Bezeichnung lässt sich an jede Stelle ziehen und links, zentriert oder
rechts ausrichten. Die Eigenschaften einer Box legen ihre Breite und Höhe fest: Punkte
auf einer Kante, die sich bewegt, gehen mit, ihre Leitungen folgen. Verschieben, Drehen,
Kopieren, Ausschneiden, Löschen und Speichern als Makro nehmen eine Box mit ihren
Punkten; Kopien werden ein neues Betriebsmittel mit eigenen Punkten. Befehle:
`add_device_box`, `update_device_box`,
`add_device_connections` (mehrere in einem Abstand, Bezeichnungen angegeben oder
fortlaufend nummeriert), `update_device_connection`, `list_device_boxes`.

Eine Box kann auch ein anderswo platziertes Betriebsmittel fortsetzen: Man gibt ihr das
Kennzeichen des Betriebsmittels und wählt ihre *Rolle* in den Eigenschaften (`role` von
`add_device_box` und `update_device_box`). Eine *Erweiterung* fügt dem Betriebsmittel
Anschlusspunkte hinzu, für ein Betriebsmittel, das für eine Box zu groß ist, oder ein
Bibliothekssymbol, dem einige Anschlüsse fehlen. Ihre Punkte sind neue Anschlüsse, und
eine Bezeichnung, die das Betriebsmittel bereits hat, wird als doppelt verwendet
gemeldet. Eine *Anschlussansicht* zeigt einige Anschlusspunkte, die das Betriebsmittel
bereits hat, zum Beispiel nur die Versorgung einer SPS-Karte auf der Einspeisungsseite;
man hakt sie in den Eigenschaften an (`show_device_pins`) oder platziert Punkte mit
ihren Bezeichnungen. Ein Punkt auf einer Ansicht ist der Anschlusspunkt, den er zeigt:
Dort gezeichnete Leitungen gehören auf jeder Seite zum Potenzial dieses Punkts, Berichte
führen den Anschluss einmal auf, vom eigenen Punkt des Betriebsmittels aus, und die
Prüfung meldet die Ansicht eines Punkts, den das Betriebsmittel nicht hat. Keine der
beiden Rollen ist eine zweite Hauptfunktion. Die Box zeigt einen Querverweis auf das
Betriebsmittel und die Hauptfunktion des Betriebsmittels auf ihre Boxen; ohne das
Betriebsmittel kopiert, bleiben diese Boxen bei ihm. Eine Box mit einer Rolle, aber ohne
platziertes Betriebsmittel wird gemeldet.

## Strukturkennzeichen (IEC 81346)

Seiten tragen eine Funktion (`=A1`) und einen Ort
(`+CAB1`). Betriebsmittel, die auf einer Seite platziert werden, erhalten deren Struktur
(`=A1+CAB1-K1`); auf der Seite zeigen Kennzeichen und Querverweise nur, was von der
Seitenstruktur abweicht (EPLAN-Stil), Kennzeichen werden je Struktur nummeriert,
Kopieren / Einfügen verschiebt Betriebsmittel in die Zielstruktur, und das Ändern einer
Seitenstruktur kann ihre Betriebsmittel mitnehmen. Der Betriebsmittelnavigator gruppiert
nach Struktur; das Schriftfeld zeigt den vollständigen Seitennamen (`=A1+CAB1/3`).

**Strukturkästen** (*Einfügen › Strukturkasten*) geben einem Bereich einer Seite eine
eigene Funktion, einen eigenen Ort (oder Aufstellungsort, Produkt): ein Rechteck zeichnen
(ausgewählt an den Griffen seiner Ecken und Kanten in der Größe geändert) und in den
Eigenschaften die Aspekte einstellen, die es überschreibt; leere Aspekte
werden von der Seite oder einem umschließenden Kasten geerbt, verschachtelte Kästen
lösen zum innersten auf. Ein Betriebsmittel gehört zu dem Kasten, in dem der Einfügepunkt
seiner Hauptfunktion liegt: Es erhält die Struktur des Kastens (`=SYS+FIELD-S1` auf einer
Seite `=SYS+CAB1`), sein Kennzeichen auf der Seite lässt weg, was der Kasten zeigt, und
sein vollständiges Kennzeichen ist das, was der Navigator, die Nummerierung, die
Querverweise und die Berichte verwenden. Ein Aspekt eines Kennzeichens, der gleich der
Struktur um das Symbol ist, ist geerbt, jeder andere ist der eigene des Betriebsmittels:
Das Verschieben der Hauptfunktion in einen Kasten hinein oder aus ihm heraus oder das
Verschieben, Ändern der Größe, Ändern oder Löschen des Kastens benennt das Betriebsmittel
(alle seine Funktionen) in seinen geerbten Aspekten im selben Rückgängig-Schritt um und
behält seine eigenen; ein Kennzeichen, das bereits existiert, wird abgelehnt und
gemeldet, statt zwei Betriebsmittel zu verschmelzen. Die Symboleigenschaften zeigen,
woher jeder Aspekt kommt. Kästen werden mit ihren Betriebsmitteln kopiert, eingefügt und
in Makros gespeichert; die Prüfung
*Strukturkennzeichen* meldet Kästen, die sich überlappen, ohne dass einer im anderen
liegt, und Betriebsmittel in einem Kasten, deren Kennzeichen für einen Aspekt, den der
Kasten setzt, einen anderen Wert hat.
Befehle `add_structure_box`, `update_structure_box`, `list_structure_boxes`.

**Regionen** tun dasselbe mit einem Umriss beliebiger Form: einem Polygon mit mindestens
drei Ecken, das sich nicht selbst kreuzt. Ein Betriebsmittel, dessen Hauptfunktion darin
liegt, erhält die Aspekte, die die Region gibt, wie bei einem Strukturkasten; Regionen
und Kästen schachteln sich nach ihrer Geometrie, das innerste gewinnt (von zwei gleich
großen die Region; von zwei Regionen die zuerst hinzugefügte, von zwei Kästen der
zuletzt hinzugefügte), und das Schieben eines Betriebsmittels in eine Region hinein oder
heraus benennt es im selben Rückgängig-Schritt um. Eine Region gibt auch
Eigenschaftswerte: eine mit `inherit_from_region` definierte Benutzereigenschaft von
Betriebsmitteln, Funktionen, Klemmen oder SPS-Anschlüssen, die einen Wert je Objekt
erlaubt, erhält für ein Objekt ohne eigenen Wert den Wert der innersten umgebenden
Region, die einen hat (die Eigenschaften zeigen *Aus einer Region, die es enthält*);
diese Werte werden nicht an den Objekten gespeichert, sondern folgen daraus, wo sie
liegen. Regionen werden mit ihren Betriebsmitteln kopiert, eingefügt und in Makros und
Seitenvorlagen gespeichert. Eine Region hat einen Typ, den an `add_region` übergebenen
`kind` (standardmäßig `structure_box`); vorerst ordnet der Typ Regionen nur für die
Überlappungsprüfung, und jeder Typ gibt Strukturkennzeichen wie ein Strukturkasten. Die
Prüfung *Strukturkennzeichen* meldet Umrisse, die keine Region sind (weniger als drei
oder mehr als 1000 Ecken, eine Ecke, die keine Zahl ist oder mehr als 1000000 mm vom
Ursprung liegt, keine Fläche, Kanten, die sich kreuzen, berühren oder übereinander
laufen); Regionen, die sich überlappen, ohne dass eine in der anderen liegt, wenn sie
vom selben Typ sind, denselben Aspekt geben oder einen Wert derselben Eigenschaft geben;
Regionen, die einen Strukturkasten so überlappen, wenn beide denselben Aspekt setzen;
Betriebsmittel auf der gemeinsamen Kante zweier Regionen, die ihnen verschiedene Werte
geben; und Betriebsmittel in einer Region, deren Kennzeichen für einen Aspekt, den die
Region gibt, einen anderen Wert hat. *Einfügen › Region* zeichnet eine: ihre Ecken anklicken, den Umriss mit Doppelklick,
Enter oder Rechtsklick abschließen, dann Name, Typ, Kennzeichen und Werte in den
*Eigenschaften* festlegen; eine Region wird an ihrem Umriss angeklickt, und ihre Ecken
werden an ihren Griffen gezogen. Regionen werden am Bildschirm strichpunktiert umrandet
mit Name und Kennzeichen gezeichnet und fehlen in Ausdrucken und Exporten. Ein Projekt mit Regionen wird im
Dateiformat 10 geschrieben. Befehle `add_region`, `update_region`, `delete_region`,
`list_regions`, `get_regions_at`.

**Aspekte und Ebenen.** Neben Funktion und Ort können Seiten und Strukturkästen eine
funktionale Zuordnung (`==`), einen Aufstellungsort (`++`), einen sonstigen Aspekt
(`#`) und ein übergeordnetes Produkt (`-`) tragen, in der Reihenfolge eines
Kennzeichens `==PRD=A1++HALL1+CAB1#S1-U1-K1`; die *Strukturkennzeichenverwaltung*
legt fest, welche davon die Seiten verwenden. Ein Kennzeichen kann Ebenen haben, durch
einen Punkt getrennt (`=A1.P2`): Die Strukturkennzeichenverwaltung zeigt die
Kennzeichen als Baum, und der Betriebsmittelnavigator gruppiert die Betriebsmittel nach
den Ebenen. Das Umbenennen einer Ebene benennt auch die Ebenen darunter um. *Nach oben*
und *Nach unten* ändern den Platz eines Kennzeichens unter denen seiner Ebene (Befehl
`move_structure`, der auch die Codes eines Seitenaspekts ordnet): Die Reihenfolge wird mit
dem Projekt gespeichert, der Betriebsmittelnavigator folgt ihr sofort, die Seiten (und mit ihnen der Seitenbaum) bei *Seiten nach Kennzeichnung sortieren*;
nichts wird umnummeriert, und ein später in eine umgeordnete Ebene aufgenommenes Kennzeichen kommt an ihr Ende. Projekte,
die diese Aspekte oder Kennbuchstaben verwenden, werden im Dateiformat 3 geschrieben. Vorlagen beginnen die Struktur einer Maschine, einer
verfahrenstechnischen Anlage, einer Fertigungslinie, eines Energieversorgungssystems
oder eines Gebäudes mit Beispielkennzeichen.

**Kennbuchstaben.** *Strukturkennzeichenverwaltung › Kennbuchstaben* legt fest, wie die
Buchstaben der Betriebsmittelkennzeichen geschrieben werden: IEC 81346-2:2009 mit einem
Buchstaben (`-K1` Relais, `-Q1` Schütz) oder zwei Buchstaben (`-KF1`, `-QA1`), IEC
81346-2:2019 (`-SJ1` Taster) oder die ältere DIN 40719-2 (`-H1` Meldeleuchte). Neue
Betriebsmittel erhalten den Code ihrer Klasse (Relais, Schütz, Sicherung, Motor …): der
in der Eigenschaft *Kennbuchstabenklasse* des Betriebsmittels gewählten, sonst der des
Symbols seiner Hauptfunktion (ein Relais mit Hauptkontakten ist ein Schütz; ein
Benutzersymbol hat die im Symboleditor gewählte Klasse), sonst der der Produktgruppe
seines Artikels. Die Prüfung *Kennbuchstaben der Betriebsmittelkennzeichen* meldet
Kennzeichen, die nicht passen, und Klassen, die das Projekt nicht kennt, und
*Betriebsmittel umbenennen* benennt sie mit allen ihren Funktionen um (ein Kennzeichen,
das vergeben ist, erhält die nächste Nummer). Ohne Auswahl erhalten die Betriebsmittel
die Buchstaben ihrer Symbole, und nichts wird geprüft. Plugins fügen eigene Schemata
hinzu, auch mit eigenen Klassen.

*Kennbuchstaben der Klassen* unter der Auswahl listet jede Klasse mit den Buchstaben
ihrer Symbole und ihrem Kennbuchstaben, und dort lassen sich die Kennbuchstaben ändern:
Das Schema wird dann das eigene des Projekts (*Kennbuchstaben des Projekts*), ausgehend
von den Kennbuchstaben des zuvor gewählten Schemas; eine Klasse ohne Kennbuchstaben gibt
ihren Betriebsmitteln die Buchstaben ihrer Symbole. Eine Projektvorlage gibt die
Kennbuchstaben an jedes daraus erstellte Projekt weiter, so behält ein Unternehmen seine
Buchstaben (`-QA1` Schütz, `-KF1` Relais, `-TB1` Netzteil) in seiner Vorlage. Bereits
platzierte Betriebsmittel und mit Seiten oder Makros aus anderen Projekten kopierte
Betriebsmittel behalten ihre Kennzeichen, bis sie umbenannt werden. Kommandozeile:
`letter_schemes`, `list_letter_classes`, `list_letter_codes`, `set_letter_code`,
`renumber_devices --letter_codes`.

**Typen.** Der Typaspekt der IEC 81346-1:2022 (`%`) ist der in der Eigenschaft
*Typkennzeichen (%)* eines Betriebsmittels gesetzte Typ, sonst die Typnummer seines
Artikels: Der Betriebsmittelnavigator gruppiert die Betriebsmittel danach, und die
Betriebsmittelliste zeigt ihn, sobald ein Betriebsmittel einen eigenen Typ hat. Befehl
`list_type_designations`.

**Weitere Kennzeichen.** Ein Objekt kann mehrere Referenzkennzeichen haben, eines in
jeder Struktur, zu der es gehört. Ein Betriebsmittel behält sein Kennzeichen und erhält
die weiteren in seiner Eigenschaft *Weitere Referenzkennzeichen*, eines pro Zeile
(`=B2-K5`, oder `=B2`, wo es seinen Namen behält): Der Betriebsmittelnavigator zeigt es
auch in diesen Strukturen und findet es über sie, die Betriebsmittelliste zeigt sie,
das Umbenennen eines Kennzeichens benennt sie mit um, und die Prüfung meldet nicht
definierte Kennzeichen in ihnen, fehlerhafte Kennzeichen und solche, die das
Kennzeichen eines anderen Betriebsmittels sind.

**Dokumentart (`&`, IEC 61355).** Seiten können zusätzlich eine Dokumentart tragen, den
vierten Teil der Seitenkennzeichnung (`=F1+MC&EFS/3`): eingeschaltet mit *Dokumentart &*
in der Strukturkennzeichenverwaltung, wo auch ihre Codes festgelegt werden, eingegeben
oder aus einer Vorlage (*Dokumentarten IEC 61355-1 (DCC, Beispiele)*); ihre Reihenfolge
ist die Reihenfolge der Seiten. Jede Klassifikation ist möglich, DCC nach IEC 61355-1,
ICC nach IEC/ISO 81355-1 oder eine Kundenliste: die Codes sind Projektdaten. In den
Seiteneigenschaften wird die Dokumentart einer Seite gesetzt. Betriebsmittel erben sie
nicht: sie benennt die Seite in Querverweisen, PDF-Lesezeichen, Seitenauswahlen (`&EFS`
wählt alle ihre Seiten) und Schriftfeldern (`{page.document}`,
`{page.document.description}`, `{page.designation}`). Der *Seitenbaum* der
Strukturkennzeichenverwaltung legt die Ebenen der nach Struktur gruppierten Seiten fest
(z. B. `=` → `+` → `&`), für den Navigator, die Webseite des Projektservers, die
PDF-Lesezeichen und das Inhaltsverzeichnis (eine Spalte je Ebene); Seitennummern können
je Kennzeichnung zählen, sodass `&EFS/1` und `&EMA/1` beide existieren, und *Seiten nach
Kennzeichnung sortieren* ordnet die Seiten danach. Befehle: `define_structure` (Aspekt `document`),
`set_page --document`, `set_page_tree`, `sort_pages`.

## Mitlaufende Querverweise

Kontakte zeigen, wo ihre Spule ist (`/3.4`), Spulen zeigen einen
Kontaktspiegel mit allen Kontakten und deren Orten, Unterbrechungspunkte verweisen auf
ihre Gegenstücke auf anderen Seiten. *Verbindungen › Querverweise…* legt das Format fest
(Präfix, Trennzeichen, Zeile, Zeilentrennzeichen: `/3.4`, `3-4`, `/3.4.B`, `/3.4B`), wann die Struktur der Zielseite
gezeigt wird (wenn sie abweicht, immer, nie), wie die Zielseite genannt wird (mit vollem
Namen oder nur mit ihrer Nummer im Abschnitt, wenn sie im Abschnitt der Seite mit dem
Verweis liegt: `/19.4` statt `/1.4.19.4` auf Seite `1.4.14`), worauf Unterbrechungspunkte verweisen (alle anderen Punkte, Stern vom ersten
Punkt aus, Paare in Schaltplanreihenfolge oder eine Kette von Seite zu Seite; die Prüfung
meldet einen Punkt ohne Partner) und ob Spulen einen Kontaktspiegel zeichnen. Befehl:
`set_cross_references`. Ortslisten (Auswertungen, die SPS-Übersicht, Klemmenleisten)
nennen immer die volle Seite, ebenso ein Verweis, dessen kurzer Name auch der volle Name
einer anderen Seite ist (eine Seite `19` ohne Abschnitt neben `1.4.19`). *Standard für
neue Projekte* unter der Seiteneinstellung ist eine Benutzereinstellung: die
Seitennennung der Projekte, die mit *Neues Projekt* angelegt werden (eine Projektvorlage
bringt ihre eigene mit).

SPS-Ein- und -Ausgänge verweisen auf die Hauptfunktion ihrer Karte, die SPS-Box oder
Black Box mit demselben Kennzeichen (`/2.1`), und diese Hauptfunktion listet sie auf,
wie eine Hauptfunktion ihre Kontakte; Punkte ohne eine solche Box verweisen auf
nichts.

Eine Hauptfunktion führt ihre Hilfskontakte, und ihr Kontaktspiegel zeigt sie, in der
Reihenfolge der Gerätedefinition auf: zuerst die Kontakte, die die Funktionsschablonen
ihrer Artikel festlegen, in deren Reihenfolge, dann die übrigen nach
Anschlussbezeichnung, numerische zuerst (`13` vor `43`), dann die anderen (weniger
Zeichen zuerst: `A1` vor `11a`), dann die ohne; gleiche in Schaltplanreihenfolge. *Nur
den ersten Querverweis je Darstellungsart anzeigen* lässt einen Kontakt nur die erste
von mehreren Hauptfunktionen seines Geräts nennen und eine Hauptfunktion nur ihre
erste Gerätebox, statt der Liste. Eine Funktion außerhalb des Plotrahmens wird nur mit
ihrer Seite genannt (`/3`); die Querverweise an ihr zeigen weiter Seite und Spalte der
Funktionen innerhalb. *Querverweise* in der *Eigenschaftsplatzierung* einer Funktion
und im Reiter *Betriebsmittel* eines Geräts schaltet die Querverweise: *Automatisch*
wie bisher gezeichnet, *Nie* keine, *Immer* auch die, die eine Funktion desselben
Geräts direkt daneben schon zeigt; eine Funktion ohne eigenen Wert übernimmt den ihres
Geräts (die Eigenschaften `function.xref_display` und
`device.xref_display`, die auch einen Wert der Funktionsdefinition oder des Projekts
übernehmen). *Nie* lässt auch den Kontaktspiegel einer Hauptfunktion und den
Querverweis eines Unterbrechungspunkts weg. Befehle: `set_cross_references --first_only`,
`set_properties`.

Spulen und Motorschutzrelais zeichnen ihren Kontaktspiegel unter dem Symbol, rechts
seiner Anschlusspunkte, so dass er die Leiter aller Pole frei lässt. *Kontaktspiegel von
Spulen und Motorschutzrelais* schaltet ihn ab; *Auch für andere Geräte mit
Hilfskontakten* gibt Motorschutzschaltern, Leistungsschaltern und den anderen
Hauptfunktionen auch einen, der ihre Kontakte auflistet. *Unter dem Symbol* oder *Unten
auf der Seite* legt fest, wo er steht; ein Symbol kann in der *Eigenschaftsplatzierung*
einen eigenen Platz haben, und Ziehen am Kontaktspiegel eines markierten Symbols
platziert ihn von Hand (*Zurücksetzen* bringt ihn zurück). *Kontakte mit
Anschlusspunkten* zeichnet eine Zeile je Kontakt mit seinen Anschlusspunkten und seinem
Querverweis und eine Zeile mit dem
eigenen Symbol für eine Hilfsfunktion, die kein Kontakt ist (ein Arbeitsstromauslöser, ein
Motorantrieb), die das Kreuz dem Kennzeichenblock überlässt; *Kreuz mit Querverweisen* zeichnet stattdessen das klassische Kreuz: ein
Schließer und ein Öffner über einer Linie (die Hauptkontakte links davon, wenn es welche
gibt) und darunter die Querverweise der Kontakte in ihren Spalten, einen Wechsler in
beiden. Befehle:
`set_cross_references --contact_image_place --contact_image_form`, `place_contact_image`.

In einer Kette verweist ein abgehender Unterbrechungspunkt (sein Pfeil zeigt nach rechts
oder unten) nur auf die ankommenden Punkte der nächsten Seite mit demselben Namen, ein
ankommender Punkt (Pfeil nach links oder oben) nur auf die abgehenden Punkte der vorigen
solchen Seite: ein `+24V` über viele Seiten zeigt die nächste und die vorige Seite statt
einer langen Liste. Kommt der Leiter auf der nächsten Seite an mehreren Punkten an, nennt
der abgehende Punkt sie alle, und jeder verweist auf ihn zurück. Die erste Seite verweist
weiter, die letzte zurück; Punkte auf nur einer Seite verweisen aufeinander.

Der Text des Querverweises ist ein Muster mit Platzhaltern, *Querverweistext* im
selben Dialog: `{ref}` der Querverweis wie oben (Standard), `{page}` und `{column}` des
Gegenstücks, `{label}` sein Name, `{device}` das Kennzeichen des Betriebsmittels, das
der Leiter vom Gegenstück aus zuerst erreicht (eine Klemme, ein Steckerpin oder ein
Anschluss eines Betriebsmittels auf dessen Seite), `{device.short}` dieses Kennzeichen
ohne die Struktur, die der des Punkts gleicht, `{pin}` sein Anschluss (`A1`, die Klemme
`3@2`, mit ihrem Anschluss `1:a`). `{device.short}:{pin} {ref}` zeigt
`-XD1:1:a /3.2`. Ein Platzhalter ohne Wert nimmt den Text bis zum nächsten mit, sodass
ein Punkt, dessen Leiter kein Betriebsmittel erreicht, nur `/3.2` zeigt. Ein
Unterbrechungspunkt kann in seiner Eigenschaft *Querverweistext* einen eigenen Text
haben. Befehl: `set_cross_references --interruption_text`.

Der Name und der Querverweis eines Unterbrechungspunkts folgen dem Pfeil: bei
waagerechten Punkten der Name über und der Querverweis unter dem Leiter, am
Anschlusspunkt endend, sodass sie am Seitenrand innerhalb der Seite bleiben; bei
senkrechten Punkten neben dem Pfeil (Querverweis unter dem Namen). *Darstellung* in den
Eigenschaften setzt sie stattdessen über, unter, links oder rechts vom Pfeil, für alle
ausgewählten Punkte auf einmal (rechts von einem Pfeil nach rechts: in einer Zeile
hinter seiner Spitze, für Leiter im Abstand von 4 mm); ist ein Punkt
ausgewählt, lässt sich jeder Text für sich ziehen, ohne das Symbol zu verschieben, und
die Schaltfläche zum Zurücksetzen kehrt zur automatischen Platzierung zurück. Die Plätze
werden mit dem Projekt gespeichert und von den PDF-, SVG- und DXF-Exporten verwendet;
der Querverweis bleibt ein Link auf seine Seite.
Befehl: `place_interruption_texts`.

Die Texte können aufrecht stehen, wie auf Zeichnungen, in denen die Punkte an den Enden
senkrechter Leiter entlang des Leiters beschriftet sind. *An senkrechtem Leiter entlang
drehen* in den Eigenschaften macht das bei einem senkrechten Punkt (bei waagerechten
Punkten ist das Feld abgeschaltet, ihre Texte laufen schon entlang des Leiters): Name und
Querverweis in einer Zeile rechts des Leiters, von unten nach oben gelesen und vom
Anschlusspunkt aus zurücklaufend. Das Drehen stellt die Lage auf automatisch und verwirft
von Hand platzierte Texte; wer danach eine andere Lage wählt, nimmt die Drehung zurück.
Ein von Hand platzierter Text hat einen eigenen Winkel in Grad, gegen den Uhrzeigersinn
auf der Seite (90: von unten nach oben), der sich beim Drehen oder Spiegeln des Symbols
nicht ändert und den das Ziehen beibehält. Der Befehl kennt `along` (true oder false;
es verlangt die Lage `auto`, eine andere mitgegebene Lage wird abgelehnt, ebenso ein
waagerechter Punkt) sowie `label_angle` und `xref_angle`: ohne Versatz legen 90 oder 270
an einem senkrechten Punkt den Text wie `along` entlang des Leiters (von unten nach oben
oder von oben nach unten), jeder andere Winkel dreht den Text um seinen aktuellen
Ankerpunkt, dann auch die Versätze (`label_x`, `label_y`, `xref_x`, `xref_y`) angeben.
Die Antwort zeigt den Winkel jedes Textes und ob die Punkte gedreht sind. Ältere Projekte
laden unverändert: ein Text ohne Winkel ist waagerecht.

Im Editor folgt Strg + Klick einem Querverweis (die Taste, die Links öffnet,
*Datei › Einstellungen › Tasten und Gesten*): die genannte Seite wird geöffnet, bei
einem Unterbrechungspunkt wird seine Gegenstelle markiert und in die Mitte geholt. Solange die
Taste gedrückt ist, zeigt der Mauszeiger über einem Querverweis eine Hand.

## Verbindungen / Potenziale

Leitungen, T-Abzweige (mit Verbindungspunkten), Klemmen,
Potenzialanschlusspunkte (L1, N, PE, +24V, …) und Unterbrechungspunkte werden
seitenübergreifend zu Netzen ausgewertet. Das Auswählen einer Leitung hebt ihr ganzes
Potenzial hervor.

## Bearbeiten

Auswählen / Fensterauswahl / Verschieben mit Leitungen, die folgen und rechtwinklig
bleiben, Drehen, Spiegeln, Kopieren / Ausschneiden / Einfügen (über die Zwischenablage,
Betriebsmittel erhalten neue Kennzeichen; auf einer anderen Seite an den Koordinaten, von
denen kopiert wurde, auf der eigenen Seite am Mauszeiger), Rückgängig / Wiederholen, Texte, Fangen am
Raster, Verschieben und Zoomen. Eine Leitung, die an etwas hängt, das sich bewegt,
behält ihre Richtung: Eine Ecke oder ein Abzweig an ihrem fernen Ende gleitet dort an der
Leitung entlang (ein Abzweig auf einer Schiene bleibt auf der Schiene), sonst erhält die
Leitung einen Versatz oder einen Weg um das, was im Weg ist, und eine Leitung, die nicht
rechtwinklig werden kann, ohne eine andere Verbindung zu berühren, bleibt schräg.
Verbindungsdefinitionspunkte und Kabeldefinitionslinien bleiben auf ihren Leitungen,
sofern sie nicht selbst verschoben werden; eine Linie, die nicht genau über ihren
Leitungen bleiben kann, bleibt, wo sie ist. Mit *Verbindungen verschobener Elemente neu
verlegen* (*Verbindungen › Leitungskreuzungen…*, standardmäßig aus) wird eine solche
Leitung zusammen mit den Ecken nach ihr neu verlegt, bis zum nächsten Anschlusspunkt,
Abzweig oder zur nächsten Verzweigung, auf dem Weg des geringsten Gewichts: ihre Länge in
Rasterschritten, 1,2 je Knick und 1,5 je gekreuzter Leitung; eine Verbindung ohne solchen
Weg wird wie zuvor rechtwinklig gemacht. *Je Linie eine Warnung auflisten, statt
verschobene Geräte neu zu verbinden* im selben Dialog zeigt, von welcher Ebene sein Wert
stammt; *Auf die Ebene darüber zurücksetzen* entfernt den Wert des Projekts und *Als
meine Vorgabe verwenden* schreibt ihn in die Einstellungsdatei des Benutzers, die jedes
Projekt ohne eigenen Wert übernimmt.

Auch eine verschobene Leitung bleibt verbunden: Ihr Ende an einem Anschlusspunkt eines
Symbols, das bleibt, erhält ein neues Stück von diesem Punkt aus (stattdessen einen
Versatz, wo das Stück einen anderen Anschlusspunkt oder eine andere Leitung berühren
würde), ihr Ende auf einer durchlaufenden Leitung gleitet an dieser Leitung entlang, und
andere Leitungen an dem Punkt bleiben dort; eine gerade Leitung behält ihre Richtung und
landet dort, wohin sie gezogen wurde, eine an beiden Enden gehaltene Leitung bewegt sich
nicht längs zu sich selbst. Abgänge von einer verschobenen Schiene folgen ihr nur quer
zur Schiene, sie behalten also ihren Platz, wenn die Schiene längs zu sich selbst
verschoben wird. *Bearbeiten › Verbindungen halten* (standardmäßig ein) schaltet dies
zusammen mit dem Dehnen angehängter Leitungen ab, sodass sich die Auswahl allein bewegt
und ihre Verbindungen verlässt; das Halten von Alt beim Beginn eines Ziehens kehrt die
Einstellung für dieses Ziehen um. Um ein Ende zu lösen, die Leitung auswählen und den
quadratischen Griff an diesem Ende ziehen: Nur dieses Ende bewegt sich, es verbindet sich
mit dem, worauf es abgelegt wird, und die Leitung bleibt rechtwinklig. Befehle:
`move_items` (`keep_connections`), `move_wire_end`.

Bearbeitungshilfen: *Bearbeiten › Objektfang* hat sechs Schalter (Endpunkt, Mittelpunkt, Schnittpunkt, Zentrum, Senkrecht, Tangente) und zeigt eine Markierung am gefangenen Punkt; Senkrecht und Tangente gehen vom letzten Punkt aus; Rastergrößen 1, 2, 4, 8 und 16 mm (Ansicht), die eine Schaltplan-, Übersichts- oder Grafikseite mit *Auf dieser Seite behalten* oder der Zeile *Raster* der Seiteneigenschaften als eigene behält (`set_page --grid`); auf einer solchen Seite ändert das Menü *Rastergröße* die Größe der Seite, eine Änderung, die *Rückgängig* zurücknimmt und die eine freigegebene Seite ablehnt;
Anschlusspunkte und Leitungsenden abseits dieses Rasters (importierte Zeichnungen,
Geräteboxen beliebiger Größe) fügen unsichtbare Rasterlinien durch sie hinzu, sodass der
Mauszeiger dort an ihnen fängt, wo sie näher sind als das Raster, Leitungen an solchen
Punkten beginnen können und sich Dinge mit solchen Leitungen verbinden lassen; ein
Symbol, das platziert oder verschoben wird, fängt von seinen eigenen Anschlusspunkten aus
(und eine verschobene Leitung von ihren Enden), sodass sie auf solchen Linien landen und
Autoverbinden sie
verbindet; ein
Koordinatenfeld in der Statusleiste (`x y` vom Basispunkt oder `@dx dy` relativ zum letzten
Punkt, `@Länge<Winkel` in Grad, die Eingabetaste wirkt wie ein Klick des aktuellen Werkzeugs, im leeren Feld beendet sie die Form); *Start ›
Ausrichten* (Kanten oder Mitten), *Verteilen* (gleichmäßig, horizontal oder vertikal),
*Auswahl verschieben um…* und *Mehrfach kopieren…* (n Kopien in festem Abstand, neue
Kennzeichen und Klemmennummern);
angehängte Leitungsenden folgen. Befehle: `align_items`, `distribute_items`, `copy_items`.
*Start › In den Vordergrund* und *In den Hintergrund* zeichnen die ausgewählten Symbole,
Texte, Bilder und Formen über oder unter die anderen ihrer Art (Befehle `bring_to_front`,
`send_to_back`).

**Koordinaten** (*Bearbeiten › Koordinaten*): *Koordinaten eingeben…* (F8) öffnet ein
kleines Fenster, während ein Werkzeug zum Platzieren oder Zeichnen oder *Basispunkt
setzen* auf der bearbeiteten Seite auf einen Punkt wartet: `x y` und `Länge<Winkel` gehen
vom Basispunkt aus, `@dx dy` und `@Länge<Winkel` vom letzten Punkt und `!x y` vom Ursprung
der Seite (immer mm, auch wenn die Statusleiste in Rastereinheiten zählt; Grad gegen den
Uhrzeigersinn). Leerzeichen, Komma oder Semikolon trennen x und y, Dezimalstellen stehen
daher nach einem Punkt: `12.5 7.5`. Jeder eingegebene Punkt wirkt wie ein Klick, und das
Fenster bleibt offen, solange das Werkzeug auf den nächsten wartet. Enter im leeren Feld
beendet eine Leitung, Polylinie oder ein Polygon; Esc bricht zuerst das Setzen des
Basispunkts oder die gezeichnete Leitung oder Form ab, wie auf der Seite, und schließt das
Fenster erst, wenn nichts mehr abzubrechen ist. Das Fenster schließt sich, wenn das
Werkzeug endet, nach einem mit dem Auswahlwerkzeug eingegebenen Basispunkt und wenn ein
anderes Dokument bearbeitet wird. *Basispunkt setzen* (aktiv, solange es wartet; ein
anderes Werkzeug oder Dokument beendet es) nimmt den nächsten Klick oder eingegebenen
Punkt als Basispunkt des Seitenbereichs, auf der Seite durch ein Kreuz im Kreis markiert
(ein eingegebenes `x y` geht vom zuvor gezeigten Basispunkt aus, wie die Statusleiste
zählte; `!x y` ist ein Punkt der Seite). Ein Seitenbereich hat einen Basispunkt: auf einer
anderen Seite gesetzt, wandert er dorthin, und ein zweiter Seitenbereich hat seinen
eigenen. Die Statusleiste zeigt die Position des Cursors auf dieser Seite dann relativ zu
ihm, mit Δ markiert, bis *Basispunkt zurücksetzen*. *Koordinaten in Rastereinheiten*
zählt die Koordinaten der Statusleiste in Rasterschritten, markiert mit × und der
Rastergröße. *Schrittweite* ist der Schritt der Pfeiltasten, die die Auswahl oder den Tastaturcursor verschieben:
die Rastergröße, sofern keine andere gewählt ist. Basispunkt, Schrittweite und
Rastereinheiten gehören wie der Zoom zum Editor und werden nicht im Projekt gespeichert;
Öffnen oder Anlegen eines Projekts vergisst den Basispunkt. F8 und das Fenster wirken für
eine Seite im Hauptfenster und sind aus, solange die bearbeitete Seite in einem eigenen
Fenster ist; dort dient das Koordinatenfeld der Statusleiste.

**Tastaturcursor** (*Bearbeiten › Koordinaten › Tastaturcursor*, F9): ein Punkt auf der
Seite, den die Tasten bewegen, gezeichnet als Quadrat mit vier Armen, unterscheidbar vom
Fadenkreuz des Mauszeigers. Die Pfeiltasten bewegen ihn um die Schrittweite. Ist etwas
ausgewählt und der Cursor ausgeblendet, verschieben sie wie bisher die Auswahl; sonst
zeigt die erste Pfeiltaste den Cursor am Mauszeiger (sonst am letzten Punkt oder in der
Mitte der Seite), auf den Schritten der Schrittweite ab dem Basispunkt. Umschalt mit
einer Pfeiltaste springt zum nächsten Einfüge- oder Elementpunkt in diese Richtung:
Einfüge- und Anschlusspunkte von Symbolen, Verbindungspunkte, Verbindungsenden, Texte und
die Punkte von Formen, zuerst der nächste innerhalb von 45 Grad zur Richtung (Alt mit
einer Pfeiltaste bleibt *Ansicht zurück* und *Ansicht vorwärts*). Eingabe klickt am
Cursor mit dem aktiven Werkzeug: Sie wählt aus, platziert ein Symbol oder einen Text oder
fügt einer Verbindung oder Form einen Punkt hinzu; Eingabe noch einmal auf dem zuletzt
gesetzten Punkt beendet die Verbindung, Polylinie oder das Polygon. Die Statusleiste
zeigt die Position des Cursors relativ zum Basispunkt, und die Ansicht folgt dem Cursor,
wenn er den Seitenbereich verlässt. Die Maus über der Seite zu bewegen oder zu drücken
gibt die Seite an den Mauszeiger zurück; F9 zeigt oder verbirgt den Cursor. Die Tasten
bleiben bei einem Textfeld, das die Tastatur hat; sie lassen sich unter *Datei ›
Einstellungen › Tasten und Gesten* ändern.

## Texte

Freie Texte mit Drehung (0 … 359°, z. B. aufwärts lesend entlang einer
Klemmenleiste), Ausrichtung links / zentriert / rechts, einem vertikalen Anker,
Zeilenumbruch bei einer festgelegten Breite, einem Breitenfaktor der Buchstaben (0,8:
Engschrift; so gezeichnet auf dem Bildschirm und in den SVG-, PDF- und DXF- /
DWG-Exporten), fett / kursiv / unterstrichen, einer Umrandung und einem deckenden
Hintergrund sowie einem Hyperlink
(Strg + Klick öffnet ihn; anklickbar im PDF- und SVG-Export). Ein Doppelklick auf einen
freien Text bearbeitet ihn auf der Seite: Eingabe oder ein Klick daneben übernimmt den Text
(ein Rückgängig-Schritt), Umschalt + Eingabe bricht die Zeile um, Esc lässt ihn, wie er war.
**Sondertexte** zeigen
Projekt- und Seiteneigenschaften an beliebiger Stelle einer Seite: Platzhalter wie
`{page}`, `{project}` oder `{prop:Name}` (dieselben wie in Schriftfeldern, Einfügen ›
Sondertext) werden ausgefüllt, wenn die Seite gezeichnet wird. Ein
**Pfad-Funktionstext** (Einfügen › Pfad-Funktionstext) ist der Funktionstext aller
Funktionen in seiner Spalte, die keinen eigenen haben; die Betriebsmittelliste, der
Klemmen-, Stecker- und SPS-Plan verwenden ihn. Texte drehen sich mit einer gedrehten
Auswahl; der DXF- / DWG-Import behält Textdrehung und -ausrichtung. Befehlszeile /
MCP: `add_text`, `update_text`.

## Schaltplangrafik

Linien, Rechtecke, Kreise, Ellipsen, Bögen, Kreissektoren (*Einfügen › Grafik › Kreissektor*:
Mittelpunkt, Startpunkt und Endpunkt, durch die beiden Radien geschlossen), Polylinien,
Polygone, Splines (*Einfügen › Grafik › Spline*: eine glatte Kurve durch die angeklickten
Punkte, eine zentripetale Catmull-Rom-Kurve, offen oder mit *Geschlossene Kurve* in ihren
Eigenschaften geschlossen; Bézierkurven im PDF- und SVG-Export, eine Polylinie entlang der
Kurve im DXF- und DWG-Export) (Breite, Farbe, gestrichelt, gefüllt), Bemaßungen (ausgerichtet / horizontal /
vertikal, Maßstab, Einheit), PNG- / JPEG-Bilder (auch im PDF- und SVG-Export). **Ebenen**
(Navigator › Ebenen): sichtbar, gesperrt, gedruckt, Farbe, Linienart, Linienstärke, Texthöhe,
fett / kursiv, Transparenz und Plotstil-Name; neue Elemente kommen auf die Standardebene ihrer Art;
DXF- / DWG-Export je Ebene. *Nach oben* und *Nach unten* ändern die Reihenfolge der Liste (Befehl
`move_layer`; Umbenennen und Löschen sind `rename_layer` und `remove_layer`); die Reihenfolge dient
nur der Anzeige und ändert nicht, was obenauf gezeichnet wird.
*Exportieren…* und *Importieren…* des Ebenen-Bereichs tragen die Ebenen mit ihren
Einstellungen als Einstellungsschema in andere Projekte (das ganze Schema trägt sie auch).

**Pfeilenden:** Linien, Bögen, Polylinien und offene Splines tragen eine Pfeilspitze an
ihrem Anfang und an ihrem Ende (*Pfeil am Anfang* und *Pfeil am Ende* in ihren
Eigenschaften: kein Pfeil, offener, geschlossener oder gefüllter Pfeil; Kommandozeile / MCP:
`set_shape_arrows`). Die Spitze wächst mit der Linienbreite (2,5 mm lang, das Zehnfache der
Breite breiterer Linien), folgt einer Kurve und wird auf dem Bildschirm und im PDF-, SVG-
und DXF- / DWG-Export gleich gezeichnet; die Linie endet an der Basis einer geschlossenen
oder gefüllten Spitze.

**Linientypen:** neben den eingebauten durchgezogenen, gestrichelten, Strichpunkt-,
punktierten und Strich-Punkt-Punkt-Linien hat ein Projekt eine **Linientyptabelle**
(Fenster Ebenen, *Linientypen*; Kommandozeile / MCP: `list_line_types`, `set_line_type`,
`remove_line_type`). Ein Eintrag hat ein Muster in mm (über 0 ein Strich, unter 0 eine
Lücke, 0 ein Punkt, z. B. `6 -1.2 0.4 -1.2`), eine Musterlänge, die es streckt, einen
Farbindex (AutoCAD-Farbe 1 bis 255) für die Linien ohne eigene Farbe und eine Projektion:
an jeder Ecke neu oder durchlaufend über den ganzen Umriss (Kurven laufen immer durch).
Eine Form erhält einen Linientyp und ihre eigene Musterlänge in ihren Eigenschaften
(*Linientyp*, *Musterlänge*; `set_shape_line_type`), eine Ebene im Fenster Ebenen
(`set_layer_line_type`). Die Muster werden als Striche gezeichnet, auf dem Bildschirm und im
PDF-, SVG- und DXF- / DWG-Export gleich. Projekte ohne die Tabelle werden wie bisher
geschrieben; ältere Versionen zeichnen eine solche Linie gestrichelt.

**Segmenttabelle:** Die Eigenschaften einer Linie, Polylinie, eines Polygons, Splines,
Rechtecks, Kreises, einer Ellipse, eines Bogens oder Kreissektors listen ihre Punkte mit
ihren Koordinaten (vom Basispunkt der Seite, wenn einer gesetzt ist) und die geraden
Abschnitte dazwischen mit Länge und Winkel auf, alle eingebbar: Eine eingegebene Länge oder
ein Winkel verschiebt den Endpunkt seines Abschnitts, die Mitte verschiebt die ganze Form,
eine Ecke eines Rechtecks behält die gegenüberliegende Ecke. Punkte von Polylinien,
Polygonen und Splines werden in der Mitte eines Abschnitts eingefügt und dort entfernt.
Bögen und Kreissektoren erhalten einen eingegebenen *Startwinkel* und *Endwinkel*; Winkel
zählen gegen den Uhrzeigersinn ab 0 nach rechts. Kommandozeile / MCP:
`get_shape_segments`, `set_shape_point`, `set_shape_segment`, `set_arc_angles`,
`insert_shape_point` und `remove_shape_point`.

Ein ausgewähltes Element zeigt **Griffe**, die beim Ziehen seine Größe oder Form ändern,
im Raster: die Ecken und Kantenmitten von Rechtecken, Ellipsen, Strukturkästen und
Geräteboxen, die Ecken von Bildern (das Seitenverhältnis bleibt), die Enden und Eckpunkte
von Linien, Polylinien, Polygonen und Bemaßungen, die Punkte, durch die ein Spline läuft, vier Punkte eines Kreises für seinen
Radius und beide Enden eines Bogens oder Kreissektors. Ein runder **Drehgriff** über einer ausgewählten
Form, einem Bild oder einem Text dreht es um seine Mitte, in Schritten von 15° (1° mit
gehaltener Alt-Taste), der Winkel steht neben dem Mauszeiger; Rechtecke, Ellipsen und
Bilder behalten den Winkel (*Drehung* in ihren Eigenschaften) und ihre Griffe folgen ihm,
die übrigen Formen drehen ihre Punkte. Die Eigenschaften einer Form zeigen ihre Größe:
Breite und Höhe von Rechtecken und Ellipsen, die Länge von Linien und der Radius von
Kreisen, Bögen und Kreissektoren lassen sich eintippen, Größe und Umrisslänge der übrigen werden angezeigt. Der
**Maßstab** einer Seite (Seiteneigenschaften, `set_page scale`, 1 : 50 ist 50) ist die
reale Länge je Millimeter auf der Seite: die Größen von Formen werden darin angezeigt und
neue Bemaßungen messen darin, für einfache maßstäbliche Aufstellungspläne und Grundrisse.

Kommandozeile / MCP: `add_shape` zeichnet eine Linie, ein Rechteck, einen Kreis, eine
Ellipse, einen Bogen, einen Kreissektor, eine Polylinie oder ein Polygon mit seinen Punkten,
Linienart (durchgezogen oder gestrichelt), Linienstärke, Farbe, Füllung und Ebene und gibt
die ID zurück; `update_shape` ändert Punkte und Stift. `spline` macht aus einer Polylinie
oder einem Polygon die glatte Kurve durch die Punkte. Strichpunktiert zeichnet eine Form
auf einer Ebene dieser Linienart.

## Leitungskreuzungen und T-Verbindungen

Leitungen, die sich ohne Verbindung kreuzen, werden als einfache Kreuzung gezeichnet,
oder die senkrechte (oder waagerechte) Leitung springt mit einem **Bogen**, einer
eckigen **Brücke** oder einem **Abstand** über die andere; dicht beieinanderliegende
Sprünge auf einer Leitung werden zu einem. T-Verbindungen zeigen einen **Punkt**, einen
**großen Punkt** oder **keinen Punkt** (ein einfaches T); eine Verbindung von vier oder
mehr Leitungen behält ihren Punkt immer, damit sie nie wie eine Kreuzung aussieht.
*Verbindungen › Leitungskreuzungen…* stellt beides mit einer Vorschau ein; die
Einstellung wird mit dem Projekt und in Einstellungsschemata gespeichert und gilt für die
Zeichenfläche und den PDF-, SVG- und DXF-Export gleichermaßen. Befehlszeile / MCP:
`wire_settings` (`jump`: none, arc, bridge, gap; `jump_wire`: vertical, horizontal;
`tee`: dot, large_dot, none; `reroute`; `source_by`: placement, tag_order). Derselbe
Dialog legt fest, welches Ende einer Verbindung ihre Quelle ist ([Quelle und
Ziel](connections.md#quelle-und-ziel)).

Eine Leitung, die am Anschluss eines Betriebsmittels endet, gehört zu diesem Anschluss:
Eine Leitung, die über den Anschluss hinwegläuft, ist dort nicht verbunden (keine
T-Verbindung, kein Punkt), es sei denn, ein Verbindungssymbol verbindet sie. Eine
Leitung, die von einer Klemme ausgeht, deren Anschluss auf einer durchlaufenden Leitung
liegt, bleibt also von dieser Leitung getrennt.

## Verlegung

Autoverbinden zeichnet Leitungen zwischen einander zugewandten freien
Anschlusspunkten, wenn Symbole platziert oder verschoben werden; während ein Symbol mit
der Maus platziert oder verschoben wird, zeigen schwache
gepunktete Linien die Leitungen, die es zeichnen würde; das Leitungswerkzeug kann um
Symbole und andere Leitungen herum verlegen
(A); Leitungsstücke in einer Linie lassen sich zusammenfassen. Auch als Befehle `route` /
`autoconnect`.

## Eigenschaftsplatzierung

Den Kennzeichenblock eines ausgewählten Symbols ziehen; weitere
Betriebsmitteleigenschaften (Beschreibung, Artikel- / Typnummer, Hersteller, Bezeichnung,
Anschlusspunkte, Struktur) daneben platzieren.

Anschlussbezeichnungen werden neben der Zuleitung ihres Anschlusspunkts platziert, an ihr
entlang, auf ihre andere Seite oder nach außen neben die Leitung verschoben, wo die
Grafik des Symbols, Leitungen, benachbarte Symbole oder die anderen Texte des Symbols im
Weg sind. Eine Bezeichnung eines ausgewählten Symbols ziehen, um sie von Hand zu
platzieren, oder in *Eigenschaftsplatzierung* für jede links, rechts, oben oder unten
wählen; *Zurücksetzen* stellt die automatische Platzierung wieder her. Die Platzierung
dreht und spiegelt sich mit dem Symbol und verschiebt nie den Anschlusspunkt. Befehl:
`place_pin_label`. Die Bezeichnung eines Symbols mit einem einzigen Anschlusspunkt (wie
eines Geräteanschlusspunkts) wird frei gezogen und behält ihre Ausrichtung.

Ein eigenes Symbol kann die Seite nennen, auf der jede Bezeichnung zuerst versucht wird:
im Symboleditor einen Anschlusspunkt auswählen und *Seite der Bezeichnung* wählen. Erhalten
die oberen Anschlusspunkte eines vierpoligen Leitungsschutzschalters dieselbe Seite, bleiben
1, 3, 5 und 7 in einer Reihe, wo sonst etwas eine von ihnen zur Seite schieben würde. Die
Seite dreht und spiegelt sich mit jedem platzierten Symbol; Texte oder Leitungen im Weg
verschieben eine Bezeichnung weiterhin, und eine an einem platzierten Symbol gewählte Seite
geht vor. Befehl: `set_pin_designation_side`.

Jeder Anschlusspunkt einer platzierten Funktion hat eine feste ID, die er behält, wenn das
Symbol durch ein anderes ersetzt wird, wenn sein Bibliothekssymbol Anschlusspunkte gewinnt
oder verliert und wenn das Projekt gespeichert und wieder geöffnet wird (ein Bibliothekssymbol
hält jeden Punkt am Anschluss seiner Bezeichnung); ein Punkt, den das neue Symbol nicht hat,
entfällt, ein Ersetzen des Symbols meldet ihn, und seine ID wird nie wieder vergeben.
Ein Punkt trägt außerdem Logikattribute: seine Bezeichnung, eine Beschreibung, seinen Typ
(elektrisch, Fluid oder intern, aus dem Symbol), den Signal- und Potenzialtyp, die Richtung
(in, out, both, none), die Anschlussart, wie viele Verbindungen er aufnimmt, die
Brückenarten, die er annimmt, die Potenzialweitergabe und den Fluid-Anschlusstyp. Formate
lesen sie als Eigenschaften von `connection_points` (zum Beispiel `id` oder `direction`).
Befehle: `list_points`, `set_point_property`, `reset_point_property`.

Automatisch platziert sitzt der Kennzeichenblock links von einem senkrechten Symbol und
über einem waagerechten. Wo er dort in ein benachbartes Symbol laufen würde, geht er auf
die andere Seite, nach oben oder unten, je nachdem, wo er zuerst mit allen seinen Zeilen,
einschließlich der Querverweise, frei von Symbolen und Leitungen ist. Das Kennzeichen
einer Funktion direkt neben einer desselben Betriebsmittels in derselben Zeile (wie
Überspannungsableiter, die Pol für Pol gezeichnet sind) wird einmal gezeigt, an der
ersten von ihnen, wie das Leistenkennzeichen
einer Reihe von Klemmen und das Steckerkennzeichen einer Reihe von Steckerstiften und
-buchsen; ebenso die Querverweise, die die erste auch zeigt (ein Hauptkontakt neben
einem Hilfskontakt behält seine eigenen). Ein von Hand platzierter Kennzeichenblock
bleibt, wo er ist.

SPS-Ein- und -Ausgänge schreiben ihr Kartenkennzeichen und ihre Adresse in eigene
Felder; ihr Kennzeichenblock enthält ihren Funktionstext und wird wie der der anderen
Symbole platziert, gezogen und in *Eigenschaftsplatzierung* (*Darstellung* in den
Eigenschaften) eingestellt.

## Textmodus

*Bearbeiten › Textmodus* (Umschalt + T) zeigt jeden Text der gewählten Symbole und
Verbindungen in einem gestrichelten Rahmen: den Kennzeichenblock, die platzierten Eigenschaften, die Anschlussbezeichnungen,
die Texte von Unterbrechungspunkten, den Kontaktspiegel, die Texte, die das Symbol selbst aus seinem Betriebsmittel schreibt (Nummer und Leistenkennzeichen einer Klemme, Bezeichnung; nur was geändert wird, bleibt benutzerdefiniert an diesem Symbol, der Rest folgt dem Symbol), die platzierten
Verbindungsbeschriftungen (Nummer, Farbe, Querschnitt, Ader, Kabel) und die Adertexte. Ein
Feld ohne Wert hat ebenfalls einen Rahmen und zeigt seinen Namen in Grau darüber; ein Klick hinein
schreibt seinen Wert an Ort und Stelle, ein Doppelklick tut das bei jedem Feld mit einem
eigenen Wert. Ein Klick gibt einem Feld einen Griff: beim Ziehen rastet die Grundlinie seiner ersten Zeile auf das Raster der Seite (Alt:
frei; bei einem schrägen Text dreht sich das Raster mit, so dass Texte mit demselben Winkel fluchten), der Drehgriff dreht es (wie der Griff eines Symbols: in Schritten von 15°, mit Alt um 1°), die
seitlichen Griffe machen seinen Kasten schmaler oder breiter, und der Text bricht am
Kasten um. Die Leiste darunter stellt Texthöhe, fett und kursiv, Ausrichtung, Winkel,
Ebene und Kastenbreite ein, soweit der Text sie hat, und *Zurücksetzen* bringt ihn an
seinen automatischen Platz zurück. Strg + Klick auf ein weiteres Symbol oder eine weitere Verbindung zeigt auch deren Texte. Strg + Klick oder ein Rahmen gibt mehreren Feldern einen
Griff, die dann zusammen verschoben und formatiert werden; die Pfeiltasten verschieben sie so,
dass die Grundlinie der ersten Zeile auf der nächsten Rasterlinie liegt, Alt + Pfeil um 0,1 mm; Strg + A gibt allen gezeigten Texten mit einem Wert einen Griff, und wo man die Gruppe auch anfasst, rastet der erste Text des zuerst gewählten Objekts auf das Raster; *Auf Auswahl übertragen* in der Leiste gibt jedem ausgewählten Objekt mit demselben Symbol die Plätze und Einstellungen aller Texte des zuerst gewählten Objekts; Tab und Umschalt + Tab geben den
Griff dem nächsten und dem vorigen Text in Leserichtung. Während Texte gezogen werden, führt
eine dünne Linie von jedem zu seinem Symbol oder seiner Verbindung: eine platzierte
Verbindungsbeschriftung kommt an die Mitte der geraden Verbindung ihrer Verbindung, die dem
Ablageort am nächsten liegt, auch an eine andere Verbindung derselben Verbindung. Ein Klick
auf ein anderes Symbol oder eine andere Verbindung zeigt stattdessen deren Texte, ein Klick
neben alle Objekte keine. Der Textmodus wird ein- und ausgeschaltet: er beginnt auch ohne
Auswahl und bleibt an, bis Esc oder *Bearbeiten › Textmodus* ihn beendet (auch ein anderes
Werkzeug beendet ihn). Die Plätze werden mit dem Projekt
gespeichert, so dass jeder Druck und jeder Export sie zeigt.

Mehrere Felder mit Griff haben einen gemeinsamen Rahmen. Sie werden zusammen verschoben, der
gegriffene Text rastet dabei auf das Raster; der Drehgriff an diesem Rahmen dreht sie als Gruppe um
dessen Mitte, der Winkel in der Leiste dreht jedes um seinen eigenen Platz. Sie werden zusammen auf dieselbe Kastenbreite gebracht und von der Leiste gleich
eingestellt; ein Klick auf eines von ihnen behält die anderen und setzt die Griffe darauf.
Der Kennzeichenblock hat eine eigene Texthöhe (die übrigen Zeilen im Verhältnis), fett und
kursiv, Ausrichtung, Winkel und Kastenbreite, und jeder Export zeichnet ihn so.
*Verwerfen* bringt die Texte mit Griff dahin zurück, wie sie zu Beginn des Textmodus waren
(oder als ihr Symbol oder ihre Verbindung dazukam); *Zurücksetzen* bringt sie an ihren
automatischen Platz mit den automatischen Einstellungen.

Der Textmodus wirkt auch in der Frontansicht des Schaltschrankaufbaus (*Bearbeiten ›
Textmodus*, Umschalt + T, oder *Textmodus* im Kontextmenü der Auswahl): er rahmt die
Beschriftungen der gewählten Elemente, danach des angeklickten (das Kennzeichen eines Geräts, Querschnitt und
Zuschnittlänge einer Schiene, eines Kanals oder einer Sammelschiene, die Artikelnummer
eines Zubehörs), die ebenso im Raster des Aufbaus gezogen, gedreht, in der Größe geändert,
mit Kastenbreite versehen, formatiert, verworfen und zurückgesetzt werden; die Seiten des
Aufbaus zeichnen sie so.

Die anderen gezeichneten Ansichten haben denselben Textmodus, über eine eigene Schaltfläche
*Textmodus* oder Umschalt + T über der Zeichnung: der Symboleditor (Texte, Felder und
Attributblöcke des Symbols: Ort, Höhe, Ausrichtung und Winkel), der Schriftfeldeditor (die
Texte des Schriftfelds, feste und mit Platzhaltern: Ort, Höhe, fett, kursiv, Ausrichtung
und Winkel) und das Anlagenlayout der Feldverdrahtung (die Namen der Konturen und
Abschnitte und die Kennzeichen der Plätze: Ort, Höhe, fett, kursiv und Winkel, die Höhe in
Metern der Anlage). Rahmen, Griffe, Drehschritte, die Leiste, Strg + Klick, Rahmen um
mehrere, Tab, die Pfeiltasten und *Verwerfen* wirken wie oben; die Texte eines Symbols und
eines Schriftfelds haben keinen automatischen Ort, ihre Leiste hat darum kein
*Zurücksetzen*. Die Zeilen eines gedrehten Attributblocks folgen weiter quer zu seinem Text
aufeinander.

Im Grundriss eines Raums rahmt *Bearbeiten › Textmodus* (Umschalt + T) die Nummern und
Längen der Wände und Innenwände, die Namen der darin stehenden Schaltschränke und die
Kennzeichen der Teile auf seinem Boden: Ort, Höhe, fett, kursiv und Winkel, mit *Verwerfen*
und *Zurücksetzen*. Ein Text mit gesetzter Höhe behält sie in mm des Raums; die anderen
bleiben bei jedem Zoom gleich hoch auf dem Bildschirm.

## Suchen

**Suchen** (*Start › Suchen…*, `Strg+F`): durchsucht das ganze Projekt (Seitennamen und
-beschreibungen, Betriebsmittelkennzeichen, Funktionstexte, freie Texte,
Verbindungsnummern, Klemmen und Pins, Kabel, Artikelnummern, Beschreibungen) mit Optionen
für Groß-/Kleinschreibung und ganze Wörter, springt zu den Treffern und ersetzt Text in
freien Texten, Funktionstexten und Beschreibungen
(freigegebene Seiten bleiben). Befehle: `find`, `replace_text`.

## Navigatoren

Seiten (wahlweise nach Struktur gruppiert, mit den Beschreibungen der
Strukturkennzeichenverwaltung), Betriebsmittel (auf der Seite auswählen, weitere
Funktionen platzieren, umbenennen), Verbindungen (filtern, zeigen, auswählen, eine
Verbindungsdefinition hinzufügen), Kabel (Adern in ihrer Reihenfolge mit ihren Leitungen, *Nach oben* / *Nach unten*,
Kabeldefinitionen, eine Kabeldefinition zeichnen), Ebenen und die Prüfung.
Die Registerkarte *Nicht platziert* listet, was die Projektdaten haben, der Schaltplan
aber nicht: die Kanäle von SPS-Karten mit einer Gerätebeschreibung, die kein Ein- /
Ausgangssymbol haben (mit ihrer Adresse), die Funktionen der zugewiesenen Artikel, die
kein Symbol verwendet (Spulen, Kontakte mit ihren Bezeichnungen), und die im Projekt
definierten Potenziale, die noch kein Potenzialanschlusspunkt trägt; eines davon in die
Seite ziehen (oder anklicken, dann in die Seite klicken), um es mit Kennzeichen, Adresse
und Bezeichnungen zu platzieren. Befehl:
`list_unplaced`.

Wo ein Betriebsmittel erscheint, listet der Befehl `list_placements`: seine Symbole auf den
Seiten und seine Elemente im Schaltschrankaufbau, jeweils mit ihrer Darstellungsart
(`multi_line`, `single_line`, `overview`, `pid`, `fluid`, `graphics`, `panel_2d`), ihrer
Position und der Angabe, ob ihre Anschlüsse ausgewertet werden (`analysed`); ein
Betriebsmittel, das nirgends platziert ist, hat eine leere Liste.

## Sprachen

Englisch, Deutsch, Französisch, Spanisch, Portugiesisch (Brasilien), Italienisch,
Niederländisch, Polnisch, Tschechisch, Russisch, Ukrainisch, Türkisch, Schwedisch,
Dänisch, Finnisch, Ungarisch, Rumänisch, Chinesisch (vereinfacht), Japanisch und
Koreanisch (*Ansicht › Sprache*; der Editor und die Artikelverwaltung merken sich die
Wahl und starten in der System- / Browsersprache, sofern sie unterstützt wird).
Chinesisch, Japanisch und Koreanisch bringen eigene Schriften mit (Teilmengen von Noto
Sans SC / JP / KR); Projekttexte in diesen Schriften verwenden auf dem Desktop auch die
CJK-Schriften des Systems, auf dem Bildschirm und in PDF-Exporten (als Teilmenge
eingebettet).

## Projekttexte in mehreren Sprachen

Funktionstexte, Seitenbeschreibungen, freie
Texte und Beschreibungen werden in einer Quellsprache geschrieben; das
Übersetzungswörterbuch des Projekts (*Projektdaten › Projektsprachen…*) übersetzt sie
Zeile für Zeile in beliebig viele Zielsprachen, mit CSV-Export / -Import für Übersetzer
und einer Prüfung auf unübersetzte Texte. *Projektdaten › Als PDF in Sprache exportieren*
(Befehlszeile: `export` mit `language`) gibt die Dokumentation je Sprache aus –
Projekttexte aus dem Wörterbuch, Berichte und Schriftfelder in dieser Sprache (Englisch,
Deutsch, Französisch, Spanisch; andere Sprachen erhalten englische
Berichtsüberschriften).

## Projektvorlagen

**Projektvorlagen** (im Sinne der Basisprojekte von EPLAN): *Datei › Neu › Neues Projekt
aus Vorlage* beginnt mit einer mitgelieferten Vorlage (leeres Projekt nach IEC 60204-1;
Maschine mit Deckblatt, Inhaltsverzeichnis, strukturierten Schaltplanseiten und
Berichtsseiten; Verteiler mit einpoliger Übersicht, Klima- und Kurzschlussberichten) oder
mit einer beliebigen Projektdatei; *Als Projektvorlage speichern…* schreibt das aktuelle
Projekt ohne Revisionen, Zwischenstände, Kommentare, Verdrahtungsmarkierungen und akzeptierte
Prüfmeldungen.
Befehlszeile: `new_project --template Machine` (oder eine Datei); `new_project --example
<name>` beginnt mit einem [Beispielprojekt](../../../README.md#example-projects).

**Parametrische Vorlagen** fragen beim Anlegen eines Projekts Werte ab und berechnen
mit Formeln weitere: die mitgelieferten *Motorstarter direkt*, *Motorstarter
Stern-Dreieck* und *Motorstarter Wendeschaltung* fragen nach der angetriebenen Maschine,
der Bemessungsleistung, der Netzspannung, cos phi, dem Wirkungsgrad und ob die
Auswertungsseiten dazukommen, und bemessen daraus den Starter – Bemessungsstrom (7,5 kW
an 400 V: 14,6 A), Einstellbereich des Motorschutzschalters (10 - 16 A), Schütze (AC-3),
Querschnitt des Motorstromkreises und die Artikel des mitgelieferten Katalogs. Die Werte
füllen die Platzhalter `{NAME}` in den Texten des Projekts (Kennzeichen,
Funktionstexte, Texte, Betriebsmitteldaten, Artikelnummern, Seitenbeschreibungen); eine
Seite mit einer Bedingung (`REPORTS=yes`, geschrieben wie im Konfigurator) entfällt,
wenn sie nicht zutrifft. Eine Formel kennt Zahlen, `"Texte"`, die Namen der Parameter
und der Formeln davor, `+ - * / ^`, Vergleiche, `&` (verbindet Texte) und `sqrt`, `abs`,
`round`, `ceil`, `floor`, `min`, `max`, `if` und `step(x, Grenze, Wert, …, sonst)`, den
Wert der ersten Grenze, die `x` nicht überschreitet.

Der Bereich *Stammdaten › Vorlagenparameter* zeigt das offene Projekt als Vorlage:
Name, Beschreibung, Parameter (Beschriftung, Einheit, Vorgabewert, Auswahlwerte),
Formeln mit ihren Werten und die Bedingung jeder Seite. *Als Projektvorlage speichern…*
speichert das Projekt im **Vorlagenordner** (`OpenECraft/data/templates` im
Datenordner des Benutzers oder der Ordner von `OPENECRAFT_TEMPLATES`; im Browser der
Speicher des Editors), wo auch die Kommandozeile es findet, und *Als Datei
exportieren…* schreibt eine Vorlagendatei zum Weitergeben. Die Vorlagen des Ordners
stehen in *Neues Projekt aus Vorlage* neben den mitgelieferten; eine mit dem Namen einer
mitgelieferten Vorlage tritt an deren Stelle, so wird eine mitgelieferte Vorlage
erweitert, indem man sie ändert (*Vorlage bearbeiten* im Menü ihrer Kachel öffnet die
Vorlage selbst) und unter ihrem Namen speichert. Befehlszeile:
`list_project_templates`, `template_values`, `new_project --template "Motor starter
direct on line" --values '{"POWER_KW": 7.5}'`, `new_project --edit`,
`save_project_template`, `delete_project_template` und die Befehle `get_template`,
`set_template`, `set_template_parameter`, `set_template_formula`,
`remove_template_parameter` und `set_page --condition`.

**Projekte anlegen, öffnen und kopieren:** Ein Projekt aus einer Vorlage fragt nach
Name, Ersteller und Datum, vorbelegt mit dem Ersteller der Vorlage (sonst dem Namen des
Benutzers) und heute; leer gelassen heißt es *Neues Projekt* (oder wie eine Vorlage mit
Parametern es berechnet), mit dem Ersteller der Vorlage und dem heutigen Datum; die
zuletzt benutzten Vorlagen stehen vorn. Eine Projektdatei oder ein Projektordner, die auf
ein Fenster gezogen werden, ersetzen das Projekt dieses Fensters. Im Browser lassen sich
nur Dateien hineinziehen (einen Ordner öffnet *Datei › Öffnen*), und *Speichern* lädt ein
hineingezogenes Projekt erneut herunter, statt die Datei zurückzuschreiben. Unter Linux
braucht das Hineinziehen X11 oder XWayland, bis die Fensterbibliothek es unter Wayland
kann: Starten Sie das Programm ohne `WAYLAND_DISPLAY` (`env -u WAYLAND_DISPLAY
openecraft`), das Flatpak mit `flatpak run --nosocket=wayland --socket=x11 io.github.nilres.OpenECraft`; *Datei › Öffnen* geht überall. Die zuletzt
verwendeten Projekte unter *Datei › Öffnen* (nach diesem Tag gruppiert) und auf der Startseite zeigen den Tag, an dem
jedes zuletzt geöffnet wurde, und wie es gespeichert ist (Projektordner, Projektdatei,
geteiltes Projekt, Archiv); der Stern heftet eines oben in der Liste an. *Datei › Projekt
kopieren…* speichert eine Kopie unter einem anderen Namen mit dem, was sie enthalten soll:
das gesamte Projekt, das gesamte Projekt ohne Auswertungen, nur die Kopfdaten
(Eigenschaften, Einstellungen, Formulare, Symbole und Artikel, eine leere Seite) oder die
Kopfdaten und interaktiven Seiten (keine Auswertungsseiten, Bohrbilder oder
Modellansichten). Eine Kopie, die Seiten eines Unterprojekts weglässt, ist kein
Unterprojekt mehr. Die Kopie eines Projektordners behält dessen Modelle (und die des
gesamten Projekts dessen Historie). Die Projektdatenbank kopiert die ausgewählten Projekte
ebenso in einen Ordner; Kommandozeile: `copy_project`. Ein Projektname darf jedes Zeichen
enthalten; eine nach ihm benannte Datei erhält `_` anstelle der Zeichen, die
Dateisysteme ablehnen, und anstelle von `;` (`\ / : * ? " < > | ;`), und die
Kommandozeile lehnt einen Namen für die Datei einer Kopie, der eines enthält, mit einer
Liste dieser Zeichen ab. Nichts wird überschrieben.

## Speicherung

JSON-Projektdateien (`.oec`); das aktuelle Projekt und die
Artikeldatenbank werden außerdem automatisch (komprimiert) im Datenordner der App auf
dem Desktop und in IndexedDB im Browser gespeichert, dessen lokaler Speicher nur etwa
5 MB fasst (bis der erste Schreibvorgang in IndexedDB gelingt, werden sie auch im lokalen
Speicher gehalten).
