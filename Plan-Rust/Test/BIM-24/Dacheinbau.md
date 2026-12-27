# BIM-24 · Dachfenster, Lichtkuppeln und Durchdringungen

Stand 27. Dezember 2026

## Plan

### Umfang

- Einbauten in den Dachflächen des Dachmodells ([BIM-13](../BIM-13/Dach.md)): Dachfenster im geneigten Dach, Lichtkuppel und Dachausstieg im Flachdach, Lüfter und Kamin in jedem Dach.
- Lichtkuppel, Lüfter und Kamin gibt es rechteckig und rund.
- Jeder gültige Einbau schneidet eine Öffnung in den Dachkörper. 3D, Schnitt, Netto-Dachfläche, Schichtmengen und IFC lesen dieselbe Öffnung.
- Der Einbau bleibt bei jeder Dachänderung an seiner Stelle. Passt er dort nicht mehr, ist er sofort als ungültig markiert, mit Grund und ohne Öffnung.

Nicht enthalten sind Nachweise zu Wärme, Schall, Brand und Tragwerk.

### Datenmodell

| Angabe | Inhalt | Quelle |
|---|---|---|
| Lage | Dach und Mitte im Grundriss. Die Dachfläche bestimmt das Programm aus der Lage. | Entwurfsangabe |
| Maße | Breite entlang der Traufe, Länge bergauf in der Dachfläche. Bei Lüfter und Kamin waagerecht. | Entwurfsangabe |
| Höhe | Aufkeilrahmen oder Aufsatzkranz über der Dachfläche, bei Lüfter und Kamin die Oberkante | Entwurfsangabe |
| Öffnungsart | Fest, Schwing-, Klapp-, Klapp-Schwingflügel oder aufstellbar, je nach Art | Ohne Angabe offen |
| Mindestabstand | Abstand in der Dachfläche zu Dachlinien, Gauben, Abläufen und anderen Einbauten | Pflicht, sonst offen |
| Produkt | Hersteller, Bezeichnung, U-Wert, g-Wert, Schalldämmmaß | Pflicht, sonst offen |

Das Programm schlägt keine Werte vor. Projekte ohne Dacheinbauten bleiben in der Datei unverändert.

### Abnahme

1. Öffnung, Abstände, Netto-Dachfläche und Körper am Satteldach und am Flachdach von Hand gerechnet.
2. Einbauten über First, Traufe, Ortgang, Grat, Kehle oder Attika, auf Gaube, Ablauf oder einem anderen Einbau werden mit Grund abgelehnt.
3. Neue Gaube und geänderte Neigung machen betroffene Einbauten sofort ungültig, Strg+Z stellt beides wieder her.
4. Handbedienung und Fachauftrag liefern dasselbe Ergebnis. Bedienung am echten Einstieg in vier Fenstergrößen.
5. Alte Projekte öffnen und speichern unverändert.
6. Prüfbilder aus dem echten Fenster, selbst angesehen.

## Umsetzung

Der Code liegt in [`src/dacheinbau.rs`](../../src/dacheinbau.rs) mit [Lage und Prüfung](../../src/dacheinbau/pruefung.rs), [Fachoperation](../../src/dacheinbau/vorgang.rs), [Körpern](../../src/dacheinbau/koerper.rs), [Darstellung und Mengen](../../src/dacheinbau/ansicht.rs), [Arbeitsbereich](../../src/dacheinbau/fenster.rs), [Fachauftrag](../../src/dacheinbau/fachauftrag.rs) und [IFC](../../src/ifc/dacheinbau.rs).

- **Einstieg.** Befehl „Dachfenster und Einbauten“ in der Suche, Zeile im Projektbrowser und Rechtsklick auf das Dach. Ein Rechtsklick auf einen Einbau bietet Bearbeiten und Entfernen an.
- **Bedienung.** Ein Klick in der Dachaufsicht wählt die Stelle. Angeboten werden nur Arten, die zur Neigung passen. Im Formular versetzt ein weiterer Klick den Einbau. Die Vorschau zeigt Öffnungsfläche und Abstände. Ihr Ergebnis oder der Grund, warum es nicht geht, steht fest über den Knöpfen.
- **Öffnung.** Dachkörper nehmen jetzt auch runde und schräg liegende Aussparungen auf. Eine runde Öffnung ist ein 24-Eck mit der Fläche des Kreises.
- **Grenze flach oder geneigt.** 5°, wie im Dachmodell. Das ist eine Programmgrenze und kein Normwert.
- **Steg.** Zwischen Öffnung und Rand der Dachfläche bleibt mindestens 1 cm, damit der Dachkörper geschlossen bleibt. Das ist kein fachlicher Mindestabstand.
- **Innenwände.** Eine Innenwand darf unter einer Dachfläche mit Öffnung anschließen, solange die Öffnung nicht über der Wand liegt. Bisher war jede Dachfläche mit Öffnung gesperrt.
- **IFC.** Öffnung als IfcOpeningElement. Dachfenster und Lichtkuppel als IfcWindow, Dachausstieg als IfcDoor, Kamin als IfcChimney, Lüfter als IfcBuildingElementProxy. Ungültige Einbauten fehlen in der Datei.
- **KI-Agent.** Der Fachauftrag „Dachfenster und Einbauten“ nutzt dieselbe Fachoperation. Fehlende Werte und Quellen benennt er. Vorhandene Quellen verlassen den Rechner nicht.
- **Andere Belegungen.** `dacheinbau::umrisse(book, dach)` liefert Umriss, Oberkante und Gültigkeit aller Einbauten eines Dachs.

## Handrechnung

Frei erfundene Prüfwerte. Satteldach 10 × 8 m, Neigung 3 : 4 (cos 0,8), Überstand 0,5 m, Traufe 3 m. Beide Dachflächen messen zusammen 2 × 11 × 5,625 = 123,75 m².

| Fall | Sollwert |
|---|---|
| Dachfenster 780 × 1400 mm, Mitte 2 m vor der Traufflucht | Öffnung 1,092 m², im Grundriss 0,78 × 1,12 m |
| Abstand zum First | 1,44 / 0,8 = 1,80 m |
| Abstand zur Traufkante mit Überstand | 1,94 / 0,8 = 2,425 m |
| Abstand zum Ortgang | 5,11 m |
| Netto-Dachfläche | 122,658 m² |
| Oberkante des Rahmens, 100 mm hoch | 4,5 + 0,7 · 0,6 + 0,1 · 0,8 = 5,00 m |
| Lüfter Ø 200 mm | im Grundriss 0,03142 m², in der Dachfläche 0,03927 m² |
| Kamin 400 × 400 mm, 1,2 m hoch | Öffnung 0,16 / 0,8 = 0,20 m², Oberkante 5,70 m |
| Zwei Dachfenster, Mitten 1,5 m auseinander | 0,72 m Abstand, bei verlangten 0,80 m abgelehnt |
| Neigung auf 60° geändert | Öffnung im Grundriss 0,70 m tief |

Flachdach 12 × 8 m mit 2 % Gefälle und Attika, innen 11,28 × 7,28 m.

| Fall | Sollwert |
|---|---|
| Lichtkuppel 1200 × 1200 mm in der Mitte | Öffnung 1,44 m², 3,041 m bis zur Attika |
| Ablauf 2 m neben der Mitte der Kuppel | 1,400 m Abstand |
| Runde Kuppel Ø 1200 mm | 1,131 m² |

## Prüfstand

Stand 27. Dezember 2026, Arbeitszweig auf Grundlage 579c7e0.

- **Tests:** 2.416 bestanden, keiner gescheitert, 72 übersprungen. Der Ausgangsstand hatte 2.382 bestandene Tests. Alle 34 neuen Tests bestehen. Neu übersprungen ist nur der Test, der die IFC-Prüfdateien schreibt.
- **Bedienung:** Einsetzen, Ändern, Entfernen, Tastatur und Kontextmenü mit echten egui-Ereignissen geprüft. Meldung und Knöpfe bleiben in vier Fenstergrößen sichtbar.
- **IFC:** Satteldach und Flachdach in IFC4 und IFC4X3_ADD2 mit IfcOpenShell 0.8.5 gelesen. Die Öffnungsflächen aus den Körpern stimmen mit der Handrechnung überein: 1,3313 m² am Satteldach und 2,88 m² am Flachdach. Oberkanten, Klassen und Geschosszuordnung stimmen ebenfalls. Die Schemaprüfung mit Regeln meldet keine Fehler.

Die Gegenprüfung lässt sich wiederholen. `KIONOV_BIM24_ZIEL` nennt einen vorhandenen Ordner für die Prüfdateien:

```
cargo test --release ifc_pruefdateien_schreiben -- --ignored
python Test/BIM-24/Gegenpruefung.py <Ordner>
python -m ifcopenshell.validate --rules <Datei>
```

### Bilder

Sechs Bilder aus dem echten Fenster bei 1440 px, alle angesehen. Der Aufruf lautet `kionov-plan.exe --fensterprobe=1440 --pruefab=286`. Die Nummer verschiebt sich, sobald davor weitere Bilder hinzukommen.

| Bild | Zu sehen |
|---|---|
| Dacheinbau-Satteldach-3D | Zwei Dachfenster, Lüfter und Kamin in derselben Dachfläche |
| Dacheinbau-Flachdach-3D | Eckige und runde Lichtkuppel, Dachausstieg und Lüfter hinter der Attika |
| Dacheinbau-Bereich | Vier Einbauten über dem blassen Grundriss, 2,53 m² Öffnungen, Abstände je Einbau |
| Dacheinbau-Formular | Maße und Öffnungsart, Meldung fest über den Knöpfen |
| Dacheinbau-Dachaenderung | Nach einer neuen Schleppgaube ist nur Dachfenster 1 ungültig, Öffnungen noch 1,44 m² |
| Dacheinbau-Schnitt | Öffnung im Dachaufbau mit Rahmen und Glas |

Die erste Bildreihe zeigte vier Mängel, die behoben sind: Die Meldung lag unter dem sichtbaren Bereich, das Dach verdeckte den Grundriss, Abstände waren missverständlich beschriftet, und Kamin und Lüfter hatten keine erkennbaren Kanten.

## Offen

- Solaranlage (`src/solar/`) und Gründach (`src/gruendach/`) lesen die Einbauten noch nicht als Hindernis. Module und Begrünung können darüber liegen. Die Lesefunktion `umrisse` steht dafür bereit.
- Auf einem Flachdach mit Dachplatte öffnet der Einbau nur den Dachaufbau, nicht die Platte des Gebäudes darunter. Die Spalte und die Vorschau nennen das als offen.
- Das Dachmodell teilt eine Dachfläche neben einem Anbau manchmal in zwei Stücke. Ein Einbau über dieser Trennlinie wird abgelehnt. Die Linie ist in der Aufsicht blass zu sehen.
- Die Öffnung geht lotrecht durch das Dach. Eine unten lotrechte und oben waagrechte Laibung ist nicht abgebildet.
- Eindeckrahmen, Flügel, Innenfutter, Laibung und Dämmanschluss sind nicht modelliert. Rahmenbreite, Glasdicke und Wölbung sind nur Darstellung.
- Sparren und Wechsel werden nicht berücksichtigt.
- Ein Kamin oder Lüfter beginnt an der Dachunterseite. Der Schacht im Gebäude fehlt.
- Der Rechtsklick auf das Dach trifft im Grundriss nur Dachlinien und Überstand. Im Gebäude führt der Weg über Browser oder Suche.
- Belichtung, Sonnenschutz und Bestellliste kennen die Dachfenster noch nicht. Energie- und Schallkennwerte werden nicht übergeben.
- Der Haken „Dachfenster“ im alten Hausausbau bleibt davon getrennt.
- Der Arbeitsbereich ist nur deutsch. Die Mengentabelle gibt es in vier Sprachen.
- Praxistest, Fachabnahme und ein Test mit echtem Sprachmodell stehen aus. Die IFC-Dateien sind mit IfcOpenShell geprüft, aber in keinem anderen CAD- oder BIM-Programm geöffnet.
- Öffnet man einen Einbau zum Ändern, steht „Die Angaben zum Dacheinbau sind unverändert.“ sofort in Rot. Das ist ein Hinweis und kein Fehler, die Farbe ist noch anzupassen.
- Der IFC-Export gibt jedes Dach als `GABLE_ROOF` aus, auch ein Flachdach. Das war schon vor diesem Paket so.

## Berührungspunkte

Einhängezeilen, mit „BIM-24“ markiert: `agent/fachauftraege.rs`, `app.rs`, `arbeitsplatz.rs`, `baukoerper.rs`, `baukoerper/dach.rs`, `baukoerper/dach/flaechen.rs`, `baukoerper/dach/vorgang.rs`, `baukoerper/geometrie.rs`, `baukoerper/wandform/koerper.rs`, `bedienung.rs`, `dateien.rs`, `detail.rs`, `einstieg.rs`, `fensterprobe.rs`, `fensterprobe/fachbild.rs`, `flaeche.rs`, `ifc.rs`, `ifc_schema/inhalt.rs`, `ifc_schema/tabelle.rs`, `journal/ausstattung.rs`, `kontext.rs`, `main.rs`, `mengen.rs`, `rahmen/browser.rs`, `raum.rs`, `raum/fenster.rs`, `schnittbild.rs`.

Beim Zusammenführen zu beachten:

- `agent/fachauftraege/tests.rs` zählt die Fachaufträge, hier 19 statt 18.
- `fensterprobe.rs`: Die Bilder hängen hinter `solarbild`. „Erststart“ bleibt zuletzt.
- `raum/fenster/tests.rs`: Die Liste der Szenenfelder hat acht statt sieben Einträge.
- `ifc_schema/inhalt.rs`, `ifc_schema/tabelle.rs` und `Test/IFC-09/Schemata.md` gehören zusammen, auch die Summen.
- `Dach::bericht` und `Dach::kurzbericht` brauchen jetzt das Projekt, damit die Öffnungen abgezogen werden.
