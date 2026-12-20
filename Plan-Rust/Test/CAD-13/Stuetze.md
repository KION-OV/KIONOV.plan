# CAD-13 · Stützen und Träger

Stand 18. Dezember 2026 · Paket CAD-13 · Sitzung „Stütze“ im parallelen Lauf auf `main`

## Was jetzt geht

Die Palette zeigt **Stütze** freigeschaltet, Kurzbefehl **C**. Das Werkzeug hat drei Arten, umschaltbar in der Infoleiste:

| Art | Bedienung |
|---|---|
| Stütze | Ein Klick setzt eine Stütze. Fang an Wandecken, Achsschnittpunkten, Raster und an bestehenden Stützen. Getipptes `dx;dy` setzt relativ zur zuletzt gesetzten Stütze, Enter bestätigt. |
| Raster | Ein Klick setzt n × m Stützen ab der ersten Stütze. Anzahl, Abstand x/y und Drehung stehen in der Infoleiste. Die Vorschau zeigt alle Querschnitte am Zeiger. |
| Träger | Anfang und Ende setzen, am besten auf Stützen. Liegt ein Punkt auf einer Stütze, wird der Träger mit ihr verbunden. Länge oder `Länge<Winkel` tippen. Das Ende beginnt den nächsten Träger, Rechtsklick beendet die Kette. |

**Typen** (Infoleiste und Eigenschaften): Stahlbeton 25 × 25, 30 × 30 und rund Ø 30, Stahl HEA 160 und HEB 200, Holz BSH 16 × 16 und 20 × 20. Träger: Stahlbetonunterzug 30/50 und 25/40, Stahlträger HEA 240 und HEB 300, Holz BSH 16/32.

**Bearbeiten.** Im Auswahlwerkzeug wählt ein Klick die Stütze oder den Träger. Die Infoleiste zeigt Kennung und Typ. Eigenschaften (Doppelklick, Rechtsklick oder Infoleiste) liegen rechts: Typ, Form (Rechteck, rund, Profil), Maße, Baustoff, Drehung, Fußpunkt, Unter- und Oberkante mit Bezug „Geschoss“ oder „Decke darüber“ plus Versatz, beim Träger der Abstand unter der Decke und die Auflager. Darunter Länge, Volumen und Masse. Das Rechtsklickmenü bietet Querschnitt, Drehen, Kopieren in Reihe, Träger von hier und Löschen. Entf löscht.

**Anzeige.** Grundriss: geschnittener Querschnitt mit Schraffur nach Baustoff (Stahlbeton grau mit Diagonalen, Holz gekreuzt, Stahl geschwärzt), Träger gestrichelt über der Schnittebene mit Achse und Bezeichnung. 3D: Körper je Geschoss, auch in der Explosionsansicht. Gebäudeschnitt: geschnittene Stützen und Träger als Flächen. Mengen: eigene Tabelle „Stützen und Träger“ mit Stück, Länge, Volumen und Masse je Geschoss, Typ, Querschnitt und Baustoff. IFC: `IfcColumn` und `IfcBeam` mit trianguliertem Körper, Profil, Baustoff, Länge, Querschnittsfläche und Volumen.

## Fachoperation

Alle Änderungen laufen über `stuetze::Auftrag` (`src/stuetze/auftrag.rs`): `stuetzen`, `raster`, `traeger`, `typ`, `querschnitt`, `stoff`, `drehen`, `hoehe`, `traeger_hoehe`, `verschieben`, `reihe`, `entfernen`. Jeder Auftrag wird vollständig geprüft (Querschnitt 5 cm bis 2 m, Höhe 0,3 bis 30 m, keine zwei Stützen am selben Fußpunkt, Baustoff aus der Bibliothek, Geschoss vorhanden) und landet als ein Schritt im Verlauf. Abgelehnte Aufträge hinterlassen keinen Schritt. Ein Agent kann denselben Auftrag als JSON senden, zum Beispiel

```json
{"auftrag":"raster","ebene":0,"typ":"S-STB30","ursprung":{"x":0,"y":0},"nx":3,"ny":2,"dx":5,"dy":5}
```

## Datenmodell

`Book.tragwerk` (`stuetze::Tragwerk`) enthält Stützen und Träger mit eigener Nummerierung (S-01, T-01). Das Feld wird nur geschrieben, wenn Bauteile vorhanden sind. Alte Projekte ohne das Feld öffnen unverändert mit leerem Tragwerk. Die Projektprüfung beim Laden prüft das Tragwerk mit. Das Journal führt es als eigenen Abschnitt „Stützen und Träger“.

Baustoffe kommen nur lesend aus `Bibliothek/Bauteile.json` (Stahlbeton `B`, Konstruktionsholz `T`, Brettsperrholz `C`, Mauerwerk). **Baustahl fehlt in der Bibliothek.** Er ist als einzige lokale Ergänzung `ST` (S235, 7850 kg/m³) im Modul hinterlegt und in der Auswahl als „lokal“ markiert.

## Prüfungen

Gezielt ausgeführt mit `test -p kionov-plan -- stuetze interaktion::stuetzen ifc:: mengen journal palette`:

| Test | Ergebnis |
|---|---|
| Stütze setzen mit Typ, Drehung und Höhe bis unter die Decke | bestanden |
| Raster 3 × 2, gedrehtes Raster, zu enges und zu großes Raster abgelehnt | bestanden |
| Träger zwischen zwei Stützen: Auflager, Höhe unter Decke, Verschieben nimmt das Trägerende mit, Löschen der Stütze löst das Auflager | bestanden |
| Typwechsel auf HEB 200, freier Querschnitt, Baustoffwechsel, ungültige Typen und Profile | bestanden |
| Höhenbezug Geschoss/Decke darüber mit Versatz, doppelter Fußpunkt, fehlendes Geschoss | bestanden |
| Kopieren in Reihe und Drehen | bestanden |
| Agentenauftrag als JSON | bestanden |
| Speichern und Wiederöffnen, altes Projekt ohne Stützen | bestanden |
| Strg+Z und Strg+Y über `Plan` | bestanden |
| Werkzeug: Fang an Stützen, getipptes Maß, Raster-Vorschau, Kettenträger | bestanden |
| Treffer, Schraffur im Querschnitt, Schnitt, Mengen, 3D-Dreiecke, Mengentabelle | bestanden |
| IFC-Export mit zwei Geschossen: 3 × IfcColumn, 1 × IfcBeam | bestanden |
| **Bedientest mit echten Eingaben** (`interaktion::stuetzen`): Raum zeichnen, C, Fang an der Wandecke, freier Klick, getipptes `3;0` + Enter, abgelehntes Raster über bestehender Stütze, Raster 3 × 2, Träger von Stütze zu Stütze, Rechtsklick beendet, Esc, Auswahl, Eigenschaften über das Menü, Entf, Rechtsklick „Träger löschen“, Strg+Z/Strg+Y, `.kplan` speichern und laden | bestanden |
| Palettentests (eindeutige Kurzbefehle, nur umgesetzte Werkzeuge mit Taste) | bestanden |

Kein Gesamtlauf, keine Fensterprobe. Der Gesamtlauf liegt bei der Koordination.

## Offen

- **Doppelklick in der Testumgebung.** Der Doppelklick auf Stütze oder Decke öffnet im Programm die Eigenschaften. In `TestUi` erkennt egui den Doppelklick derzeit nicht mehr, auch der bestehende Deckentest `interaktion::decken` scheitert daran (Zeile 99). Der Stützentest öffnet die Eigenschaften deshalb über das Rechtsklickmenü. Ursache nicht in CAD-13, bitte im Gesamtlauf prüfen.
- Stützen und Träger lassen sich noch nicht mit der Maus ziehen. Verschieben geht über Fußpunkt in den Eigenschaften und den Auftrag `verschieben`.
- Rechtsklickmenü und Auswahl nur im Grundriss, noch nicht in 3D und im Schnitt.
- Träger sind gerade und waagerecht. Keine Auflagerprüfung gegen Wände, keine Verschneidung mit Decken oder Wänden in 3D und Mengen.
- Profilmaße ohne Ausrundungsradien. Nur HEA/HEB 160, 200, 240 und 300.
- Baustahl gehört in die gemeinsame Bauteilbibliothek. Danach den lokalen Eintrag `ST` entfernen.
- Die Typwahl-Tastenliste (Leertaste) kennt Stützen noch nicht, die Typen stehen in der Infoleiste.
- Fachliche Abnahme durch die Tragwerksplanung steht aus.
