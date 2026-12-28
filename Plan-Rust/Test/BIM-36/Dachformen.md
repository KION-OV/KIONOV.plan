# BIM-36 · Zeltdach, Krüppelwalmdach, Mansarddach, Sheddach und Tonnendach

## Plan

### Umfang

- Fünf neue Dachformen über dem Grundriss: Zeltdach, Krüppelwalmdach, Mansarddach (mit Giebeln oder ringsum abgewalmt), Sheddach und Tonnendach. Jede entsteht wie Sattel- und Walmdach mit einem Klick ins Gebäude oder über einen gezeichneten Umriss. Eigene Maße der Form sind Eingaben, ohne Eingabe gilt ein Vorschlag, den die Oberfläche als solchen zeigt.
- Dieselben Funktionen wie bisher: Traufe, Ortgang, First, Grat und Kehle, Außenwände bis zur Dachunterseite, Gauben, Dachfenster und andere Einbauten, Rinnen, Fallrohre und Abläufe, Dachtyp, Mengen, Grundriss, Schnitt, Ansicht, 3D, IFC, Übergabe an Tragwerk und Raumhülle.
- Sparrenlage für alle geneigten Formen, auch Pult-, Sattel- und Walmdach: Sparren, Schifter, Grat- und Kehlsparren mit Lage, Anzahl und Länge je Dach. Der größte Achsabstand ist eine Eingabe, PLAN schlägt keinen vor.
- Passt eine Form oder Funktion fachlich nicht, nennt PLAN den Grund und eine Abhilfe.

Nicht enthalten: Querschnitte und Nachweise der Sparren und Binder (Tragwerk), Tragwerk von Tonnen- und Sheddach, Auswechslungen an Gauben und Dachfenstern, Preise (Baukosten).

### Datenmodell

Ein Dachteil hat ein neues, freiwilliges Feld `profil`. Bisherige Dächer schreiben es nicht, alte Dateien öffnen und speichern unverändert.

| Teil | Inhalt |
|---|---|
| `profil: zelt` | Eine Spitze über dem Schwerpunkt, alle Traufen gleich hoch |
| `profil: krueppelwalm` | Höhe über der Traufe, in der der Walm beginnt |
| `profil: mansarde` | Höhe des Knicks über der Traufe und obere Neigung |
| `profil: tonne` | Zahl der ebenen Streifen je Seite |
| Dachform `shed` | Mehrere Pultdachteile hintereinander, ohne eigenes Profil |
| `sparrenlagen` | Dach und größter Achsabstand |

Eine Dachfläche heißt weiter nach Dachteil und Kante. Liegen über einer Traufe mehrere Ebenen, zählt die Kantennummer weiter: Stufe × Eckenzahl + Kante. Bezüge anderer Fachbereiche bleiben dadurch eindeutig.

### Abnahme

1. Jede Form über 10 × 8 m: Dachfläche, First, Grate und Rauminhalt stimmen mit der Handrechnung überein.
2. Mansarddach mit Gaube und Tonnendach mit Dachfenster: Abzug, Dachkörper und IFC passen zusammen.
3. Je Form Dachneigung ändern, zurücknehmen und erneut öffnen, Außenwände bleiben geschlossen.
4. Unpassende Formen, Maße und Aufbauten werden mit Grund und Abhilfe abgelehnt. Das Projekt bleibt dabei unverändert.
5. Handbedienung und Fachauftrag des KI-Agenten führen zum selben Stand.
6. Bedienung am echten Einstieg nach `KIONOV-Design/Standard.md`, Prüfbilder angesehen.

## Handrechnung

Festgelegt vor dem ersten Vergleich mit dem Programm. Grundriss 10 × 8 m ohne Dachüberstand, alle Maße an der Dachoberseite, Höhen über der Traufe. Die Maße sind frei gewählte Prüfwerte. [Gegenpruefung.py](Gegenpruefung.py) rechnet dieselben Größen ohne PLAN über ein Raster aus 400 × 400 Feldern.

| Form | Eingabe | Dachfläche | First | Grate | Rauminhalt |
|---|---|---|---|---|---|
| Zeltdach | 3 : 4 an den langen Seiten | 2 · ½ · 10 · 5 + 2 · ½ · 8 · √34 = **96,648 m²** | 4 · 0,75 = **3,00 m** | 4 · √(5² + 4² + 3²) = **28,284 m** | 80 · 3 / 3 = **80,000 m³** |
| Krüppelwalmdach | 45°, Walm ab 2,00 m | 80 · √2 = **113,137 m²** | **4,00 m** | 4 · √(2² + 2² + 2²) = **13,856 m** | 160 − 2 · 8 / 3 = **154,667 m³** |
| Mansarddach mit Giebeln | unten 2 : 1, Knick 2,00 m, oben 2 : 3 | 20 · √5 + 20 · √13 = **116,832 m²** | 2 + 3 · ⅔ = **4,00 m** | 0 | 10 · (2 + 12 + 6) = **200,000 m³** |
| Mansarddach abgewalmt | wie oben | 32 · √5 + 16 · √13 = **129,243 m²** | **4,00 m** | 4 · √6 + 4 · √22 = **28,560 m** | 126,667 + 36 = **162,667 m³** |
| Sheddach | 4 Sheds je 2,50 m, 2 : 5 | 80 · √1,16 = **86,163 m²** | 2,5 · 0,4 = **1,00 m** | 0 | 80 · ½ = **40,000 m³** |
| Tonnendach | Radius 5 m, Stich 2 m, an der Traufe 53,13° | 5 · 2 · arcsin 0,8 · 10 = **92,730 m²** | 5 − 3 = **2,00 m** | 0 | 12,5 · (1,85459 − 0,96) · 10 = **111,824 m³** |

PLAN zeichnet das Tonnendach aus 16 ebenen Streifen, deren Ecken auf dem Kreis liegen. Dafür ergeben sich von Hand 92,678 m² (0,06 % weniger) und 111,305 m³ (0,46 % weniger). Der Test vergleicht mit diesen Werten.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| **Weitere Längen** | | |
| Krüppelwalm, First und Ortgang | 10 − 2 · 2 und 4 · 2 · √2 | 6,00 m und 11,314 m |
| Mansarddach, Knick mit Giebeln und abgewalmt | 2 · 10 und 2 · 8 + 2 · 6 | 20,00 m und 28,00 m |
| Sheddach, Versatz und freie Firstkante | 3 · 8 und 1 · 8 | 24,00 m und 8,00 m |
| **Gaube in der unteren Mansardfläche** | 1,60 × 1,00 m, 0,20 m hinter der Traufe, Dach 1 : 4 | |
| Tiefe | 1 / (2 − 0,25) | 0,571 m |
| Abzug an der Dachfläche | 1,6 · 0,571429 · √5 | 2,044 m² |
| Gaubendach, Front, Wangen | 1,6 · 0,571429 · √1,0625, 1,6 · 1, 1 · 0,571429 | 0,942, 1,600 und 0,571 m² |
| **Dachfenster im Tonnendach** | 780 × 1400 mm, Mitte im fünften Streifen | |
| Neigung in der Mitte | Sehne von Ecke 4 nach Ecke 5 | 23,244° |
| Öffnung über Streifen 4, 5 und 6 | 0,33923 + 0,45180 + 0,30691 | 1,098 m² |
| **Glas im Sheddach** | Dachdicke 415 mm | |
| Freie Höhe unter der hohen Kante | 1 − 0,415 · √1,16 | 0,553 m |
| Drei Glasflächen | 3 · 8 · 0,553031 | 13,273 m² |
| **Sparrenlage** | | |
| Mansarddach mit Giebeln, höchstens 0,70 m | 15 Felder, 16 Achsen je Seite und Stufe | 64 Stück |
| Länge | 32 · √5 + 32 · √13 | 186,932 m |
| Zeltdach, höchstens 1,00 m | 2 · 9 + 2 · 7 Schifter, 4 Gratsparren | 32 und 4 Stück |
| Länge der Schifter und Gratsparren | Dachfläche / 1,00 m und Gratlänge | 96,648 m und 28,284 m |
