# IFC-13 · Fachformate und DWG-Grenze

**Stand 29. Dezember 2026:** Umgesetzt. Programm und Tests sind geschrieben. Die Tests sind noch nicht gelaufen, die Prüfbilder noch nicht aufgenommen. Beides folgt im gemeinsamen Lauf des Blocks. Die Dateien wurden noch in keinem fremden Programm geöffnet.

Die Sollwerte weiter unten sind von Hand gerechnet und lagen vor dem ersten Programmlauf fest.

## Was es schon gab

| Format | Vorher | Lücke |
|---|---|---|
| PDF | Planblätter je Geschoss, Planbuch, Lageplan | keine Dokumentangaben, kein Modellstand |
| DXF, SVG | Grundriss des offenen Geschosses mit Wänden, Öffnungen, Möbeln, Treppen und Maßen | keine Achsen, Stützen, Raumnummern und Texte, keine Angabe zu Einheit und Stand |
| CSV | Listen in Projektsprache, Formeln bereits gesperrt | kein Modellstand |
| XLSX, OBJ, glTF | nicht vorhanden | ganz |
| DWG | nicht vorhanden, nirgends erklärt | klarer Hinweis |

Der Lageplan (LAND-12), das Planbuch und der IFC-Export behalten ihre eigenen Ausgaben.

## Was neu ist

**Fenster „Ausgeben“.** Es steht im Menü und in der Befehlssuche („Dateien ausgeben“). Links stehen acht Formate, rechts steht je Format, wofür es taugt, was aus diesem Projekt enthalten ist und was fehlt. Die Zahlen folgen dem Modell. „Alle in einen Ordner …“ schreibt alle Formate zum selben Stand und legt den Umfang als Textdatei dazu. Die früheren Menüeinträge für DXF und SVG führen jetzt über dieses Fenster.

**Gemeinsame Angaben.** Projekt, Plan, Datum, Projektkennung, Modellstand, Einheit, Achsen, Nullpunkt und Kartenbezug kommen aus einer Stelle (`src/fachformate/angaben.rs`). Der Modellstand ist eine Kennung mit zwölf Zeichen. Er ändert sich mit dem Modell. Offenes Geschoss, Sprache, Blattformat, Maßstab, Ansichten, Planblätter und Kosten ändern ihn nicht.

**KI-Agent.** Der Fachauftrag „Ausgabeformate“ nennt denselben Umfang wie das Fenster und ändert nichts. Dateien schreibt immer eine Person.

## Formattabelle

| Format | Wofür | Enthalten | Fehlt | Einheit und Achsen | Modellstand steht in |
|---|---|---|---|---|---|
| PDF | Lesen, Drucken, Weitergeben | alle Geschosse als Planblatt mit Plankopf | eigene Blätter aus dem Planbuch, Listen, Ebenen, 3D | Papier im Maßstab des Projekts | Dokumentangaben |
| DXF | Weiterzeichnen in CAD | ein Geschoss 1:1 mit Layern für Wände, Türen, Fenster, Möbel, Treppen, Maße, Achsen, Stützen, Träger, Räume und Texte | Höhen, Schichten, Füllungen, Plankopf | Meter, X rechts, Y im Plan nach oben | Kommentare am Anfang |
| SVG | Webseiten, Grafikprogramme | wie DXF, in benannten Gruppen | wie DXF | Meter, X rechts, Y im Plan nach unten | Beschreibung |
| XLSX | Rechnen und Sortieren | Angaben, Raumbuch, Türliste, Fensterliste, Bauteilliste, Mengen, Schichten | Zeichnungen, Kosten, Formeln | Einheit je Spalte | Blatt „Angaben“ und Hinweis je Blatt |
| CSV | Einlesen in andere Programme | eine der sechs Listen | wie XLSX | Einheit je Spalte | Hinweiszeile |
| glTF (GLB) | Browser, Handy, Visualisierung | alle Bauteile als Netz, nach Geschossen, mit IFC-Kennung und Farbe je Bauteilart | Räume, Schichten, Achsen, Texte, Gelände | Meter, X rechts, Y in die Höhe, Z im Plan nach unten | `asset.extras` |
| OBJ | einfache 3D-Programme | alle Bauteile als Netz mit Name und IFC-Kennung | wie glTF, dazu Farben | Meter, X rechts, Y im Plan nach oben, Z in die Höhe | Kommentare am Anfang |
| DWG | – | gesperrt | – | – | – |

DWG ist gesperrt, weil eine lizenzierte Schnittstelle fehlt. Das Fenster sagt das und führt zu DXF.

## Regeln

- **Keine Formeln.** XLSX enthält nur Text und Zahlen. Text mit Formelanfang ist zusätzlich als Text gekennzeichnet. In CSV steht davor ein Hochkomma.
- **Zahlen und Nummern.** Eine Spalte mit führenden Nullen, mit Nummern wie „101“ neben „101a“ oder mit mehr als 15 Ziffern bleibt Text. Neben Werten mit Nachkommastellen bleibt „offen“ als Text stehen. Leere Zellen bleiben leer.
- **Körper.** OBJ und glTF nehmen die Körper aus dem geprüften IFC4-Export. Es gibt dadurch keinen zweiten Weg vom Projekt zum Körper, und die Kennungen stimmen überein. Was das IFC vereinfacht, nennt das Fenster auch hier.
- **Schrift.** Texte in DXF und SVG sind für den Projektmaßstab bemessen. DXF misst die Höhe der Großbuchstaben, SVG die Schriftgröße. Das Verhältnis ist 0,718 (Helvetica).
- **Schutz.** Eine Ausgabe überschreibt weder die Projektdatei noch die Importdatei.
- **Abhängigkeiten.** Es kam keine neue hinzu. Die Schreiber für XLSX, OBJ und glTF sind eigene kleine Module.

Grundlagen: DXF AC1015 wie im vorhandenen Schreiber, SVG 1.1, ISO 32000-1 Abschnitt 7.5.6 (Anhang an eine PDF-Datei), ECMA-376 (XLSX), glTF 2.0 der Khronos Group.

## Handrechnung am kleinen Haus

Wandachsen (0 | 0), (6 | 0), (6 | 4), (0 | 4), Y im Plan nach unten. Wanddicke 0,30 m, Höhe 2,50 m. Tür von (1 | 0) bis (2 | 0), 2,10 m hoch. Fenster von (6 | 1) bis (6 | 2,5), 1,20 m hoch, Brüstung 0,90 m. Zwei gleiche Geschosse. Achsen 1 und 2 bei x = 0 und 6, A und B bei y = 0 und 4, Überstand 1,0 m. Text „Küche & Bad“ bei (1,5 | 3), 2,5 mm, Maßstab 1:50.

**Körper**

| Größe | Rechnung | Soll |
|---|---|---:|
| Wände je Geschoss | 20 × 0,30 × 2,50 = 15,00, Tür 1,00 × 2,10 × 0,30 = 0,63, Fenster 1,50 × 1,20 × 0,30 = 0,54 | 13,83 m³ |
| Wände gesamt | 2 × 13,83 | 27,66 m³ |
| Bodenplatten und Dachplatte | 24 m² × (2 × 0,22 + 0,20) | 15,36 m³ |
| Bodenaufbau | 24 m² × 2 × 0,11 | 5,28 m³ |
| Höhe Obergeschoss | 2,50 + 0,33 | 2,83 m |
| Oberkante | 2,83 + 2,50 + 0,20 | 5,53 m |
| Anzahl Körper | 2 × (4 Wände, Tür, Fenster, Platte, Bodenaufbau) + Dachplatte | 17 |

Grenzen in OBJ: x −0,15 bis 6,15, y −4,15 bis 0,15, z −0,33 bis 5,53. In glTF: X −0,15 bis 6,15, Y −0,33 bis 5,53, Z −0,15 bis 4,15.

**Zeichnung**

| Größe | Rechnung | Soll |
|---|---|---|
| Raumfläche | 5,70 × 3,70 | 21,09 m² |
| Linien der Wände in DXF | sechs Wandstücke mit je vier Linien | 24 |
| Achse 1 | y von −1 bis 5, in DXF gespiegelt | (0 \| 1) bis (0 \| −5) |
| Blase | Radius 4 mm × 50 | 0,20 m, Mitte (0 \| 1,2) |
| Achsname | 3,6 mm × 50 = 0,18 m, × 0,718 | 0,12924 m |
| Text | 2,5 mm × 50 = 0,125 m, × 0,718 | 0,08975 m bei (1,5 \| −3) |
| Blattgrenzen | Achsen −1, Blase 0,4, Rand 0,25 | x −1,65 bis 7,25 |
| Blatt in SVG | 8,90 × 6,90 m | 8900 × 6900 mm |

## Tests

Die Tests stehen in `src/fachformate/tests.rs`. Eigene Leser in `tests/leser.rs` lesen DXF-Paare, XML, CSV, ZIP mit Prüfsumme, die Verweistabellen im PDF, OBJ und GLB. Sie verwenden keine Funktion der Schreiber.

| Test | Prüft |
|---|---|
| DXF, SVG | Maße, Layer, Achsen, Schrift, Umlaute, Kennungen, Blattgrenzen |
| Geschoss | Ergebnis hängt nicht vom offenen Geschoss ab |
| Modellstand | ändert sich nur mit dem Modell und steht in jeder Datei |
| PDF | Blätter bleiben Byte für Byte gleich, Angaben lesbar |
| CSV, XLSX | keine Formeln, Zahlen als Zahlen, Nummern als Text, offene Werte |
| OBJ, glTF | Volumen, Grenzen, Richtung der Flächen, Kennungen wie im IFC, ferne Koordinaten |
| Umfang, KI-Agent | Zahlen, DWG-Sperre, Auskunft ändert nichts |
| Fenster | zählt im Hintergrund, schreibt die Datei, schützt das Projekt |

Prüfbilder sind für PDF, DXF, XLSX, glTF und die DWG-Sperre vorbereitet (`src/fensterprobe/ausgabebild.rs`).

## Grenzen

- Der DXF-Schreiber führt keine Tabellen für Schriftstile und Blöcke. CAD-Programme nehmen dann ihre Standardschrift.
- Dächer, freie Körper, Fundamente, Balkone, Rampen und Leitungsnetze stehen nicht im Grundriss für DXF und SVG. Gebogene und geneigte Wände erscheinen dort als gerade Wand. Das Fenster nennt sie mit Anzahl.
- OBJ und glTF übernehmen die Grenzen der IFC-Auswertung: 64 MiB, 15.000 Bauteile, 350.000 Dreiecke. Größere Modelle melden einen Fehler. Einzelne nicht lesbare Bauteile stehen als Hinweis in der Datei.
- OBJ hat keine Farbdatei. Farben in glTF stehen für die Bauteilart, nicht für das gewählte Material.
- glTF liegt nur als GLB vor. Ab 1.000 m Abstand rückt das Modell zum Nullpunkt, der Versatz steht im obersten Knoten.
- In englischen Projekten ist der Punkt das Dezimalzeichen. Eine Spalte nur mit Nummern wie „10.001“ wird in XLSX dort zur Zahl. In den anderen Sprachen bleibt sie Text.
- In CSV steht auch vor negativen Zahlen ein Hochkomma, Tabellenprogramme lesen sie dann als Text. In XLSX sind es Zahlen.
- Fenster und Umfang sind deutsch. Angaben und Listen folgen der Projektsprache.

## Offen

1. Tests und Prüfbilder im gemeinsamen Lauf.
2. Gegenprobe in fremden Programmen: DXF in zwei CAD-Programmen, XLSX in zwei Tabellenprogrammen, GLB und OBJ in je einem 3D-Programm, PDF-Angaben in einem Lesegerät.
3. DWG bleibt gesperrt, bis eine lizenzierte Schnittstelle geklärt ist.
