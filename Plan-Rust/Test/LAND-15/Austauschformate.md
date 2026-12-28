# LAND-15 · Flurstücke als DXF und GML austauschen

28. Dezember 2026 · nur erfundene Daten · [Handrechnung](Handrechnung.md) · [Prüffall](../LAND-03/Flurstuecke.geojson) · [Austausch](../../src/grundstueck/austausch.rs) · [DXF](../../src/grundstueck/austausch/dxf.rs) · [GML](../../src/grundstueck/austausch/gml.rs) · [Umfang](../../src/grundstueck/austausch/umfang.rs) · [Tests](../../src/grundstueck/austausch/tests.rs)

**Prüfstand:** Die Sollwerte standen vor der Umsetzung fest. **Die Tests sind noch nicht gelaufen**, sie folgen im gemeinsamen Lauf der LAND-Pakete. Bis dahin ist keine Zahl aus dem Programm mit der Handrechnung verglichen. In einem CAD- oder GIS-Programm wurde noch keine Datei geöffnet.

## Bedienung

**Standort → Kataster und OSM → Flurstücke**

1. Unter **Weitergeben** GeoJSON, DXF oder GML wählen. Darunter steht sofort, was die Datei enthält, was fehlt, was im Projekt nicht bekannt ist und was andere Programme nur eingeschränkt lesen.
2. **Datei schreiben …** fragt nach dem Ort. PLAN verschickt nichts.
3. **Austausch einlesen …** nimmt alle drei Formate an und erkennt sie am Inhalt. **Übernehmen** schreibt das Ergebnis als einen Schritt, Strg+Z nimmt ihn zurück.

Der KI-Agent bekommt keinen neuen Auftrag. Das Schreiben ändert kein Projekt, und eine Datei zum Einlesen wählt immer eine Person aus. Eingelesene Entwürfe sieht und bearbeitet er wie bisher über **Flurstücke und Umgebung**.

## Umfang je Format

| Angabe | GeoJSON | DXF | GML |
| --- | --- | --- | --- |
| Amtliche Flurstücke mit Innenringen | Polygon | Geschlossene Polylinien, Innenringe auf eigenem Layer | Polygon mit `interior` |
| Entwürfe | eigene Objekte, Status „entwurf“ | eigene Layer, Beschriftung „… · Entwurf“, Status in den Zusatzdaten | eigene Objektart `Flurstuecksentwurf`, Name „… · Entwurf“ |
| Umgebung | Punkt, Linie, Fläche | Punkt oder Polylinie, ein Layer je Art | Objektart `Umgebungsobjekt` |
| Bezugssystem | Feld `crs` | nur als Text und im Projektstand | `srsName` an jeder Geometrie |
| Einheit | Meter laut Bezugssystem | `$INSUNITS` = 6, Meter | `uomLabels` „m m“ |
| Kennung, Status, Herkunft, Fläche, Quelle | Eigenschaften | Zusatzdaten (XDATA) an jeder Linie. Die Quelle des Katasters steht auch als Text in der Zeichnung. | eigene Elemente |
| Stand, Höhen und Höhensystem der Umgebung | Eigenschaften | Zusatzdaten, Höhen auch in der Beschriftung | eigene Elemente |
| Entwurfsschritte, Flächenangaben, Kontrollstrecken, Auswahl, Lage | liest nur PLAN | liest nur PLAN | liest nur PLAN |

**In keinem Format enthalten:** Auflagen, Ausnahmen, Freigaben, die Festlegung des Baugrundstücks, Kontextdateien und das Luftbild selbst. Vom Luftbild gehen Rahmen und Lage mit.

**Nicht bekannt:** Den Stand des Katasters speichert PLAN bisher nicht in einem eigenen Feld. Das steht im Umfang und bei DXF und GML in der Datei. Ein fehlender Stand einer Ebene wird vor dem Schreiben genannt.

### DXF

- ASCII, Kopf und Tabellen wie beim Grundriss (AC1015), erweitert um den Namen für die Zusatzdaten.
- Layer: `FLURSTUECK_AMTLICH`, `FLURSTUECK_ENTWURF`, jeweils mit `_INNENRING` und `_NAME`, dazu `UMGEBUNG_…` je Art, `UMGEBUNG_NAME` und `KIONOV_HINWEIS`.
- Benachbarte Flurstücke haben jeweils ihre eigene Linie, gemeinsame Grenzen liegen also doppelt.
- Alles liegt auf Höhe 0. Eine Höhe steht nur in Beschriftung und Zusatzdaten.
- Umlaute und andere Sonderzeichen stehen als `\U+XXXX`. Lange Kennungen kann die Beschriftung abkürzen, in den Zusatzdaten sind sie vollständig.
- Den Projektstand enthalten Kommentare am Dateianfang. Speichert ein anderes Programm die Datei neu, fehlen sie meistens. PLAN liest die Datei dann nicht mehr ein und sagt warum.

### GML

- Geometrie nach GML 3.2, Koordinaten immer **Ost, dann Nord**. So legt es EPSG für 25832, 25833, 3003 und 3004 fest. Die Achsen heißen „E N“, bei Gauß-Boaga „X Y“.
- Eine Datei mit anderer Achsenangabe oder vertauschten Werten wird abgewiesen und nicht still gedreht.
- Die Objektarten sind eigene von PLAN. Es gibt kein veröffentlichtes Schema und keine Übereinstimmung mit einem nationalen Katasterprofil. Das ist auch keine INSPIRE- oder ALKIS-Datei.
- Der Umlaufsinn der Ringe bleibt wie im eingelesenen Kataster.

## Schutz des amtlichen Bestands

- Amtlich wird beim Einlesen nur, was die Datei amtlich nennt. Entwürfe rechnet PLAN aus ihren Schritten neu. Fläche (0,01 m²), Grenzpunkte (1 mm) und Herkunft müssen zur Datei passen. Das gilt jetzt auch für GeoJSON.
- Status und Layer oder Objektart müssen übereinstimmen. Ein umbenannter Entwurf wird abgewiesen.
- **Kataster einlesen …** lehnt jede von PLAN geschriebene Austauschdatei ab. Das gilt auch dann, wenn der Projektstand verloren ging, solange Zusatzdaten, Layer oder Objektart noch erkennbar sind.

## Was die Tests vergleichen

| Fall | Sollwerte |
| --- | --- |
| Abnahme je Format | 672 und 924 m² mit Innenring 36 m², Teile 722,4 und 201,6 m². Alle Grenzpunkte werden ohne den Leser von PLAN aus dem Dateitext gelesen. Nach dem Einlesen gleicht das Grundstück genau dem Ausgang. |
| Zweiter Leser | Der vorhandene Leser für fremde Kataster findet dieselben Ringe in GML und die Linien in DXF. |
| Entwurf bleibt Entwurf | vier Versuche je Format, den Entwurf amtlich zu machen |
| Achsenfolge | erste Werte 680024 / 5150000, vier falsche Dateien |
| Veränderte Dateien | andere Einheit, Grenzpunkt um 1 m und um 2 mm versetzt, falsche Fläche, fremde Datei |
| Zeichen und Stellen | Umlaute, `<`, `&`, `%`, `\`, Emoji, Leerzeichen am Rand, 80 Umlaute, Bruchteile eines Millimeters |
| Speichern und Rücknahme | ein Verlaufsschritt, Speichern und Laden, Rückkehr zum leeren Projekt. Auflagen des Projekts bleiben, eigene Entwürfe werden nicht überschrieben. |

## Offen

- Testlauf und das Prüfbild `Flurstuecke-Weitergeben`.
- Dateien in verbreiteten CAD- und GIS-Programmen öffnen. Der DXF-Kopf ist knapp gehalten und wurde dort nicht geprüft.
- Fachabnahme mit einer Vermessungsstelle.
- Eigenes Feld für den Stand des Katasters.
- Änderungen aus einem anderen Programm zurückholen. Der Austausch weist veränderte Dateien ab.
- Lageplan, Absteckung und Punktlisten gehören zu LAND-12.
