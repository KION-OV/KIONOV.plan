# BIM-36 · Zeltdach, Krüppelwalmdach, Mansarddach, Sheddach und Tonnendach

## Plan

### Umfang

- Fünf neue Dachformen über dem Grundriss: Zeltdach, Krüppelwalmdach, Mansarddach (mit Giebeln oder ringsum abgewalmt), Sheddach und Tonnendach. Jede entsteht wie Sattel- und Walmdach mit einem Klick ins Gebäude oder über einen gezeichneten Umriss. Eigene Maße der Form sind Eingaben, ohne Eingabe gilt ein Vorschlag, den die Oberfläche als solchen zeigt.
- Dieselben Funktionen wie bisher: Traufe, Ortgang, First, Grat und Kehle, Außenwände bis zur Dachunterseite, Gauben, Dachfenster und andere Einbauten, Rinnen, Fallrohre und Abläufe, Dachtyp, Mengen, Grundriss, Schnitt, Ansicht, 3D, IFC, Übergabe an Tragwerk und Raumhülle.
- Sparrenlage für alle geneigten Formen, auch Pult-, Sattel- und Walmdach: Sparren, Schifter, Grat- und Kehlsparren mit Lage, Anzahl und Länge je Dach. Der größte Achsabstand ist eine Eingabe, PLAN schlägt keinen vor.
- Passt eine Form oder Funktion fachlich nicht, nennt PLAN den Grund und eine Abhilfe.

Nicht enthalten: Querschnitte und Nachweise der Sparren und Binder (Tragwerk), Tragwerk von Tonnen- und Sheddach, Preise (Baukosten). Auswechslungen an Dachöffnungen beschreibt [Sparrenlage.md](Sparrenlage.md).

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

## Ergebnis

### So rechnet das Programm

- **Zeltdach:** Alle Flächen treffen sich über dem Schwerpunkt des Grundrisses. Die eingegebene Neigung gilt für die steilste Seite, die anderen sind flacher. Vor flacheren Seiten steht das Dach entsprechend weiter über, damit die Traufe ringsum gleich hoch liegt.
- **Krüppelwalmdach:** Über dem Giebel beginnt der Walm auf der eingegebenen Höhe, ohne Eingabe auf halber Firsthöhe. Die Rolle „Krüppelwalm“ gibt es auch für einen einzelnen Giebel am Satteldach.
- **Mansarddach:** Die Neigung gilt unten, die obere ist eine eigene Eingabe. Ohne Eingabe liegt der Knick auf halber Höhe der steilen Flächen, höchstens 2,30 m über der Traufe, und die obere Neigung beträgt 30°. Alle Dachteile knicken auf derselben Höhe, auch bei einem L-Grundriss.
- **Sheddach:** Gleich tiefe Streifen über einem Rechteck, 2 bis 8 Stück. Ohne Eingabe sind sie etwa 5 m tief und liegen quer zur längeren Seite. Die Glasfläche zwischen zwei Streifen ist ein eigenes Bauteil mit Kennung. Über der Außenwand führt das Dach die Wand hoch.
- **Tonnendach:** Die Neigung gilt an der Traufe, möglich sind 20° bis 75°. Der Bogen besteht aus 16 ebenen Streifen. Der Bericht am Dach nennt Radius und Stich.
- **Sparrenlage:** Je Traufe gleiche Felder, höchstens so breit wie der eingegebene Achsabstand. Sparren enden an First, Grat, Kehle, Knick oder Dachrand. Grat- und Kehlsparren zählen eigens.
- **Entwässerung:** Alle Flächen über einer Traufe entwässern gemeinsam dorthin. Zwischen zwei Sheds liegt eine Shedrinne im Dach.

### Übergabe

- **Mengen:** Jede Dachfläche bleibt ein Dachkörper mit Kennung und Schichten. Neu ist die Tabelle für Sparrenlage und Shedverglasung mit Kennung, Stück, Länge, Fläche, Baustoff und offenen Angaben.
- **Tragwerk und Raumhülle** lesen weiter Dachkörper und Neigung, darüber kommen auch die neuen Flächen an. Einzelne Sparren sind dort noch nicht enthalten. Die [Shedverglasung](Shedverglasung.md) steht in der Raumhülle als Fenster.
- **IFC:** Jede Dachfläche trägt den Typ des ganzen Dachs. Die Shedverglasung ist je Glasfläche ein `IfcWindow`.

| Dachform | `PredefinedType` |
|---|---|
| Zeltdach | `PAVILION_ROOF` |
| Krüppelwalmdach | `HIPPED_GABLE_ROOF` |
| Mansarddach mit Giebeln, abgewalmt | `GAMBREL_ROOF`, `MANSARD_ROOF` |
| Tonnendach | `BARREL_ROOF` |
| Sheddach | `USERDEFINED` mit dem Namen „Sheddach“ |

`SHED_ROOF` bezeichnet im Schema das Pultdach und bleibt deshalb beim Pultdach.

### Bedienung

Das Dachwerkzeug hat eine Auswahlliste für alle zehn Formen. Daneben stehen nur die Maße der gewählten Form, ein leeres Maß heißt „Vorschlag“. Am fertigen Dach stehen im Rechtsklickmenü „Maße der Dachform“ und „Sparrenlage“. Der KI-Agent verwendet den Fachauftrag „Dachform und Sparrenlage“ mit derselben Fachoperation.

### Was PLAN ablehnt

| Fall | Hinweis im Programm |
|---|---|
| Zelt- oder Tonnendach über einspringenden Ecken | Walmdach wählen, statt der Tonne auch ein Satteldach |
| Sheddach über einem anderen Umriss als einem Rechteck | Rechteck zeichnen oder mehrere Dächer |
| Krüppelwalm oder Knick über dem First | Tiefer beginnen oder Neigung vergrößern |
| Untere Mansardfläche weniger als 10° steiler als die obere | Beide Neigungen werden genannt |
| Unter 0,20 m Glashöhe am Sheddach | Neigung vergrößern oder weniger Sheds |
| Gaube auf dem Tonnendach | Dachfenster setzen |
| Solarmodule auf dem Tonnendach | Andere Fläche oder Dachform wählen |
| Sparrenlage am Tonnendach | Binder als Träger im Tragwerk anlegen |
| Vorgehängte Rinne zwischen zwei Sheds | Abläufe in der Shedrinne setzen |

Dachziegel auf dem Tonnendach bleiben möglich. PLAN weist darauf hin, dass der Scheitel fast waagerecht ist.

## Prüfbilder

Haus mit 10 × 8 m Außenmaß. Die neun Bilder heißen `Dachform-…`: fünf Formen in 3D, davon das Mansarddach mit Gaube und das Tonnendach mit Dachfenster, drei Schnitte und das Dachwerkzeug mit Sparrenlage. Sie sind vorbereitet, aber noch nicht aufgenommen und angesehen.

## Grenzen und offene Punkte

- Die Tests zu diesem Paket sind geschrieben, aber noch nicht gelaufen. Sie laufen gemeinsam mit den anderen Paketen.
- Das Tonnendach bleibt auch in 3D und IFC ein Vieleck aus 16 Streifen. Ein echter Bogen bräuchte gekrümmte Dachkörper.
- Dachkörper enden an First, Grat und Knick lotrecht wie bisher. Bei unterschiedlichen Neigungen ergibt das an der Unterseite einen kleinen Absatz.
- Auswechslungen an Gauben und Dachfenstern sind von der Sparrenlage nicht abgezogen. Querschnitte bleiben offen.
- Die Raumhülle nimmt die Shedverglasung als Fenster auf, siehe [Shedverglasung.md](Shedverglasung.md). Rahmen und Sprossen sind offen.
