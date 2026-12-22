# Artikelverwaltung

Die Artikeldatenbank, die sich alle Projekte teilen (EPLAN-Stil): kaufmännische,
technische und Montagedaten, Funktionsvorlagen, Anschlusspunkte, 2D- / 3D-Grafik und der
Import von Herstellerdaten. Zwischen Installationen werden Artikel über den
[Artikelserver](../parts-server.md) geteilt.

## Artikeldatenbank

Eine globale **Artikeldatenbank**, die sich alle Projekte teilen (Baum aus
Produkthauptgruppe / Gruppe / Untergruppe, Filter), mit allgemeinen, kaufmännischen
(Preis, Preiseinheit, Verpackungseinheit, Mengeneinheit), technischen und Montagedaten
(Abmessungen, Gewicht), Zubehör und einer **Funktionsvorlage** je Artikel (z. B. Spule
A1/A2, Hauptkontakte, 13/14 Schließer). Die Datenbank liegt
in einem **Artikelordner**: eine Datei je Artikel, sein Bild und 3D-Modell daneben (der
Ordner `parts/default/` der App-Daten auf dem Desktop, ein Ordner des privaten
Dateisystems im Browser). *Einstellungen › Artikeldatenbank* listet die Artikelordner:
einer ist aktiv, ein weiterer (ein Git-Checkout, eine Freigabe) lässt sich hinzufügen und
aktivieren. *Artikeldatenbank zurücksetzen…* beginnt einen neuen leeren Ordner und behält
den bisherigen. Der erste Start einer Version mit Artikelordnern verschiebt die Datenbank,
die eine frühere Version hielt, dorthin. Ein Artikelordner öffnet sich aus seinem
Suchindex (`.cache/parts-index.json`, aus den Artikeldateien neu gebaut, wenn er fehlt):
eine Artikeldatei wird gelesen, wenn der Artikel gezeigt, bearbeitet oder verwendet
wird, so öffnet sich auch eine große Datenbank schnell.

- **Zubehör**, das nur mit anderen Artikeln funktioniert (Hilfs- und Meldekontakte,
  Kontaktblöcke, Registerkarte *Zubehör*): Ein Artikel listet sein Zubehör, ein Zubehör
  kann die Artikel nennen, zu denen es passt (*Passt zu diesen Artikeln*) – jede Seite
  stellt das Paar her, sodass ein Zubehör vielen Artikeln dient und die Daten eines
  Herstellers eines hinzufügen können, ohne dessen Hauptartikel zu ändern (der
  Meldekontakt Hager CZ001 nennt den FI-Schutzschalter CCA216D, der CDA440D
  nennt den CZ001). Ein Zubehör ist als solches gekennzeichnet und sagt, wo es montiert
  wird: auf der Front (in der Tiefe gestapelt), auf der linken oder rechten Seite (neben
  dem Artikel auf der Schiene), unter dem Artikel als Sockel, auf dem er steht (das
  Bausteinmodul univers N unter dem
  NH1-Sicherungslasttrennschalter Hager LT153: Das Betriebsmittel übernimmt die
  Grundfläche des Moduls, der Artikel sitzt mittig davor), in den Artikel eingebaut (der
  Unterspannungsauslöser und der Hilfsschalter in den Steckplätzen des
  h3+-Leistungsschalters HNT161GR: kein eigener Platz, ihre Klemmen sind am Schalter, und
  ihre neben dem Schalter gezeichneten Spulen sind Funktionen des Zubehörs, keine zweite
  Hauptfunktion) oder gar nicht.
  Mehrere eines Sockelartikels liegen nebeneinander entlang der längeren Seite des
  Artikels (die Stromwandler Hager LVZW150, hinter den drei Polen einer
  NH-Sicherungslasttrennschalterleiste LVSG eingeklipst), verschiedene Sockelartikel aufeinander. In einem Projekt bietet die Registerkarte *Artikel* des Betriebsmittels das Zubehör an, das zu
  seinen Artikeln passt (*Zubehör hinzufügen*), und zeigt den Artikel, auf dem jedes
  sitzt; seine Funktionen kommen zu den Kontakten des Betriebsmittels hinzu; die Prüfung
  `accessories` meldet ein Zubehör an einem Betriebsmittel ohne einen Artikel, zu dem es
  passt; der Schaltschrankaufbau und die 3D-Ansicht zeichnen es an seinem Platz mit
  eigenen Klemmen, und das Betriebsmittel wird breiter oder tiefer. Zubehör, ohne das der
  Artikel nicht arbeitet, ist als *Gefordert* markiert: Die Auswahl des Artikels für ein
  Betriebsmittel fügt es hinzu, außer die Einstellung `project.skip_required_accessories`
  ist an, und die Prüfung `required_accessories` meldet ein Betriebsmittel, dem es fehlt.
  Befehlszeile / MCP:
  `list_accessories`, `add_accessory`, `add_accessories`; Artikelserver: `GET /parts/{number}/accessories`;
  CSV-Spalten `Accessory`, `Accessory mounting`, `Fits`, `Required accessories`
  (Artikelnummern durch `,` getrennt, durch ` | `, wenn eine ein Komma enthält);
  BMEcat-Referenzen der Arten `accessories` und `base_product`; EPLAN-XML und EDZ
  `P_ARTICLE_ISACCESSORY` und `<accessoryposition>` (`necessary`: erforderlich; eine
  Zubehörliste gibt ihre Artikel, erforderlich, wenn sie komplett eingefügt wird).
- **Links** zu Seiten und Dateien des Herstellers (Reiter *Links*): das Datenblatt und
  eine Liste von Links, jeder mit seiner Art (Produktseite, Datenblatt, Handbuch,
  Zertifikat, Zeichnung, 3D-Modell, EPLAN-Daten (EDZ), Gerätebeschreibung (GSD, ESI),
  Download-Seite) und einem optionalen Namen. Die Dateien bleiben auf der Seite des
  Herstellers und sind so immer aktuell; die Artikeldetails, das Datenportal und die
  Webseite des Artikelservers öffnen sie im Browser. Ein Katalog des Artikelservers hat
  eigene Links (die Download-Seiten des Herstellers). Die mitgelieferten Kataloge geben
  ihren Artikeln die Produktseite des Herstellers. CSV-Spalte `Links` (`Art Adresse
  [Name]`, ` | ` dazwischen); BMEcat-Dokumente mit Webadresse und die externen Dokumente
  von EPLAN (`P_ARTICLE_EXTERNAL_DOCUMENT_1` …) werden als Links gelesen und geschrieben.
- **Baugruppen**: Ein Artikel kann aus Komponentenartikeln mit Mengen bestehen
  (Registerkarte *Zubehör*, CSV-Spalte `Components`: `NUM:2|NUM2`); die Stückliste führt
  sie unter der Baugruppe auf (verschachtelte Baugruppen in jeder Tiefe aufgelöst, im Preis
  enthalten). Sie nimmt die Artikel der Betriebsmittel aus der Artikelaufstellung, eine Zeile
  je Artikelreferenz mit ihrem Betriebsmittel über dessen ID und darunter die Komponenten
  einer Baugruppe; die Prüfung `assembly_cycle` meldet einen Artikel, der sich über seine
  Baugruppen selbst enthält. EPLAN-XML- und EDZ-Dateien liefern die Komponenten aus
  `<assemblyposition>` und `<moduleposition>` (`count`); der EPLAN-XML-Export schreibt sie
  als `<assemblyposition>`.
- **Varianten**: Ein Artikel kann eine Variante eines anderen sein (*Variante von* auf der
  Registerkarte *Data Portal*, `variant_of` in den Artikeldaten, mit der *Varianten-ID*
  `variant`). Die Datei des Basisartikels enthält alle seine Varianten, jede mit ihrer ID,
  ihrer Artikelnummer und nur den Feldern, die abweichen; dazu gehört auch ein Feld, das eine
  Variante leer oder auf null hat, wo der Basisartikel einen Wert hat. Im Baum, in der Suche
  und auf dem Artikelserver ist jede Variante ein ganzer Artikel unter ihrer eigenen Nummer.
  Ändert sich der Basisartikel, folgen ihm die Felder, die in der Variante gleich waren.
  Eine Variante, deren Basisartikel in einem anderen Artikelordner liegt oder gelöscht ist,
  hat eine ganze Artikeldatei für sich. Ein Artikel, der einen Basisartikel ohne
  Varianten-ID nennt (ältere Dateien, eine CSV-Datei ohne die Spalte `Variant`), übernimmt
  die Felder, die er leer lässt, von seinem Basisartikel; in der Artikeldatenbank wird er
  beim Öffnen eine ganze Variante, und seine nächste Änderung bringt ihn in die Datei des
  Basisartikels. Die Prüfung `variant_cycle` meldet einen solchen Artikel, der eine Variante
  seiner selbst ist. CSV-Spalten `Variant of` und `Variant`. In EPLAN-XML- und EDZ-Dateien
  wird jede Variante eines Artikels
  (`<variant>`) ein ganzer Artikel für sich, keine Artikelvariante: Variante 1 (oder die
  erste, wenn keine 1 ist) behält die Artikelnummer, eine weitere ohne eigene Artikelnummer
  wird `<Artikelnummer>-V<P_ARTICLE_VARIANT>` nummeriert (`-V2`, `-V3`, …), eine mit eigener
  `P_ARTICLE_PARTNR` behält diese.
  Der EPLAN-XML-Export schreibt jeden Artikel als eigenen `<part>`, eine Artikelvariante
  vollständig, mit seinen Zubehörpositionen, sodass importierte Artikel so zurückgelesen
  werden, wie sie waren.
- **Typisierte Montagedaten** je Artikel (Registerkarte *Montage*): Abstände (oben, unten,
  links, rechts, vorne, EMV, Serviceraum), Befestigungsbohrungen mit Gewinde, Tür-, Front- und
  Flächenausschnitte (mehrere je Artikel, jeder rund oder rechteckig mit seiner Mitte ab
  der Mitte der Frontansicht, einer Drehung und einem Eckenradius: Tabelle und Vorschau
  in der Registerkarte, Textform
  `197 x 141 @ 0/-6.5 R3 15°; Ø16 @ 80/60`), Verlustleistung, wie weit ein Zubehör übersteht, Befestigung, Flächen, Kollisionsklasse und
  Klemmentyp. Sie steuern die Schaltschrankprüfungen, das Bohren, die Ausschnitte und die
  Klimaberechnung; CSV hat eine Spalte je Wert (`Power loss`, `Mounting holes`, …).
  Ältere Artikel mit diesen Werten als Zeilen `Key: value` in den technischen Daten
  funktionieren weiterhin; Importe und der mitgelieferte Katalog verschieben solche
  Zeilen in die typisierten Felder, der Artikeleditor bietet es für vorhandene Artikel
  an.
- **Anschlusspunkte** je Artikel (Bezeichnung, Position in der Frontansicht, die
  Richtung, in der der Draht abgeht); Artikel ohne eigene erhalten sie aus den
  Funktionsvorlagen nach der IEC-Konvention (ungerade Bezeichnungen oben, gerade unten,
  Türgeräte von hinten, SPS-Module unten, Überspannungsableiter mit der Erde und
  dem Fernmeldekontakt unten). Die Betriebsmittel der mitgelieferten Kataloge,
  die nicht so verdrahtet werden (Victron, Pylontech, Beckhoff, Netzteile von Phoenix
  Contact), und die 19-Zoll-Geräte (Netzeingang hinten) haben eigene; erzeugte
  Modelle zeichnen ihre Klemmen an den Anschlusspunkten. Bearbeitet im Artikeleditor
  (Registerkarte *Anschlusspunkte*: Tabelle, in die Frontansicht klicken, um einen zu
  platzieren); der Schaltschrankaufbau
  verdrahtet zu ihnen; CSV-Spalte `Connection points`: `A1:22.5/0/55/up|A2:…`.

## Grafik und 3D-Modelle

2D-Frontansicht (SVG) und 3D-Modell je Artikel:

- **STL**, **OBJ**;
- **STEP**: Volumen- und Flächenmodelle aus AP203- / AP214- / AP242-Dateien,
  einschließlich elliptischer Kanten und Polylinien, mit ihren Flächenfarben, nach ihrer
  Baugruppenstruktur platziert (auch wo die Körper eines Teils an einer weiteren
  Darstellung hängen, wie in den CAD-Modellen von CADENAS, etwa denen von Rittal),
  tesselliert und in mm umgerechnet;
- **IGES 5.3**: Volumenkörper und getrimmte Flächen;
- **Parasolid** (`.x_t` / `.x_b`): Körper aus Transmit-Dateien ab V13, Ebenen,
  Zylinder, Kegel, Kugeln, Tori und B-Flächen exakt tesselliert, Verrundungen und andere
  prozedurale Flächen aus ihrer Berandung gefüllt;
- **IFC**: tessellierte, facettierte und extrudierte Körper aller Produkte, platziert und
  in mm umgerechnet;
- **JT**: die Tri-Strip-Netze von JT-8-Dateien;
- **SolidCraft** (`.sc`): die Körper des Modells, das SolidCraft mit einer Konstruktion
  speichert, platziert durch ihre Komponenten; Ebenen und die NURBS-Form gekrümmter
  Flächen exakt trianguliert, Netzkörper unverändert. Eine ohne Modell-Cache gespeicherte
  Konstruktion wird nur gelesen, wenn sie allein Netzkörper enthält.

Das Modell der Montageplatte eines Gehäuses, eine eigene Datei wie die Datei `CAD_MPL_…`
der CAD-Modelle von Rittal, wird mit *Ihr Modell importieren…* unter *Montageplatte*
gelesen: Seine Breite und Höhe werden die Artikeldaten `Mounting size: 699 x 1896`, und
ein Gehäuse des Artikels erhält eine Platte dieser Größe, mittig, sofern der Artikel
keinen `Mounting origin` nennt.

Artikel mit Abmessungen, aber ohne Modell erhalten ein erzeugtes, je nachdem, was sie
sind: Reiheneinbaugeräte mit ihren Klemmen, Kipphebel oder Anzeige, Klemmen in ihren
Farben (PE
grün, N blau), SPS-Module, Sicherungslasttrennschalter, wandmontierte Elektronik mit
Anzeige, Kabelverschraubungen (Sechskantkörper, Hals und Hutmutter, aus vernickeltem
Messing oder Polyamid
nach Material und Farbe), 19-Zoll-Geräte und Rack-Batterien, PV-Module, Pumpen, Motoren,
Behälter, Wärmepumpen, Kompressoren, Kältetrockner, Ventile mit Hebel oder Antrieb,
Rohrverbinder, Verteiler und Wartungseinheiten. Betriebsmittel der mitgelieferten Kataloge
werden nach ihren Produktfotos gezeichnet: Victron-Wechselrichter mit ihren schwarzen
Eckkappen
und dem orangefarbenen Band, Cerbo GX und SmartShunt, der Lynx-Verteiler, Pylontech-Rack-Batterien
mit Griffen und Klemmen, Hager-Sicherungslasttrennschalter, Zähler und
Reiheneinbaugeräte, DEHN-Ableiter mit ihren Steckmodulen, Beckhoff-EtherCAT-Klemmen,
 Netzteile von Phoenix Contact, Motorschutzschalter und
Schütze von Siemens. Erzeugte Modelle sind eingefärbt (eine Farbe
je Dreieck, `colors` des Netzes), ebenso STEP-Modelle mit Flächenfarben; andere
importierte nehmen die Farbe, die die 3D-Ansicht dem Betriebsmittel gibt. Bodenstehende Artikel stehen aufrecht auf dem Boden eines Raums.

## Artikel im Projekt

- **Projektartikel**: Artikel werden beim Zuweisen in das Projekt kopiert; Projekt ←
  Datenbank synchronisieren, Projekt → Datenbank übernehmen, nicht verwendete
  Projektartikel entfernen.
- Dialog **Artikelauswahl** mit *Gerätewahl* (nur Artikel, die die Hauptfunktion des
  Betriebsmittels bereitstellen); mehrere Artikel je Betriebsmittel mit Menge (Schütz +
  Hilfsschalterblock).
- **Artikel ersetzen:** *Artikelauswahl…* im Kontextmenü eines Betriebsmittels ersetzt
  seinen Hauptartikel, *Artikel ersetzen…* neben einem Artikel im Register Artikel der
  Eigenschaften diesen Artikel; eine Liste im Dialog wechselt zwischen Ersetzen und
  Hinzufügen. Der neue Artikel behält den Platz, die Menge und die an den alten
  gebundenen Funktionen; die Anschlussbezeichnungen bleiben („Bezeichnungen übernehmen“
  nimmt die des neuen Artikels). Auf der Kommandozeile / MCP: `replace_part`.
- Funktionsvorlagen steuern **Reservekontakte** im Kontaktspiegel, „Bezeichnungen
  übernehmen“ (Anschlussnummern aus dem Artikel) und die Projektprüfung (mehr
  Funktionen platziert, als die Artikel bereitstellen, im Projekt fehlende Artikel).
- **Gerätewahl auf der Kommandozeile / MCP:** `select_part` macht einen Artikel zum
  Hauptartikel eines Betriebsmittels und ordnet seine Funktionsvorlagen den platzierten
  Funktionen zu: eine Funktion behält die Vorlage ihrer Anschlussbezeichnungen, die
  anderen nehmen die nächste Vorlage ihrer Art und deren Bezeichnungen. Es listet die
  offenen Vorlagen (Reservefunktionen zum Platzieren) und die Funktionen, die keine
  Vorlage bereitstellt. Zubehör eines Artikels und die Artikel einer Baugruppe kommen
  mit ihm ins Projekt. Funktionen, deren eigene Bezeichnungen es ersetzt, listet es mit
  den Bezeichnungen, die sie hatten. Eine Funktion behält die Vorlage, mit der sie gepaart
  wurde; `open_templates`, `unpaired_functions` und `place_open_template` listen die offenen
  Vorlagen und die Funktionen ohne eine und platzieren eine Funktion aus einer offenen Vorlage.
- **Artikelnummern, die sich nur in der Groß-/Kleinschreibung unterscheiden**
  (`SIE.3RT2015` und `Sie.3rt2015`): die Prüfung `part_number_case` warnt vor ihnen.

## Import und Export

- **CSV** (durch `;` getrennt, Kopfzeilennamen) und **JSON**, Import und Export.
- **BMEcat**-Kataloge (1.2 / 2005, wie sie Hersteller und Großhändler veröffentlichen,
  z. B. aus dem EPLAN Data Portal oder aus ETIM- / eCl@ss-Datenpools): Identifikation,
  Beschreibung, Preis, Datenblatt, die ETIM- / eCl@ss-Klasse und jedes Merkmal als
  technische Daten; Abmessungen, Gewicht, Bemessungsstrom / -spannung und Verlustleistung
  gehen in ihre Felder (nach Merkmalsname oder den ETIM-Codes für Breite, Höhe und Tiefe).
- **EPLAN-Artikel-XML**: Der Export der Artikelverwaltung von EPLAN (`<part>` mit
  `P_ARTICLE_*`-Attributen und Varianten, mehrsprachigen Texten, Produktgruppen nach ihren
  Austauschnummern) wird wie die anderen Formate importiert, und Artikel werden für den
  Rückweg als EPLAN-Artikel-XML exportiert (Artikelverwaltung,
  `parts_export --format eplan_xml`). Funktionsvorlagen
  werden Funktionsvorlagen (SPS-Ein- und -Ausgänge als SPS-Funktionen),
  Anschlusspunktdefinitionen Anschlusspunkte (Anschlusspunkte an Steckern als
  `X10.1`) mit den Drähten, die ihre Klemmstellen aufnehmen (kleinster und größter
  Querschnitt in mm², aus AWG umgerechnet, wo nur das angegeben ist, und die größte Zahl
  von Drähten), Bohrbilder
  Befestigungsbohrungen: Durchgangsbohrungen (`Ø3.3`) oder Gewindebohrungen (`M4`),
  während eine rechteckige
  Position oder eine Bohrung, die größer als eine Schraube ist, ein Ausschnitt des
  Artikels ist, mit Platz und
  Drehung (`197 x 141` eines HMI-Panels, 6,5 mm über der Mitte seiner Front); die
  Bohrdatensätze werden unverändert mit dem Artikel aufbewahrt (ihr Untertyp und ihre
  dritte Dimension werden noch nicht
  ausgewertet). Von den weiteren Bohrbildern, die ein Artikel aufführt (jedes mit seinem
  eigenen Versatz), ist das erste nur aus Ausschnitten der **Frontausschnitt** des
  Artikels, die Öffnung in der Tür vor ihm auf der Montageplatte (die Front eines
  Leistungsschalters); die anderen (Anschluss von hinten, um 90° gedreht, weitere
  Ausschnitte) werden als seine weiteren Bohrbilder in seinen Montagedaten aufbewahrt,
  mit denen ein platziertes Betriebsmittel montiert werden kann.
  Die Schienendaten von EPLAN (Rasthöhe, Mittenversatz) oder ein Text, der
  die Schiene nennt
  (*DIN rail*, *Hutschiene*, *TS 35*, *TS 15*, *35 x 15*, *G 32*), machen den Artikel zu
  einem für
  eine Tragschiene dieser Größe (*Tragschiene 35 mm*).
- **EDZ** (Archive des EPLAN Data Portal, 7-Zip oder ZIP, wie ABB sie veröffentlicht): Das Artikel-XML darin wird wie oben
  gelesen, zusammen mit Abständen, Verlustleistung und dem Link zum Datenblatt.
  Eingebettete 2D-Fenstermakros werden Projektsymbole. Ein Makro wird an seinem Inhalt
  erkannt, gleich welche Endung es hat (`.ema`, oder `.ems`, wie EPLAN 2025 die Makros des
  Data Portal speichert); eine Makrodatei des Artikels, die kein Fenstermakro ist, das
  diese Version liest, wird als solche gemeldet. Das Produktbild wird als kleines
  JPEG (höchstens 192 px) mit dem Artikel aufbewahrt und in den Artikeldetails mit seinen
  Montagedaten
  (Montage, Bohrungen, Ausschnitt, Abstände) und den Drähten gezeigt, die seine
  Anschlusspunkte aufnehmen.
  Ein 3D-Makro des Artikels (EPLAN Pro Panel, `…_3D.ema`, `P_ARTICLE_MACRO`) gibt ihm
  sein 3D-Modell, wenn er keines hat, auch für das Artikel-XML einer entpackten EDZ-Datei
  oder eines
  Herstellerordners; ein Makro, dessen Körper in einer Form vorliegen, die diese Version
  nicht liest, oder eines, das nicht gefunden wird, wird
  in der EPLAN-Diagnose des Artikels gemeldet.
  Parts Manager und `parts_import` speichern auch die Originaldateien als Anhänge. Die
  Artikeldatensätze des Projekts und des Servers tragen die umgewandelten Definitionen
  und die Diagnose.
  Das Artikel-XML einer entpackten EDZ-Datei (`items/partxml/…part.xml`) wird genauso
  gelesen: mit den Dateien für Anschlusspunkte und Bohrbilder daneben und den Makros
  und Bildern unter `items/`.
- **Gehäusepakete** (ZIP-Archive von Gehäusekonfiguratoren wie dem
  Rittal-Konfigurator): Die Stückliste (`bill-of-material.csv`) liefert die Artikel, der
  erste ist das konfigurierte Gehäuse (Herstellerpräfix und Name aus dem
  EPLAN-Makro, z. B. `RIT.1360000`, Größe aus *WHD: 600x600x350 mm*, GTIN, Konfigurations-ID
  und Kompaktgehäusesystem in seinen technischen Daten) mit den weiteren Zeilen als seinen
  Komponenten. Die Vorschau des EPLAN-Pro-Panel-Makros wird sein Bild. Die
  Körper des Makros (Gehäuse, Tür, Montageplatte, Flanschplatte, Scharniere und Schloss)
  werden sein 3D-Modell, aufrecht gestellt mit der Front in Richtung +z; ein Makro ohne
  Körper überlässt es dem STEP-Modell, ohne dessen Sperrflächen für Ausschnitte und
  Platzierung
  (Parts Manager und der Editor; `parts_import` hängt nur die STEP-Datei an). Die
  Front der Montageplatte (oder sonst die größte zur Front gewandte Fläche in der
  hinteren
  Hälfte des Gehäuses) liefert die Artikeldaten `Mounting origin: 25/12.5/20` und
  `Mounting size: 550 x 575`, die Seite der Scharnierblöcke neben der Tür
  `Door hinge: right`, sodass
  ein Gehäuse des Artikels diese Platte erhält (siehe
  [Schaltschrankaufbau](panel-layout.md)).
  Die Sperrflächen des Makros werden die *Sperrflächen* des Artikels (Montagedaten,
  `placing plate 0/0 550 x 20; cutout left 10/20 30 x 40`: Art, Fläche, Platz und
  Größe in den Koordinaten der Fläche), jede auf der Fläche, in deren Ebene sie liegt;
  die auf
  dem Rahmen um die Tür werden weggelassen. Der Schaltschrankaufbau zeichnet und prüft sie
  (siehe
  [Schaltschrankaufbau](panel-layout.md#sperrflächen)). Das Makro, das EPLAN-Projekt
  (`.zw1`), die STEP-Datei und die PDF-Dokumente werden als Anhänge gespeichert.
- **Ein schon bekannter Artikel:** eine EDZ-Datei, ein EPLAN-Artikel-XML oder ein
  Gehäusepaket, dessen Artikel schon in der Artikeldatenbank, auf dem Artikelserver
  oder in einem mit OpenECraft gelieferten Katalog ist, wird mit diesem Artikel
  zusammengeführt, statt ihn zu ersetzen (Editor, Parts Manager und `parts_import`).
  Der bekannte Artikel ist der mit derselben Nummer, sonst der mit derselben
  Bestellnummer vom selben Hersteller (oder der einzige Artikel mit dieser
  Bestellnummer); er behält seine Nummer, und die Dateien und Verweise des Imports
  folgen ihm. Die Werte des Imports gewinnen; was ihm fehlt, bleibt, etwa die
  Artikeldaten `Fields`, `Rows` und `Module spaces` der Schränke und Felder von
  Striebel & John. Gruppe und Untergruppe bleiben, die technischen Daten werden Zeile
  für Zeile zusammengeführt (das `Schlüssel: Wert` des Imports für denselben
  Schlüssel), Zubehör wird vereinigt. CSV-, JSON- und BMEcat-Dateien ersetzen die
  Artikel ihrer Nummern weiterhin. Parts Manager und `parts_import` laden eine große
  Datei in mehreren Anfragen hoch; eine Datei darin, die größer ist, als der
  Artikelserver annimmt (32 MB, etwa manche 3D-Makros von ABB), wird nicht gespeichert
  und genannt, der Artikel behält das daraus gelesene Modell.

### Ein EPLAN-Symbol platzieren

**Artikel importieren** öffnen und die EDZ-Datei oder das Artikel-XML des Herstellers auswählen; ein Dialog meldet das Ergebnis: für jeden Artikel, was er bekommen hat (Funktionsvorlagen, Anschlusspunkte, Bohrbild, Bild, 2D-Frontansicht, 3D-Modell, die Darstellungen seines EPLAN-Makros) und was nicht gelesen werden konnte, und **In der Artikelverwaltung zeigen** öffnet den Artikel dort. Schlägt der Import fehl, nennt der Dialog den Grund; **Fehler melden…** öffnet dann den Fehlerbericht, ausgefüllt mit dem, was der Import über die Datei weiß (auch wenn der Import etwas ausgelassen hat). Auf dem Desktop kann das Artikel-XML ein begleitendes EMA aus demselben Verzeichnis laden. Unter **Einfügezentrum → Betriebsmittel** den Artikel suchen, auswählen und dann vor dem Platzieren die Variante wählen. Jede Zeile hat eine Vorschau und listet nicht aufgelöste Eigenschaften oder Bibliotheksverweise. Ein loses EMA lässt sich auch mit **Symbolbibliothek importieren** öffnen. Ausdrücklich gekennzeichnete Fenster mit mehreren Betriebsmitteln lassen sich als native Makros platzieren.

Der Decoder liest PXF-Fenstermakros, eingebettete Zeichnungsblöcke, affine Transformationen, einfache Vektorgrafik, Text, eingebettete Bilder (bis 1 MB je Bild) und ausgewählte Eigenschaftsfelder. Seine eingebauten SPECIAL-Zuordnungen decken die SPS- und Gerätekontakte 13, 17 und 20, die Stecker- und Buskontaktformen 34, 35 und 37, die zweiseitige Form 22 mit gemeinsamer Bezeichnung und die Übersichtsform 40 ab; der zweiseitige Geräteanschlusspunkt 393 erhält wie Form 22 zwei Anschlüsse. Diese Formen verwenden die Kontaktzeichnungen der EPLAN-IEC-Symbolübersicht von 2007, S. 1–2. Die Geräteanschlusspunkte 391 und 392 neuerer Makros (Festo, EPLAN 2025), die diese Übersicht nicht enthält, sind einzelne Anschlüsse, gezeichnet wie Form 17. Ein SPS- oder Geräteanschlusspunkt der IEC-Symbolbibliothek mit einem Anschluss (die Punkte L+, M und SH der ET-200SP-Makros von Siemens) ist ein Anschluss an seinem Einfügepunkt, und eine Funktion ganz ohne Anschlusspunkt (die Hauptfunktion eines SPS-Kastens, SPECIAL 14) hat nichts anzuschließen, ebenso wenig eine Blackbox, deren Anschlusspunkte offen bleiben (`n`, die Sensoren der Ventile von Festo); sie zeichnet nur ihren Rahmen. Ein zweiseitiger Steckerkontakt dieser Bibliothek (die Buchsen und Stifte der Servoregler von Festo, außen `2:1` und innen `2:1i` bezeichnet) erhält für seine Außenseite einen Anschluss am Einfügepunkt; seine Innenseite, die das Makro nicht verdrahtet, erhält keinen. Ein SPS-Kasten, der mit seinen Kanalpunkten gezeichnet ist, wird zu einer vollständigen SPS-Baugruppe: Jeder Punkt mit Datentyp und Richtung ist ein Kanal der Karte, je Richtung und Signal in der Reihenfolge seiner Kanalbezeichnung nummeriert, sodass die Baugruppe im SPS-Navigator erscheint. Physische XYZ-Anschlusspunkte gehören weiterhin zum Schaltschrankmodell.

Verbindungssymbole eines Fenstermakros werden zu nativen Objekten: T-Knoten (SPECIAL 64, 66, 67 und 72), Winkel (70) und Doppelabzweige (69) werden zu T-Abzweigen, Ecken und Kreuzungen, Unterbrechungsstellen (8) zum Symbol der Unterbrechungsstelle mit ihrem Namen, zum Anschlusspunkt in ihrer Linie gedreht, Verbindungsdefinitionspunkte ohne Grafik (45) zu Verbindungsdefinitionspunkten und Strukturkästen (2) zu Strukturkästen mit ihrem Rechteck und ihren Aspekten. Die Arme eines Verbindungssymbols sind die Richtungen der Anschlusspunkte seiner Definition `user:eplan-lib:SPECIAL:NUMBER:VARIANT` (aus einem Projektexport), mit der Platzierung gedreht; ihre Reihenfolge ergibt die Quelle und die beiden Ziele eines T-Abzweigs. Ein Winkel ohne diese Definition verbindet so, wie die Makros von Festo ihn zeichnen (Varianten A bis D: rechts und unten, rechts und oben, oben und links, links und unten); jedes andere Verbindungssymbol ohne sie bleibt eine nicht aufgelöste Platzierung. Ein Makro mit solchen Objekten ist ein Fenstermakro, auch mit nur einem Betriebsmittel, und sein Einfügen zeichnet die automatischen Verbindungen zwischen seinen Objekten, sodass seine Verbindungen erscheinen; sie gehören zu seinem Makrokasten, sodass das Aktualisieren des Kastens sie neu zeichnet und das Zurückspeichern sie behält. Mit *Autoverbinden* verbindet der Editor auch die noch freien Anschlusspunkte mit dem Rest der Seite.

Der Importer liest lokale Pin-Slot-Verweise und in Anführungszeichen gesetzte Verweise zur Potenzialweiterleitung über Stecker/Bezeichnung. Wechselseitige, eindeutige Verweise zwischen zugeordneten statischen Kontakten desselben Betriebsmittels erzeugen native Brücken. Einseitige Regeln, fehlende Ziele, unsichere Betriebsmittelidentitäten und nicht unterstütztes Betriebsmittelverhalten bleiben Diagnosen. Der Importer hält Autoverbinden-Unterbrechungen, Kabel-/Schirm-Metadaten und Verbindungsdefinitionspunkte getrennt von Leitungsstücken. Das Quell-XML enthält nicht unbedingt eine verlegte Drahtliste von Quelle zu Ziel. [EPLAN-Anschlusslogik](https://www.eplan.help/en-us/Infoportal/Content/Plattform/2022/Content/htm/xfctdefbrowsergui_d_anschlusslogik.htm)

**Nicht aufgelöste Platzierungen** einer Artikelvariante aufklappen, um den Master, das Quellobjekt sowie die Stecker- und Klemmenbezeichnungen zu sehen. Für eine Datei oder einen ganzen Herstellerordner gibt `cargo run -p openecraft-edz --example inspect -- PATH --references` JSON-Zeilen mit nativen Pins, offenen Verweisen, Verbindungssteuerungen und dem Weiterleitungsstatus je Darstellung aus. Koordinaten an nicht aufgelösten Platzierungen sind Einfügepunkte. Eine geprüfte native Definition mit dem Schlüssel `user:eplan-lib:LIBRARY:NUMBER:VARIANT` liefert ausdrückliche Pin-Anker. Eine Platzierung in einpoliger Darstellung mit einer Bezeichnung je Pol an jedem Punkt der Definition (`1;2;3;4;5;6` für drei Pole an zwei Punkten) erhält an jedem Punkt einen Pin je Pol, in der Reihenfolge ihrer Bezeichnungen: `1` am ersten Punkt, `2` am zweiten, `3` wieder am ersten; die Bezeichnungen an einem Punkt werden als `1/3/5` geschrieben. Ein solches Symbol ist die einpolige Darstellung seines Betriebsmittels: Eine einpolige Verbindung zwischen zwei dieser Punkte steht für einen Leiter je Pol, von der ersten Bezeichnung des einen Punkts zur ersten des anderen (`2`–`1`, `4`–`3`, `6`–`5`), und die Prüfung **Einpolig / allpolig** meldet einen Leiter, den der Schaltplan nicht verbindet. Nicht registrierte PDF-Grafik kann zum Vergleich unter `user:pdf-review:LIBRARY:NUMBER` aufbewahrt werden und nimmt nicht an der Zuordnung teil.

Unvollständige Varianten lassen sich prüfen und platzieren. Fehlende Mastersymbole, nicht unterstützte Eigenschaften, Platzhalterzustände und andere nicht behandelte Objekte werden gemeldet. Eingebettete Ebeneneinstellungen sowie ausdrückliche Stiftbreiten und vordefinierte Farben werden übernommen. Eigene Paletten, exakte Strichmuster und Füllungen können von EPLAN abweichen. Die automatische Rekonstruktion der Verdrahtung eines vollständigen EPLAN-Projekts und die Umwandlung von 3D-Modellen liegen außerhalb des 2D-Decoders. Ein erneuter Import aktualisiert unbearbeitete Grafik mit kompatiblen Endpunkten. Lokale Änderungen und vorhandene Pin-Geometrien haben Vorrang vor einer widersprechenden Revision.

Die Definitionen `user:eplan-lib:LIBRARY:NUMBER:VARIANT` müssen nicht von Hand gezeichnet werden: `import_eplan_symbols --path <export.epj>` liest sie aus einem Projektexport (PXF) von EPLAN (am Inhalt erkannt, gleich welche Endung die Datei hat), der die Symbolbibliotheken der Stammdaten des Projekts enthält: die Anschlusspunkte (mit ihren Richtungen) und die Grafik jeder Variante. Es liest auch den Export einer einzelnen Symbolbibliothek (`.esl`, *Stammdaten › Symbole › Exportieren* in EPLAN), die ihre Wurzel benennt; ein Projektexport ohne Stammdaten führt die Bibliotheken ohne ihre Symbole auf. `--symbols` nennt die zu lesenden Symbole (`IEC_symbol/20/0` oder `IEC_symbol/20` für alle Varianten); ohne Angabe liest das Werkzeug die Master, die die Makros seiner Artikel nicht zuordnen konnten und für die das Projekt keine Definition hat, sodass von Hand gezeichnete oder korrigierte Definitionen bleiben; `--refresh` liest auch die Definitionen des Projekts erneut. Eine Definition mit demselben Schlüssel wird ersetzt, sodass ein geändertes Bibliothekssymbol aktualisiert wird, und das Ergebnis nennt die ersetzten Schlüssel. Derselbe Import ist der Befehl `import_eplan_symbol_definitions` des Zeichnungs-Plugins, der den Text des Exports annimmt (`xml`). Nur die gewünschten Symbole werden gelesen, sodass auch ein großer Export in Sekunden eingelesen ist. Zuvor importierte Fenstermakros und Artikel behalten ihre nicht aufgelösten Platzierungen: Importieren Sie sie erneut, um sie mit den neuen Definitionen abzubilden.

Auf dem Desktop nimmt der Editor diese Definitionen selbst aus einem Ordner mit solchen Exporten von Symbolbibliotheken: *Einstellungen › Allgemein › EPLAN-Symbolbibliotheken › Ordner wählen…* (oder dieselbe Zeile im Dialog *Artikelimport*). Ein Import einer EDZ-Datei, einer Artikeldatei oder eines Fenstermakros fügt dann die Definitionen, die seinen Makros fehlen, aus diesem Ordner dem Projekt hinzu. OpenECraft liefert keine EPLAN-Symbolbibliotheken mit; der Ordner enthält die Exporte Ihres eigenen EPLAN, und `parts_import --master_data <Ordner>` macht dasselbe auf der Kommandozeile.
