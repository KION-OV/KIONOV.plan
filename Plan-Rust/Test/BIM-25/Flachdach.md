# BIM-25 · Flachdachgefälle und Notentwässerung

## Plan

### Umfang

- Gefälledämmung auf einem Flachdach aus BIM-13: ebene Dachplatte unten, Gefälleflächen zu den vorhandenen Abläufen oben. Hochlinien, Kehllinien, Dicke an jedem Punkt, kleinste, größte und mittlere Dicke und Volumen folgen jeder Änderung am Dach.
- Anschlusshöhe zwischen Oberkante Attika und Belag am höchsten Randpunkt. Der Mindestwert ist eine Eingabe mit Quelle.
- Notablauf auf der Dachfläche oder Notüberlauf durch die Attika, jeweils mit Lage, Größe und Höhe über der Abdichtung. Je Teilfläche eine Prüfung auf einen Notweg, dazu Anstau und Wassermenge bis zum Überlaufen mit Rechenweg.
- Darstellung im Grundriss, im eigenen Bereich, in 3D, im Schnitt und in den Mengen. Bedienung von Hand und über den KI-Agenten mit derselben Fachoperation.

Nicht enthalten: Last aus dem Anstau und Tragfähigkeit (Tragwerk), Bemessung der Abläufe und Fallrohre (REG-01), Wärmeschutz der wechselnden Dicke (KIONOV.buildingphysics), Zuschnitt und Verlegeplan der Dämmplatten.

### Datenmodell

`Flachdaecher` ist ein eigenes Feld im Projekt. Ohne Gefälleangabe wird es nicht geschrieben, bestehende Dateien bleiben gleich.

| Teil | Inhalt |
|---|---|
| `Flachdach` | Kennung des Dachs, Gefälle in Prozent, Mindestdicke am Ablauf, Notwege, belegte Angaben |
| `Notweg` | Kennung, Name, Art, Lage, Breite oder Durchmesser, Höhe der Öffnung, Höhe über der Abdichtung, belegte Angaben |
| Angaben am Dach | Mindestanschlusshöhe über Belag, Regenspende für den Notweg |
| Angaben am Notweg | Abflussleistung und die zugehörige Druckhöhe |

Belegte Angaben haben Wert, Titel der Quelle und Stand. Das Programm schlägt keinen Wert vor. Was fehlt, steht als offen da. Umriss, Schichten, Attika und Abläufe bleiben beim Dach.

### Abnahme

1. Rechteck mit einem und zwei Abläufen und L-Form: Dicken, Volumen und Linien stimmen mit der Handrechnung überein.
2. Anstau und Wassermenge stimmen für Überlauf am Rand, Notablauf auf der Fläche, freien Dachrand und überströmte Hochlinie.
3. Fehlender Notweg, zu niedrige Attika, zu kleine Leistung und Gefälle gegen die Attika werden gemeldet, unmögliche Eingaben mit Begründung abgelehnt.
4. Jede Änderung ist ein Schritt mit Strg+Z. Projekte ohne Gefälleangabe öffnen und speichern unverändert.
5. 3D, Schnitt, Mengen und Bericht zeigen dieselbe Dämmung.
6. Handbedienung und Fachauftrag des KI-Agenten führen zum selben Stand.
7. Bedienung am echten Einstieg nach `KIONOV-Design/Standard.md`, Prüfbilder selbst angesehen.

## Ergebnis

### So rechnet das Programm

- Um jeden Ablauf steigen vier Ebenen mit dem eingegebenen Gefälle an, zwei längs und zwei quer zur längsten Dachkante. Zum Ablauf gilt die höchste seiner vier Ebenen, zwischen mehreren Abläufen die kleinste Dicke. Daraus folgt an jedem Punkt: Dicke = Mindestdicke + Gefälle × größerer Achsabstand zum günstigsten Ablauf.
- Kehlen liegen unter 45°. Ihr Gefälle ist um den Faktor 1/√2 kleiner als eingegeben. Der Bereich nennt diesen Wert.
- Die Unterseite des Dachaufbaus bleibt auf der Höhe, die BIM-13 an der Traufe hat. Die Schichten unter der Dämmung sind eben, die Schichten darüber folgen dem Gefälle.
- Anschlusshöhe = Oberkante Attika − Oberkante Belag an der dicksten Stelle des Dachrands. Der Bereich nennt sie auch über der Abdichtung. Die Attika behält ihre Höhe aus BIM-13, gemessen ab Oberkante des gleichmäßig dicken Dachs. Ist die Gefälledämmung am Rand dünner als die Dämmung des Dachtyps, wird die Anschlusshöhe deshalb größer als die eingegebene Attikahöhe.
- Für den Anstau gelten alle Abläufe als verschlossen. Das Wasser steigt bis zum niedrigsten Notweg, bis zum freien Dachrand oder über eine Hochlinie zur Nachbarfläche. Läuft es über eine Hochlinie, hat die Teilfläche keinen eigenen Notweg und wird gemeldet.
- Regenwasser am Notweg = Regenspende × Grundfläche. Ein Abflussbeiwert wird nicht angesetzt. Eine Leistung zählt erst bei der angegebenen Druckhöhe, dazwischen wird nichts geschätzt.
- Passt die Gefälleangabe nach einer Dachänderung nicht mehr, etwa ohne Ablauf, meldet das die Dachänderung. Alle Ansichten zeigen dann wieder die gleichmäßig dicke Dämmung, die Angabe bleibt erhalten.

### Übergabe

`flachdach::anstau(&Book, dach)` liefert je zusammenhängender Wasserfläche die Abläufe, die angeschlossene Grundfläche, Wassertiefe am Ablauf, benetzte Fläche, Wassermenge und die Wassertiefe als Ebene über konvexen Ringen. Fehlt ein Notweg, kommt der Grund statt eines Werts. Eine Last rechnet erst der Empfänger. In den Tragangaben steht der Anstau als Text zum Ablesen.

Das Ausgabepaket enthält `Flachdachgefaelle.txt` mit Rechenweg, Befunden und Quellen. Die Mengen ersetzen den gleichmäßig dicken Dachkörper durch eine Zeile je Schicht, die Dämmung steht mit mittlerer Dicke.

### Bedienung

„Flachdachgefälle“ steht im Befehlsfeld, im Browser unter „Listen“ und im Rechtsklickmenü des Dachs als „Gefälle und Notentwässerung …“. Links liegt der Gefälleplan, rechts stehen Dicken, Anschlusshöhe, Notwege, Anstau und Befunde. Jede Änderung zeigt zuerst eine Vorschau. Ein Klick in den Plan setzt die Lage eines Notwegs, ein Notüberlauf rückt dabei an die Innenseite der Attika.

## Handrechnung

Alle Kennwerte sind frei gewählte Prüfwerte ohne Normbezug. Für das Rechteck ist ∫ max(|x|, |y|) über ein Viertel a × b mit a ≥ b gleich ⅔ b³ + b (a² − b²) / 2.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| **10 × 6 m, Ablauf (5 \| 3), 2 %, 80 mm** | | |
| Größte Dicke | 80 + 0,02 × 5000 | 180 mm |
| Volumen | 60 × 0,08 + 0,02 × 4 × (18 + 24) | 8,16 m³ |
| Mittlere Dicke | 8,16 / 60 | 136 mm |
| Kehlen | 4 × 3 × √2 | 16,97 m |
| Anschlusshöhe, Attika 250 mm | 3,375 − (3 − 0,215 × √1,0004 + 0,005 + 0,18 + 0,01) | 395 mm |
| **12 × 6 m, Abläufe (3 \| 3) und (9 \| 3), 2 %, 60 mm** | | |
| Größte Dicke, zugleich Hochlinie bei x = 6 m | 60 + 0,02 × 3000 | 120 mm |
| Volumen | 72 × 0,06 + 0,02 × 8 × 18 | 7,20 m³ |
| **L-Form 64 m², Ablauf (2 \| 2), 2 %, 100 mm** | | |
| Größte Dicke | 100 + 0,02 × 8000 | 260 mm |
| Volumen | 6,4 + 0,02 × (21,333 + 120 + 120) | 11,627 m³ |
| Ablauf stattdessen (8 \| 2) | Wasser gegen die einspringende Kante x = 4 m, y = 4 bis 6 m | 2,00 m |
| **Anstau, 10 × 6 m** | | |
| Überlauf (5 \| 0), 20 mm | 140 + 20 − 80 | 80 mm |
| Wassermenge auf 8 × 6 m | 48 × 0,08 − 0,02 × 4 × 28,5 | 1,56 m³ |
| Überlauf (10 \| 3), 30 mm | 180 + 30 − 80 | 130 mm |
| Wassermenge auf 60 m² | 60 × 0,13 − 0,02 × 168 | 4,44 m³ |
| Freier Dachrand | 36 × 0,06 / 3 | 60 mm, 0,72 m³ |
| Regenwasser bei 300 l/(s·ha) | 300 × 60 / 10 000 | 1,80 l/s |
| **Anstau, 12 × 6 m** | | |
| Nur Überlauf im Westen, 20 mm | 120 + 20 − 60, Hochlinie überstaut | 80 mm, 2,88 m³ |
| Notablauf 1 m neben Ablauf A, 20 mm | A: 16 × 0,04 / 3, B bis zur Hochlinie: 36 × 0,06 / 3 | 0,213 und 0,72 m³ |

Ein Raster mit 10 cm Teilung vergleicht außerdem an drei Dächern die Dicke an jedem Rasterpunkt mit der Formel oben, darunter ein gedrehtes Rechteck und eine L-Form mit drei Abläufen.

## Tests

- Release-Lauf am 27. Dezember 2026: 2.402 Tests bestanden, keiner gescheitert, 71 übersprungen. 20 Tests sind mit diesem Paket hinzugekommen.
- Handrechnungen, Rastervergleich, Ablehnungen, Befunde, Speichern und Laden, Strg+Z, Schnitt, 3D, Mengen und Fachauftrag laufen als Tests. Die Bedientests arbeiten mit Maus- und Tastaturereignissen am echten Einstieg.
- Im ersten Lauf scheiterte das Rechteck mit einem Ablauf. Zwei gleich gerichtete Kehlen, die sich im Ablauf treffen, galten als eine Linie. Sie werden jetzt am Ablauf getrennt.

## Prüfbilder

Haus am Hof mit Flachdach auf der Dachplatte, Attika 0,35 m über dem gleichmäßig dicken Dach, zwei Abläufen, 2 % Gefälle ab 80 mm, Notüberlauf im Westen und Notablauf im Osten. Aufruf: `kionov-plan.exe --fensterprobe=1440 --pruefab=286`. Kommen vorher Bilder hinzu, verschiebt sich die Nummer.

| Bild | Zu sehen |
|---|---|
| [Dachaufsicht](Flachdachgefaelle-Aufsicht.png) | Pfeile, Prozent, Hoch- und Kehllinien, Dicken und Notwege im Grundriss |
| [Schnitt](Flachdachgefaelle-Schnitt.png) | Keilförmige Dämmung auf ebener Dachplatte, Notüberlauf durch die Attika |
| [3D](Flachdachgefaelle-3D.png) | Geneigte Dachflächen, Notüberlauf und Notablauf |
| [Bereich](Flachdachgefaelle-Bereich.png) | Gefälleplan mit Wasserfläche neben Ergebnis und Rechenweg |
| [Formular](Flachdachgefaelle-Formular.png) | Notweg mit Maßen und Angaben mit Quelle |

Am 27. Dezember 2026 bei 1440 px aus demselben Stand wie der Testlauf aufgenommen und angesehen. Dicken, Hochlinie, Wasserfläche und Schnitt passen zusammen. Die rote Kante an der einspringenden Ecke ist gewollt, dort läuft das Gefälle auf 0,36 m gegen die Attika.

Die erste Aufnahme zeigte Mängel, die behoben sind: abgeschnittene Namen der Notwege, zu viele Dickenangaben, Pfeile unter Beschriftungen, fehlende Einheiten im Formular, eine Kopfzeile ohne Hinweis auf die Warnung und ein in 3D unter dem Kies verdeckter Notablauf.

Noch zu sehen: In der Dachaufsicht liegt ein Pfeil über einem Leuchtensymbol des Geschosses darunter. Im Bereich trennt der Zeilenumbruch beim Notüberlauf „Y“ von „4,00 m“.

## Offene Punkte

### Übernahme durch andere Pakete

Diese Bereiche lesen weiter die einseitig geneigte Dachfläche aus BIM-13. Bei Gründach und Solaranlage weist der Bereich darauf hin.

- **Dachentwässerung (REG-01):** Sie teilt die Dachfläche nach dem nächsten Ablauf. Die Teilflächen der Gefälledämmung können davon abweichen. Zu übernehmen sind die Teilflächen aus `flachdach` und der Bedarf am Notweg.
- **Gründach (BIM-23):** Schichten, Aufbauhöhe gegen die Attika und Neigung müssen der Oberseite der Gefälledämmung folgen. Bis dahin liegen Begrünung und Dämmung in Schnitt und 3D auf verschiedenen Höhen.
- **Solaranlage (BIM-22):** Aufgeständerte und dachparallele Felder brauchen Höhe und Neigung der jeweiligen Gefällefläche.
- **Tragwerk:** Der Anstau steht zum Ablesen bereit. Eine Wasserlast entsteht daraus noch nicht, auch nicht aus dem veränderten Eigengewicht der Dämmung.
- **Bauphysik und Kosten:** Beide rechnen mit der gleichmäßigen Dicke des Dachtyps, nicht mit der mittleren Dicke.
- **Dachanschlüsse:** Giebel, Innenwandköpfe und Attika richten sich nach dem gleichmäßig dicken Dachkörper.

### Grenzen

- **IFC:** Der Dachkörper wird mit gleichmäßiger Dicke geschrieben, Notwege fehlen. Die Tabelle in IFC-09 nennt das.
- **Gefälle:** Ein Wert gilt für alle Flächen eines Dachs. Der Gegenkeil zwischen zwei Abläufen in einer Kehle und eine Linienentwässerung fehlen.
- **Linienlängen in BIM-13:** Das Dachwerkzeug fasst geradlinig fortlaufende Linien auch über einen Höhenknick zusammen. Die Gefälledämmung trennt sie wieder. Am Walmdach über quadratischem Grundriss nennt BIM-13 damit voraussichtlich zu kurze Grate. Das ist noch zu prüfen.
- **Einspringende Ecken:** Läuft das Gefälle gegen die Attika, meldet das Programm die Länge. Abhilfe ist ein weiterer Ablauf, ein Gegengefälle bildet es nicht.
- **Dachaufbauten:** Gauben schließen eine Gefälledämmung aus. Lichtkuppeln und Schächte unterbrechen Dämmung und Wasserfläche nicht.
- **Wassermenge:** Kies und Begrünung werden nicht abgezogen, die Menge liegt damit auf der größeren Seite.
- **Dach ohne Attika:** Das Notwasser läuft über den Rand. Ein Randabschluss mit wechselnder Höhe fehlt.
- **Planblätter:** Der Gefälleplan auf gedruckten Plänen ist nicht geprüft.
- **Sprache:** Der Bereich ist nur auf Deutsch vorhanden, die Mengentabelle in vier Sprachen.
- **Fachliche Prüfung:** Die Rechenwege sind an synthetischen Werten geprüft. Eine Durchsicht durch die Dach- und Entwässerungsplanung und der Praxistest stehen aus.
