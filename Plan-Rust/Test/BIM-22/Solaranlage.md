# BIM-22 · Solaranlage auf dem Dach

Stand 26. Dezember 2026

## Plan

### Umfang

- Modulfelder auf einer Dachfläche des Dachmodells ([BIM-13](../BIM-13/Dach.md)). Photovoltaik und Solarthermie sind eigene Arten.
- Auf geneigten Dächern liegen die Module parallel zur Dachfläche. Auf Flachdächern bis 5° stehen sie aufgeständert in Reihen mit eigener Neigung und Ausrichtung. Der Reihenabstand folgt aus dem eingegebenen Sonnenhöhenwinkel und dem Gefälle des Dachs.
- Dachrand, Attika, First, Grat, Kehle, Ortgang, Gauben und Abläufe bleiben mit den eingetragenen Abständen frei.
- Ergebnisse je Feld sind Modulzahl, Modulfläche, belegte Dachfläche, Neigung, Ausrichtung, installierte Leistung und Eigenlast. Leistung und Eigenlast erscheinen nur mit belegten Moduldaten.
- Dachaufsicht, 3D, Mengen und die Angaben für das Tragwerk zeigen denselben Stand.

Nicht enthalten sind Ertrag, elektrische Auslegung und Nachweise. Den Ertrag rechnet KIONOV.buildingphysics, die Tragfähigkeit das Tragwerk.

### Datenmodell

| Angabe | Inhalt | Quelle |
|---|---|---|
| Modul | Name, Art, Breite, Länge, Dicke, Leistung, Masse | Pflicht, ein Datenblatt je Modul. Dicke, Leistung und Masse dürfen offen bleiben. |
| Feld | Dach, Dachfläche, Modul, Hoch- oder Querformat, Fuge, Aufstellung | Entwurfsangaben ohne Quelle |
| Abstände | Abstand zum Rand der Dachfläche und zu Hindernissen | Pflicht |
| Brandschutz | Abstand zur gewählten Dachkante | Ohne Angabe steht der Brandschutzabstand als offen da |
| Unterkonstruktion | Masse je Modul | Ohne Angabe bleibt die Eigenlast des Aufbaus offen |
| Belegung | Nullpunkt des Rasters und besetzte Plätze | Vom Programm berechnet |

Die Belegung wird gespeichert und bei jeder Änderung gegen das aktuelle Dach geprüft. So bleibt ein Feld nach geänderter Neigung oder verschobener Gaube stehen und zeigt, welche Module dort nicht mehr gehen. Neu verlegt wird nur auf Wunsch.

Jede Änderung ist ein Vorgang. Bedienung und KI-Agent verwenden denselben. Er wird zuerst geprüft und dann als ein Schritt übernommen, Strg+Z nimmt ihn zurück. Projekte ohne Solaranlage bleiben in der Datei unverändert.

### Abnahme

1. Satteldach mit Gaube und Flachdach mit Attika, Modulzahl, Flächen und Reihenabstand von Hand gerechnet.
2. Kein Modul ragt in eine Sperrfläche oder über den Rand. Ein zweiter Rechenweg prüft das mit Punkten im Modul.
3. Geänderte Neigung und verschobene Gaube machen betroffene Module sofort ungültig, mit Grund.
4. Bedienung am echten Einstieg in vier Fenstergrößen, Handbedienung und Fachauftrag mit gleichem Ergebnis, jede Änderung rücknehmbar.
5. Alte Projekte öffnen unverändert.
6. Prüfbilder aus dem echten Fenster, selbst angesehen.

## Umsetzung

Der Code liegt in [`src/solar.rs`](../../src/solar.rs) mit [Dachfläche und Sperrflächen](../../src/solar/flaeche.rs), [Belegung und Auswertung](../../src/solar/belegung.rs), [Fachoperation](../../src/solar/vorgang.rs), [Darstellung, Mengen und Lastangaben](../../src/solar/ansicht.rs), [Arbeitsbereich](../../src/solar/fenster.rs) und [Fachauftrag](../../src/solar/fachauftrag.rs).

- **Einstieg.** Befehl „Solaranlage“ in der Suche, Zeile „Solaranlage …“ im Projektbrowser und Rechtsklick auf das Dach. Der Rechtsklick wählt gleich die getroffene Dachfläche.
- **Belegung.** Das Programm legt ein durchgehendes Raster über die Dachfläche und vergleicht neun Lagen: je Achse unten bündig, mittig und oben bündig. Die Lage mit den meisten Modulen gilt, bei Gleichstand die mittige. Einzelne Module lassen sich in der Aufsicht wählen und weglassen.
- **Abstände.** Sie werden in der geneigten Dachfläche gemessen, auf Dächern bis 5° im Grundriss. Der Brandschutzabstand zählt waagerecht ab der Außenwandflucht der gewählten Dachkante.
- **Reihenabstand.** Für die Modullänge L, die Modulneigung β, die Sonnenhöhe γ und den Anstieg a des Dachs hinter dem Modul gilt: Abstand = (L · sin β + L · cos β · tan γ) / (tan γ + a).
- **Prüfung.** Jede Dachänderung nennt in ihrer Meldung Felder, die danach nicht mehr passen. Ungültige Module sind in Aufsicht und 3D rot und zählen in keiner Summe mit.
- **Tragwerk.** Die Liste der Tragwerksangaben zeigt die Eigenlast von Modulen und Unterkonstruktion getrennt, jeweils mit Quelle, zum Ablesen.
- **KI-Agent.** Der Fachauftrag „Solaranlage“ nutzt dieselbe Fachoperation. Fehlende Werte und Quellen benennt er. Ein neuer Wert braucht eine neue Quelle. Vorhandene Quellen verlassen den Rechner nicht.

## Handrechnung

Frei erfundene Prüfwerte: Modul 1000 × 1700 mm, 400 W, 22 kg, Fuge 20 mm. Alle Zahlen sind zusätzlich außerhalb des Programms nachgerechnet.

Satteldach 10 × 8 m, Neigung 3 : 4, Überstand 0,5 m. Eine Dachfläche misst 11 × 5,625 m. Rand 0,30 m, Hindernis 0,20 m. Die Schleppgaube ist 2 m breit und belegt waagerecht 1 bis 3 m ab Außenwand.

| Fall | Sollwert |
|---|---|
| Ohne Gaube, Hochformat | 10 Spalten × 2 Reihen = 20 Module, 34 m² |
| Ohne Gaube, Querformat | 6 × 4 = 24 Module |
| Gaube in der Mitte, Hochformat | 12 Module, 20,4 m², 4,8 kWp, 264 kg = 2,59 kN |
| Mit Unterkonstruktion 4 kg je Modul | 3,06 kN, 0,150 kN/m² |
| Gaube um 3 m verschoben | 6 von 12 Modulen ungültig |
| Ohne Gaube, Neigung auf 15° geändert | Obere Reihe mit 10 Modulen näher als 0,30 m am First |

Flachdach 12 × 8 m mit 2 % Gefälle und Attika, innen 11,28 × 7,28 m. Rand 0,50 m, Querformat, Modulneigung 15°, Sonnenhöhe 20°.

| Fall | Reihenabstand | Module |
|---|---|---|
| Waagerechtes Dach | 1,677 m | nur Formel geprüft |
| Dach steigt hinter den Modulen um 2 % | 1,590 m | 5 × 4 = 20, 34 m², im Grundriss 32,84 m² |
| Dach fällt hinter den Modulen um 2 % | 1,775 m | 5 × 3 = 15 |

## Prüfstand vor dem gemeinsamen Lauf

Dieser Stand wird mit anderen Paketen zusammengeführt und dort gemeinsam gebaut und getestet. **Der eingecheckte Stand selbst ist noch nicht übersetzt und nicht getestet.** Der letzte eigene Lauf vom 26. Dezember 2026 galt dem Stand kurz davor: 2282 Tests bestanden, 15 gescheitert, 70 ausgelassen.

Darin bestanden:

- Modulzahl, Flächen, Leistung und Last am Satteldach mit und ohne Gaube, Reihenabstand, Flachdach mit Attika in drei Ausrichtungen.
- Zweiter Rechenweg mit 441 Punkten je Modul gegen Rand und Gaube, vier Fälle.
- Verschobene Gaube, flachere Neigung und fehlendes Dach in der Fachrechnung.
- Pflicht zur Quelle, offene Werte, Himmelsrichtung nur mit belegter Nordrichtung, Dateiformat und Projekte ohne Solaranlage.
- Fachauftrag: alle Vorgänge mit fehlender Angabe, abgelehnt, veraltet, übernommen und zurückgenommen. Handbedienung und Agent liefern dasselbe Ergebnis. Es lief kein Sprachmodell.
- 3D-Ansicht reagiert auf Änderungen der Solaranlage, dazu die vorhandenen Tests für Dach, Dachentwässerung und Journal.

Zwölf der gescheiterten Tests gehörten zu diesem Paket. Sie sind korrigiert und gegengelesen, seitdem aber nicht gelaufen:

| Tests | Ursache | Korrektur |
|---|---|---|
| 8 Bedientests | Dem Testfenster fehlten die Schriften, kein Bedienschritt wurde ausgeführt | Fenster wie beim Programmstart eingerichtet. Ein erwarteter Meldungstext war außerdem falsch und ist berichtigt. |
| Ablauf, Brandschutz, Nachbarfeld | Der Ablauf lag in der freien Gasse, 20 Module waren richtig | Beide Lagen geprüft, in der Gasse und 1 m daneben. Brandschutz und Nachbarfeld kamen im Test erst danach und liefen deshalb noch nie. |
| Ablauf im Projekt | Bei 30° passt die Gaube nicht mehr ins Dach | Prüfung mit 33°. Veraltete Vorschau, Mengen und 3D-Körper kamen im Test erst danach und liefen noch nie. |
| Prüfbilder herstellen | Die Gaube lag in der falschen Dachfläche | Westseite des Haupthauses und Südseite des Anbaus |
| Abgleich der IFC-Tabellen | Zeile „Solaranlagen“ fehlte in [Schemata.md](../IFC-09/Schemata.md) | Zeile ergänzt |

Die übrigen drei: zwei bekannte Tests in `anschlussdetail`, die schon auf dem Startstand scheitern, und `ausgabetest::aufnahmen_pruefen_verwerfen_zuordnen_und_einzeln_zuruecknehmen`. Dieser fand im Gesamtlauf einen Pfad im Mediendepot nicht und bestand einzeln.

Nach dem Lauf geändert wurden außer den Tests nur zwei Stellen: Ein ungenutzter Berichtstext in `vorgang.rs` ist entfernt, und die Fensterprobe wartet bei den beiden 3D-Bildern auf das fertige Bild.

**Noch nicht im Bild geprüft.** Es gibt noch keine Aufnahme aus dem echten Fenster. Acht Prüfbilder sind in [solarbild.rs](../../src/fensterprobe/solarbild.rs) vorbereitet: Satteldach, verschobene Gaube, Flachdach, Formular, erster Schritt, Dachaufsicht und zwei 3D-Ansichten. Damit sind auch die vier Fenstergrößen und der Abgleich mit dem Designstandard am Einstieg noch offen.

## Offen

- Bedientests, Prüfbilder und Abnahme am Einstieg, siehe oben. Praxistest durch den Nutzer und ein Test mit echtem Sprachmodell stehen aus.
- Schatten von Attika, Gauben und anderen Feldern wird nicht geprüft. Der Reihenabstand gilt nur zwischen Reihen desselben Felds.
- Flachdächer nur mit Reihen in eine Richtung, noch ohne Ost-West-Aufstellung.
- Das Raster ist je Feld durchgehend. Links und rechts einer Gaube kann es sich nicht getrennt ausrichten, die gefundene Modulzahl ist deshalb nicht immer die größtmögliche.
- Brandschutzabstand nur zu Dachkanten, noch nicht zu Brandwänden innerhalb des Dachs.
- Ein anderes Dach über dem belegten Dach wird nicht als Hindernis erkannt.
- Kollektoren führen nur Außenmaße, keine Aperturfläche.
- Die Eigenlast ist im Tragwerk ablesbar, wird aber nicht automatisch als Last übernommen. Wind- und Schneelast an der Anlage fehlen.
- IFC enthält keine Module. Der Begleitbericht nennt das als Auslassung.
- Der Arbeitsbereich ist nur deutsch. Die Mengentabelle gibt es in vier Sprachen.
- Strings und Wechselrichter sind nicht ausgelegt. Den Ertrag rechnet KIONOV.buildingphysics, eine Übergabe dorthin gibt es noch nicht.

## Berührungspunkte

Kleine Einhängezeilen, mit „BIM-22“ markiert: `agent/fachauftraege.rs`, `app.rs`, `arbeitsplatz.rs`, `baukoerper/dach.rs`, `baukoerper/dach/vorgang.rs`, `bedienung.rs`, `dateien.rs`, `detail.rs`, `einstieg.rs`, `fensterprobe.rs`, `fensterprobe/fachbild.rs`, `flaeche.rs`, `journal/ausstattung.rs`, `kontext.rs`, `main.rs`, `mengen.rs`, `rahmen/browser.rs`, `raum.rs`, `raum/fenster.rs`, `tragangaben/liste.rs`.

Beim Zusammenführen zu beachten:

- `agent/fachauftraege/tests.rs` zählt die Fachaufträge. Auf diesem Zweig sind es 14 statt 13.
- `fensterprobe.rs`: Die Bilder hängen hinter `dachbild`. Neue Bilder eines anderen Pakets verschieben die Konstante `SOLARBILD`. „Erststart“ bleibt zuletzt.
- `raum/fenster/tests.rs`: Die Liste der Szenenfelder hat sieben statt sechs Einträge.
- `ifc_schema/inhalt.rs` und `Test/IFC-09/Schemata.md` gehören zusammen.
- `analyse.rs` hat die neue Lesefunktion `nordwinkel`.
