# Schaltungssimulation

Die Schaltungen eines Projekts laufen lassen: Taster und Schalter betätigen, Relais, Leuchten, Motoren, SPS und Zylinder reagieren sehen, Spannungen und Ströme ablesen.

## Was simuliert wird

Die Simulation nimmt die Schaltung aus dem Schaltplan, wie er gezeichnet ist: die
Verbindungen, die Funktionen der Betriebsmittel und die Daten ihrer Artikel.
Vorzubereiten ist nichts.

- **Quellen**: Potentiale mit einer Spannung (`+24V`, `L1` bis `L3`, `N`), Netzteile
  und Transformatoren speisen ihre Stromkreise. Gleichstrom-, Einphasen- und
  Drehstromkreise werden berechnet; jedes Potential hat seine Spannung und jedes
  Betriebsmittel seinen Strom und seine Leistung.
- **Schaltgeräte**: Taster, Schalter, Not-Halt, Sensoren und Schutzgeräte werden von
  Hand betätigt; Relais und Schütze ziehen nach ihren Zeiten an und fallen ab,
  anzugs- und rückfallverzögerte Kontakte folgen nach der Zeit des Artikels.
- **Verbraucher**: Leuchten leuchten, Motoren laufen und zeigen, ob sie im Rechts-
  oder Linkslauf drehen, Ventilspulen schalten. Ein Motor nimmt seinen Anlaufstrom
  auf, bis er seine Drehzahl erreicht hat. Dioden und LEDs leiten nur in einer
  Richtung.
- **Messgeräte und generische Funktionen**: Der Strom fließt durch ein Messgerät oder
  eine generische Funktion über die Paare von Anschlusspunkten, die ihre
  Funktionsdefinition angibt (ein direkter Energiezähler: 1:2 3:4 5:6 N:N'); so werden
  auch die Betriebsmittel dahinter gespeist.
- **Kabel**: Die Ader eines Kabels mit Länge und Querschnitt verliert Spannung: Was
  sie versorgt, bekommt weniger, als eingespeist wird
  ([Kabel, Motoren und Kontakte](#kabel-motoren-und-kontakte)).
- **SPS**: Die Ein- und Ausgänge der SPS gehören zur Schaltung, und ein Programm in
  Strukturiertem Text läuft zwischen ihnen ([die SPS und ihr Programm](#die-sps-und-ihr-programm)).
- **Bewegungen**: Die Zylinder des Fluidplans und die Bewegungen des Projekts fahren
  und betätigen ihre Positionsschalter ([Bewegungen](#bewegungen-zylinder-und-anlagenteile)).
- **Fluidtechnik**: Druckluft und Öl fließen von den Quellen durch die Ventile zu den
  Zylindern, und jeder Schlauch hat seinen Druck und seinen Durchfluss
  ([Drücke und Durchflüsse](#drücke-und-durchflüsse)).

Werte, für die das Projekt keine Daten hat, etwa die Leistung einer Leuchte ohne
Artikel, werden angenommen und im Bericht *Simulation: angenommene Werte* gelistet.

## Der Arbeitsbereich Simulation

*Werkzeuge › Simulation* öffnet den Arbeitsbereich, **F5** startet und beendet die
Simulation. Solange sie läuft, zeigt die Seite die Schaltung in Farben:

| Farbe | Bedeutung |
| --- | --- |
| Rot | Spannungsführend: Eine Quelle erreicht den Draht; ein Schlauch unter Druck |
| Blau | Rückleiter; ein Schlauch ohne Druck |
| Grau | Spannungsfrei: Keine Quelle erreicht den Draht |
| Orange | In Betrieb: eine Leuchte, die leuchtet, ein Motor, der läuft, eine Spule, die ein ist |
| Grün | Betätigt: ein Kontakt mit dem Weg, den er schließt, ein Ventil, das geschaltet hat, ein Zylinder, der seinen Anfang verlassen hat |
| Magenta | Ein Betriebsmittel mit einem Fehler oder auf dem Weg eines Kurzschlusses |

- Ein Klick auf einen Taster drückt ihn kurz, **Umschalt+Klick** hält ihn gedrückt.
  Ein Klick auf einen Schalter, ein Schutzgerät oder einen Sensor schaltet ihn um.
- *Pause* hält die Zeit an, *Einzelschritt* lässt 10 ms vergehen und *Zurücksetzen*
  beginnt im Ruhezustand. *Simulationsgeschwindigkeit* verlangsamt die Zeit bis auf
  1/100, um einem Relais beim Anziehen zuzusehen.
- Das Fenster *Simulationssteuerung* listet die Betriebsmittel mit Zustand, Spannung
  und Strom, die Bewegungen und die Szenarien des Projekts.
- Solange die Simulation läuft, lassen sich die Seiten nicht bearbeiten: mit F5
  beenden, die Schaltung ändern und wieder starten. Ein Projekt, das ein Befehl
  ändert, beginnt wieder im Ruhezustand.

## Spannungen, Ströme und das Zeitdiagramm

Der Mauszeiger über einem Draht oder einem Symbol liest dort Spannung, Strom und
Leistung ab, wie ein Messgerät. Perlen laufen in Stromrichtung die Drähte entlang.

Die Ader eines Kabels zeigt außerdem die Spannung, die sie verliert, in Volt und in
Prozent der eingespeisten, und ein Motor seine Drehzahl in Prozent. Ein Schlauch
zeigt seinen Druck und seinen Durchfluss, ein Ventil oder eine Armatur, was
hindurchfließt, und ein Zylinder den Druck auf seinem Kolben und die Geschwindigkeit
des Kolbens.

Das Fenster *Zeitdiagramm* zeichnet die Zustände der Betriebsmittel, die Ein- und
Ausgänge der SPS und den Weg der Bewegungen über der Zeit. **Alt+Klick** auf einen
Draht oder ein Symbol nimmt dessen Spannung oder Strom als Messstelle auf, auf einen
Schlauch dessen Druck; ein zweiter Alt+Klick nimmt sie wieder weg.

*Export* speichert die Seite oder alle Seiten im simulierten Zustand (SVG, PDF), das
Zeitdiagramm (SVG) und die aufgezeichneten Werte (CSV).

## Szenarien

Ein Szenario ist eine Liste von Schritten, die Betriebsmittel betätigen, Zeit
vergehen lassen und sagen, was erwartet wird. Ein Projekt behält seine Szenarien; sie
werden im Fenster *Simulationssteuerung* geschrieben und abgespielt, und die
Projektprüfung spielt jedes ab und meldet, was es nicht erwartet hat. Eine später
geänderte Schaltung wird so mit jeder Prüfung wieder getestet.

```text
press -S3; wait 0.2; release -S3
wait 0.3
expect -K1 on; expect -M1 forward; expect -P1 works
expect -K1 current > 0.05
```

| Schritt | Was er tut |
| --- | --- |
| `press -S1`, `release -S1` | Drückt einen Taster und lässt ihn los |
| `set -S1 on`, `set -S1 off` | Stellt einen Schalter, ein Schutzgerät oder einen Sensor |
| `wait 0.5`, `wait 200ms` | Lässt Zeit vergehen |
| `expect -K1 on`, `off`, `works`, `idle` | Der Zustand eines Betriebsmittels, oder ob ein Verbraucher arbeitet |
| `expect -M1 forward`, `reverse` | Die Drehrichtung eines Motors |
| `expect -P1 voltage > 20`, `current < 1`, `power > 2` | Eine Spannung (V), ein Strom (A) oder eine Leistung (W) |
| `set Reset on`, `set Level 40`, `free Reset` | Setzt eine Variable der SPS von Hand und gibt sie wieder frei |
| `expect Fault on`, `expect Count = 3` | Eine Variable der SPS |
| `fault -M1 short`, `open`, `earth`, `blocked`, `repair -M1` | Baut einen Fehler in ein Betriebsmittel ein und behebt ihn |
| `set -MM1 100`, `expect -MM1 on`, `expect Part > 50` | Stellt eine Bewegung (Prozent ihres Weges) und erwartet, wo sie ist |

Schritte werden durch `;` oder Zeilenumbrüche getrennt; eine Zeile, die mit `#`
beginnt, ist ein Kommentar.

## Die SPS und ihr Programm

Die Eingänge der SPS lesen die Spannungen der Schaltung, ihre Ausgänge speisen sie.
Das Fenster *SPS-Programm* enthält ein Programm in **Strukturiertem Text**
(IEC 61131-3) und seine Zykluszeit; das Programm nennt die Ein- und Ausgänge bei
ihrem symbolischen Namen oder ihrer Adresse.

```text
VAR
    Eject : TP;
    Stuck : TON;
END_VAR
Eject(IN := Part_present AND Motor_running, PT := T#300ms);
Valve := Eject.Q;
Stuck(IN := Part_present, PT := T#2s);
IF Stuck.Q THEN
    Fault := TRUE;
ELSIF Reset THEN
    Fault := FALSE;
END_IF;
```

- Die Sprache kennt Zuweisungen, `IF`, `CASE`, `FOR`, `WHILE` und `REPEAT`, die
  Zeitglieder `TON`, `TOF` und `TP`, die Zähler `CTU` und `CTD`, die Flanken `R_TRIG`
  und `F_TRIG` und die Flipflops `SR` und `RS`.
- Solange die Simulation läuft, listet das Fenster die Eingänge, Ausgänge und
  Variablen mit ihren Werten. Ein Wert wird dort von Hand gesetzt, und ein Klick auf
  einen Ein- oder Ausgang auf der Seite setzt ihn ebenfalls; der nächste Klick gibt
  ihn wieder frei.
- Ohne Programm sind die Ausgänge, was von Hand gesetzt wird.
- Die Projektprüfung meldet ein Programm, das sich nicht lesen lässt, mit seiner
  Zeile.

## Eine externe SPS

Statt mit dem Programm des Projekts kann die Simulation mit einer SPS außerhalb von ihr
laufen: TwinCAT 3 auf diesem oder einem anderen Rechner, PLCSIM Advanced, eine Soft-SPS.
Ein Plugin bindet sie über ein **SPS-Gateway** an ([SPS-Gateways](../plugins.md#sps-gateways));
das Beispiel-Plugin `examples/plugins/plc_gateway_twincat` bindet TwinCAT 3 über ADS an.

- *Simulationssteuerung › SPS* wählt die SPS: *Eingebautes Programm* oder ein Gateway
  eines Plugins, mit seinen Einstellungen (etwa der AMS Net ID). Die Wahl bleibt beim
  Rechner, nicht beim Projekt.
- *Im Gleichschritt* läuft ein Zyklus der SPS je Zyklus der Simulation, sodass ein
  Szenario dasselbe Ergebnis gibt wie mit dem eingebauten Programm. *Mit eigener Uhr*
  lässt die SPS für sich laufen: die Simulation folgt der Uhr des Computers in Echtzeit,
  und *Simulationsgeschwindigkeit* bleibt bei Echtzeit.
- Bevor ein Gateway sein Programm zum ersten Mal startet, fragt der Editor, und er fragt
  wieder, wenn sich das Programm ändert.
- Der Editor wartet neben seinem Fenster auf die SPS, das bedienbar bleibt, während die
  SPS sich verbindet, langsam oder gar nicht antwortet. Eine Zeile unter der SPS sagt,
  was sie tut: die Zyklen und die Zeit, die jeder braucht, wie lange schon gewartet
  wird, die Namen, die sie nicht kennt, den Fehler, der sie angehalten hat. Das Fenster
  *SPS-Programm* sagt, dass sein Programm nicht das laufende ist.
- *Abspielen* spielt ein Szenario mit der SPS neben dem Fenster ab, mit seinem
  Fortschritt und *Abbrechen*.
- Auf der Kommandozeile nimmt `simulate` die Parameter `plc`, `plc_args` und
  `all_scenarios` und spielt jedes Szenario des Projekts mit der SPS ab;
  `list_plc_backends` listet die SPSen und ihre Einstellungen. Der MCP-Server startet ein
  Gateway nur mit `mcp --allow-plc <names>`. Die Projektprüfung spielt die Szenarien mit
  dem eingebauten Programm, damit sie auf jedem Rechner dasselbe Ergebnis gibt.

## Schutzgeräte und Fehler

Ein Leitungsschutzschalter, eine Sicherung oder ein Motorschutzschalter mit einem
Artikel löst aus, wie seine Kennlinie es sagt: Er trägt eine Überlast eine Zeit lang
und öffnet einen Kurzschluss sofort. Der Kurzschlussstrom des Einspeisepunkts
([elektrische Berechnungen](calculations.md#elektrische-berechnungen-und-nachweise))
begrenzt, was das Netz liefert.

Ein Fehler wird mit der rechten Maustaste im Fenster *Simulationssteuerung* in ein
Betriebsmittel eingebaut, oder durch den Schritt eines Szenarios: ein
**Kurzschluss**, eine **Unterbrechung** oder ein **Erdschluss**; ein Motor kann
außerdem **blockiert** sein. Die Seite zeigt das Betriebsmittel in Magenta, und der
Editor meldet, welches Schutzgerät bei welchem Strom ausgelöst hat.

Ein Weg ohne Widerstand zwischen zwei Potentialen verschiedener Spannung oder über ein
Netzteil oder einen Transformator ist ein Kurzschluss: ein Taster zwischen zwei
Phasen, ein Kontakt, der +24V und 0V verbindet, ein Betriebsmittel mit einem Fehler.
Der Editor meldet ihn mit den Potentialen, die er verbindet, und den Betriebsmitteln,
die ihn bilden, und die Seite zeigt diese Betriebsmittel in Magenta, solange er
besteht. Ein Schutzgerät auf dem Weg löst aus; ohne eines besteht der Kurzschluss,
bis der Weg sich öffnet.

## Kabel, Motoren und Kontakte

- **Spannungsfall**: Die Ader eines Kabels mit Länge und Querschnitt hat den
  Widerstand ihres Leiters bei Betriebstemperatur. Was sie versorgt, bekommt weniger
  Spannung, und ein Relais hinter einem zu langen Kabel zieht nicht an. Der Bericht
  *Simulation: Spannungsfall der Kabel* listet den Strom und den Verlust jeder Ader.
  Die Drähte im Schaltschrank haben keinen Widerstand.
- **Motoranlauf**: Ein Motor nimmt seinen Anlaufstrom auf und erreicht seine Drehzahl
  in seiner Hochlaufzeit, mit weniger Spannung später. Die Eigenschaften
  *Anlaufstromverhältnis* und *Hochlaufzeit* des Motors legen beides fest, oder die
  Zeile `Locked rotor current` der technischen Daten seines Artikels (`6 x In` oder
  ein Strom); ohne Daten nimmt die Simulation das 5-Fache des Bemessungsstroms und
  0,5 s an. Ein blockierter Motor behält seinen Anlaufstrom, bis sein Schutzgerät
  auslöst.
- **Kontaktprellen**: Mit *Kontakte prellen beim Schließen* im Fenster
  *Simulationssteuerung* öffnet und schließt ein Kontakt, der schließt, noch zweimal,
  bevor er geschlossen bleibt. Die Eigenschaft *Prellzeit* des Betriebsmittels legt
  die Zeit in ms fest; ohne sie prellen Relais und Schütze 3 ms, Taster und Schalter
  5 ms.

## Bewegungen: Zylinder und Anlagenteile

Eine Bewegung ist, was die Schaltung bewegt. Sie braucht ihre Zeit und betätigt
Positionsschalter auf einem Teil ihres Weges.

- **Zylinder** des [Fluidplans](fluid-and-process.md#fluidtechnik) fahren von
  selbst: Ein Zylinder, den eine Quelle erreicht, fährt durch die Drücke auf seinem
  Kolben, so schnell es seine Ventile und Schläuche zulassen
  ([Drücke und Durchflüsse](#drücke-und-durchflüsse)). Ein Zylinder ohne Quelle fährt
  in einer Sekunde aus, solange die Spule seines Ventils ein ist, und fährt durch
  seine Feder oder die zweite Spule zurück. Die mit dem Zylinder verknüpften
  Positionsschalter sind an den Enden seines Weges betätigt.
- **Bewegungen des Projekts** beschreiben den Rest der Anlage: einen Schlitten, ein
  Teil auf einem Förderband, einen Füllstand. *Simulationssteuerung › Bewegungen ›
  Neue Bewegung* nimmt die Betriebsmittel, die sie vorwärts und zurück bewegen (ein
  Motor im Linkslauf bewegt sie zurück), die Zeit für den Weg und die
  Positionsschalter mit dem Teil des Weges, auf dem sie betätigt sind, in Prozent:
  `-BG1 95-100, -BG2 0-5`.
- Das Fenster zeigt, wo eine Bewegung ist, und sein Schieber stellt sie von Hand
  dorthin. Das Zeitdiagramm zeichnet ihren Weg, und der Mauszeiger über einem
  Zylinder liest seine Position ab.

## Drücke und Durchflüsse

Die Fluidpläne werden mit der Schaltung berechnet: Jeder Schlauch ist eine Leitung
mit einem Druck, und was zwei Leitungen verbindet, lässt einen Durchfluss durch, der
mit dem Druck wächst, den er verliert.

- **Quellen**: Eine Druckluftversorgung, eine Pumpe oder ein Kompressor speist seine
  Leitung mit dem *Betriebsdruck* des Betriebsmittels, sonst mit dem Druck des
  Projekts (ohne Daten 6 bar bei Druckluft und 160 bar bei Öl). Eine Pumpe oder ein
  Kompressor fördert, solange das verknüpfte Betriebsmittel arbeitet. Tanks und
  Schalldämpfer liegen auf 0 bar, ebenso ein Entlüftungsanschluss eines Ventils, an
  dem nichts angeschlossen ist.
- **Ventile**: 3/2-, 4/2- und 5/2-Wegeventile folgen ihren Spulen: Ein Ventil mit
  einer Spule geht durch seine Feder zurück, eines mit zwei Spulen bleibt, wohin die
  letzte es gestellt hat. Ein Rückschlagventil lässt in einer Richtung durch, ein
  Drosselrückschlagventil drosselt eine Richtung, und ein Druckregelventil oder eine
  Wartungseinheit mit einem *Betriebsdruck* hält ihn hinter sich.
- **Volumenstrom**: Die Eigenschaft *Volumenstrom* eines Ventils oder einer Armatur
  ist, was bei 1 bar Druckverlust hindurchfließt (Druckluft in Normlitern pro
  Minute); die Schläuche zählen mit ihrer Länge und ihrer *Nennweite*.
- **Zylinder**: *Kolbendurchmesser*, *Kolbenstangendurchmesser* und *Hub* geben die
  Kräfte und das Volumen, das zu füllen ist (ohne Daten 32 mm und 100 mm, bei Öl
  50 mm und 200 mm). Ein Zylinder fährt, wenn die Drücke seine Reibung überwinden,
  und ein einfachwirkender fährt durch seine Feder zurück. Ein Drosselventil in
  seiner Leitung bremst ihn.
- Der Mauszeiger liest den Druck und den Durchfluss eines Schlauchs und die
  Geschwindigkeit eines Kolbens ab, der Bericht *Simulation: Drücke und Durchflüsse*
  listet sie im Ruhezustand und nach jedem Szenario, und der Bericht *Simulation:
  angenommene Werte*, was keine Daten hatte.
- Eine Bewegung des Projekts mit dem Namen eines Zylinders tritt an die Stelle der
  Bewegung, die die Simulation ableitet.

## Berichte, Prüfungen und die Kommandozeile

- Berichte: *Simulation: Spannungen und Ströme* (die Schaltung im Ruhezustand und
  nach jedem Szenario), *Simulation: Spannungsfall der Kabel*, *Simulation: Drücke
  und Durchflüsse*, *Simulation: Szenarien* und *Simulation: angenommene Werte*.
- Prüfungen: *Simulationsszenarien*, *SPS-Programm der Simulation* und *Bewegungen
  der Simulation* gehören zur [Projektprüfung](reports-and-checks.md#projektprüfung).
- Die [Kommandozeile und der MCP-Server](../command-line.md) simulieren ohne Fenster:
  `simulate` spielt Schritte oder ein Szenario ab und antwortet mit dem Zustand der
  Schaltung, `simulation_step` geht Schritt für Schritt weiter.
  `set_simulation_scenario`, `set_plc_program`, `set_simulation_motion` und
  `set_simulation_options` schreiben, was das Projekt behält.
- [Plugins](../plugins.md#rust-plugins) fügen Gerätemodelle hinzu, die der
  Simulation sagen, was ein Symbol in der Schaltung ist.

```bash
openecraft-cli -p conveyor.oec simulate --steps "press -S3; wait 0.5; expect -M1 forward"
openecraft-cli -p conveyor.oec simulate --scenario "Part ejected"
openecraft-cli -p conveyor.oec export --format simulation_timing --options "scenario=Part ejected" --path timing.svg
```

## Beispiele und Grenzen

Das Beispiel *4 · Förderband mit SPS und Schaltschrank* hat Szenarien, ein
SPS-Programm und ein Teil, das auf dem Förderband wandert; *5 · Elektropneumatische
Presse* bewegt ihre Zylinder über ihre Ventile.

Die Simulation berechnet die Zustände zwischen den Schaltereignissen mit einfachen
Modellen: Der Anlaufstrom eines Motors fällt in Stufen, Kontakte prellen in gleichen
Abständen, und ein Durchfluss ist dem Druck proportional, den er verliert; Druckluft
gilt dabei als inkompressibel. Sie lässt die Reaktanz der Kabel und den Widerstand
der Drähte im Schaltschrank aus, ebenso Druckbegrenzungsventile, Druckspeicher und
R&I-Symbole. Sie unterstützt die Planung und ersetzt nicht die Prüfung der Anlage.
