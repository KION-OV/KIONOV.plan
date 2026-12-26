# BIM-23 · Gründach planen

## Plan

### Umfang

- Begrünte Flächen auf einem Dach aus BIM-13: extensiv, intensiv oder Retentionsdach. Jede Fläche hat eigene Dicken für Substrat, Dränschicht, Retentionslage, Schutzlage und Wurzelschutzbahn.
- Vegetationsfreie Streifen an Dachrand, Attika, Abläufen und Durchdringungen. Die Streifen entstehen aus der Dachgeometrie und laufen bei jeder Änderung mit.
- Drei Dachtypen ohne eigene Vegetationsschichten: ein Aufbau für die vorhandene Dachplatte ohne zweite Betonlage, nach dem Muster von `flach-warm-platte`, und je ein Aufbau mit Stahlbeton und mit Brettsperrholz.
- Ergebnisse: begrünte Fläche, Kiesstreifen, Schichtmengen, Aufbauhöhe gegen die Attika, Eigenlast trocken und wassergesättigt.
- Übergabe an die vorhandene Regenwasserrechnung: Abflussbeiwert je Teilfläche und Rückhaltevolumen, jeweils mit Quelle. Eine zweite Rechnung entsteht nicht.
- Darstellung in Dachaufsicht, Schnitt, 3D und Mengen. Bedienung von Hand und über den KI-Agenten mit derselben Fachoperation.

Nicht enthalten: Tragfähigkeit (Tragwerk), Feuchte und Wärme (KIONOV.buildingphysics), Solarmodule (BIM-22), Pflanzenauswahl und Pflege.

### Datenmodell

`Gruendach` hängt über die Dachkennung an einem Dach und liegt bei den Dächern im Ausbau des Baukörpers. Ältere Projekte haben keinen Eintrag und öffnen unverändert.

| Teil | Inhalt |
|---|---|
| `Gruendach` | Dach, Flächen, Kiesdicke, Durchdringungen, belegte Angaben für das ganze Dach |
| `Feld` | Kennung, Name, Begrünungsart, eigener Umriss oder das übrige Dach, Schichtdicken, belegte Angaben |
| `Durchdringung` | Kennung, Name, Ort, Breite und Tiefe |
| Angaben am Dach | Streifenbreite am Rand, an Abläufen und an Durchdringungen, Mindestüberstand der Attika, Kieslast, Abflussbeiwert des Kiesstreifens |
| Angaben an der Fläche | Eigenlast trocken und wassergesättigt, Abflussbeiwert, Rückhaltung, größte Dachneigung, Mindestdicke des Substrats |

Jede Angabe besteht aus Wert, Titel der Quelle, Stand und Fundstelle. Das Programm schlägt keinen Wert vor. Was fehlt, steht als offen da.

### Abnahme

1. Flachdach mit Attika und zwei Abläufen am L-Haus. Flächen, Schichtvolumen, Eigenlast und Abfluss stimmen mit einer Handrechnung überein.
2. Die Begrünung liegt an keiner Stelle in einem freizuhaltenden Streifen.
3. Ein zu hoher Aufbau gegen die Attika und eine zu steile Fläche werden gemeldet.
4. Nach dem Verschieben eines Ablaufs ändern sich Streifen und Regenwasser mit.
5. Jede Änderung ist ein Schritt, der sich mit Strg+Z zurücknehmen lässt. Bestehende Projekte öffnen und speichern unverändert.
6. Handbedienung und Fachauftrag des KI-Agenten nutzen dieselbe Fachoperation.
7. Bedienung am echten Einstieg nach `KIONOV-Design/Standard.md`, Prüfbilder selbst angesehen.

## Ergebnis

### So rechnet das Programm

- Das Dach wird in konvexe Stücke zerlegt, die es genau einmal bedecken: Durchdringungen, begrünte Flächen, Kiesstreifen und übrige Dachfläche. Alle Ansichten, Mengen und das Regenwasser lesen diese eine Zerlegung.
- Der Randstreifen läuft an jeder Außenkante und an Höhenversätzen entlang, auch um einspringende Ecken. Hinter einer Attika beginnt er an ihrer Innenseite.
- Um einen Ablauf bleibt ein Quadrat frei, die eingegebene Breite zählt ab der Ablaufmitte. Um eine Durchdringung zählt sie ab deren Rand.
- Volumen und Eigenlast gehen über die wahre Fläche in der Dachneigung, die Rückhaltung über die Grundfläche.
- Freie Höhe der Attika = Oberkante Attika − höchste Stelle des Aufbaus. Sie wird je begrünter Fläche und am Kiesstreifen geprüft.
- Fehlt eine Last, ein Beiwert, eine Breite oder ein Mindestmaß, bleibt das Ergebnis offen. Null oder ein üblicher Wert wird nie eingesetzt.

### Übergabe an das Regenwasser

REG-01 rechnet weiter allein. Der Schritt „abflusswirksame Fläche“ eines Ablaufs bekommt zusätzliche Eingaben: begrünte Fläche und Kies seines Einzugsgebiets, jeweils mit eigenem Beiwert und Quelle. Der Beiwert des Dachs gilt nur noch für den Rest. Bedecken Begrünung und Kies das Dach ganz, fragt die Dachentwässerung nicht mehr danach. Dächer ohne Begrünung rechnen wie bisher.

Bei einem Retentionsdach zählt die eingetragene Rückhaltung in REG-02 als vorhandener Speicher, und zwar nur für Flächen, deren Wasser über die zugeordneten Fallrohre läuft. Ein Hinweis nennt das Volumen und warnt vor doppelter Zählung: Der Abflussbeiwert darf die Rückhaltung nicht schon enthalten.

### Bedienung

„Gründach“ steht im Befehlsfeld, im Browser unter „Listen“ und im Rechtsklickmenü des Dachs als „Begrünung …“. Links liegt der Grundriss, rechts stehen Ergebnis, Quellen und Befunde. Im schmalen Fenster steht die Spalte unter dem Grundriss. Jede Änderung zeigt zuerst eine Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück. Der KI-Agent nutzt mit dem Fachauftrag „Gründach“ dieselbe Fachoperation.

Das Ausgabepaket enthält `Gruendach.txt` mit Flächen, Schichtmengen, Eigenlast und Quellen.

## Handrechnung

L-Haus 12 × 8 m ohne die Ecke 4 × 2 m, Gefälle 2 %, Attika 0,25 m breit und 0,25 m hoch. Abläufe bei (2 | 4) und (10 | 4), Lichtkuppel 1 × 1 m bei (4 | 6). Streifen 0,50 m am Rand, 0,40 m um Abläufe, 0,50 m um die Lichtkuppel. Alle Kennwerte sind frei gewählte Prüfwerte.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Dachfläche | 11,5 × 7,5 − 4 × 2 | 78,25 m² |
| Begrünt, Ablauf West | 5,25 × 6,5 − 0,8² − 2² | 29,485 m² |
| Begrünt, Ablauf Ost | 5,25 × 6,5 − 4 × 2 − 0,8² | 25,485 m² |
| Begrünt gesamt | | 54,97 m² |
| Kiesstreifen | 78,25 − 54,97 − 1,00 | 22,28 m² |
| Neigungsfaktor | √(1 + 0,02²) | 1,0002 |
| Substrat 100 mm | 54,97 × 0,100 × 1,0002 | 5,498 m³ |
| Dränschicht 25 mm | 54,97 × 0,025 × 1,0002 | 1,375 m³ |
| Kies 50 mm | 22,28 × 0,050 × 1,0002 | 1,114 m³ |
| Eigenlast trocken | (54,97 × 1,2 + 22,28 × 0,8) × 1,0002 | 83,80 kN |
| Eigenlast wassergesättigt | (54,97 × 1,6 + 22,28 × 0,9) × 1,0002 | 108,03 kN |
| Attika über Aufbau | 0,25 + 0,01 − 0,130 | 13,0 cm |
| Abfluss West bei 300 l/(s·ha) | (29,485 × 0,4 + 12,64 × 0,8 + 1,00 × 0,9) × 0,03 | 0,684 l/s |
| Abfluss Ost | (25,485 × 0,4 + 9,64 × 0,8) × 0,03 | 0,537 l/s |

Rückt der Ablauf West nach (1 | 4), wandert die Einzugsgrenze auf x = 5,5 m und ein Teil seines Streifens fällt mit dem Randstreifen zusammen: begrünt 26,355 und 28,735 m², Abfluss 0,632 und 0,588 l/s.

## Quellen zur Orientierung

Das Programm enthält keinen dieser Werte. Die Fundstellen sind Sekundärquellen, die Originale der Regelwerke wurden nicht eingesehen. Vor der Eingabe gelten die aktuelle Ausgabe des Regelwerks und die Angaben des Herstellers.

| Thema | Was die Quelle nennt |
|---|---|
| Vegetationsfreie Streifen | [Baunetz Wissen, Brandschutzlagen](https://www.baunetzwissen.de/flachdach/fachwissen/brandschutz/brandschutzlagen-155969): 50 cm Kies oder Platten vor Öffnungen, begründet mit dem Brandschutz. Eine allgemein verbindliche Breite ist nicht belegt. |
| Begrünungsarten und Aufbau | [Baunetz Wissen zur FLL-Dachbegrünungsrichtlinie 2018](https://www.baunetzwissen.de/flachdach/fachwissen/richtlinien-verordnungen/dachbegruenungsrichtlinien-221785) |
| Abflussbeiwerte | [Auszug aus DIN 1986-100:2016-12, Tabelle 9](https://www.frankenthal.de/ewf/de/abwasser/grundstuecksentwaesserung/informationen-fuer-den-bauherrn/abflussbeiwerte-nach-din1986-100-2016-12.pdf?cid=3n5). Der [Münchner Steckbrief Gründach](https://stadt.muenchen.de/dam/jcr:75853a59-938d-441d-b552-b285a22451fc/Steckbrief_Gruendach_202506.pdf) nennt andere Werte. |
| Höhe der Attika über dem Belag | [Sita-Entwässerungsfibel](https://www.baulinks.de/bkd_file/sita-bauelemente/Sita_Entwaesserungsfibel_20261028.pdf) zu DIN 18531-1: 10 cm bis 5° Neigung. [WEKA](https://www.weka.de/architekten-ingenieure/attika-flachdach-detail-dl/) nennt 15 cm. DIN 18531 wurde 2025 überarbeitet. |
| Eigenlast wassergesättigt | Keine belastbare allgemeine Quelle gefunden. Der Wert kommt aus dem Datenblatt des Systems. |

## Tests

Lauf vom 26. Dezember 2026, Release-Bau unter Windows. Das Testprogramm enthält 2365 Tests: 2341 vom Startstand und 24 neue.

- Alle 24 neuen Tests bestehen: 14 zur Rechnung und Fachoperation, 6 zur Bedienung mit echten Maus- und Tastenereignissen, 3 zum Fachauftrag und 1 zu den Prüfbildern.
- Die Handrechnung oben, der verschobene Ablauf und der Speicher des Retentionsdachs sind einzeln belegt. Ein Raster mit 5 cm Teilung prüft unabhängig von der Zerlegung, dass die Begrünung in keinen Streifen reicht.
- Die Bedienung ist bei 1440 × 900, 1280 × 720, 1024 × 768 und 720 × 640 erreichbar.
- Ganzer Lauf: 2293 bestehen, 70 sind als ignoriert markiert, 2 scheitern. Beide liegen in `anschlussdetail`, scheitern schon auf dem Startstand und gehören nicht zu diesem Paket.
- Gemeinsamer Release-Lauf aller Pakete am 26. Dezember 2026: 2.377 Tests bestanden, keiner gescheitert, 71 übersprungen. Die fünf Prüfbilder wurden aus diesem Stand bei 1440 px neu aufgenommen und angesehen.

## Prüfbilder

Haus am Hof mit Flachdach auf der Dachplatte, 0,35 m hoher Attika, zwei Abläufen, Lichtkuppel, extensiver Fläche und Staudenbeet. Die Dachfläche ist 11,64 × 7,64 − 4 × 2 = 80,93 m². Aufruf: `kionov-plan.exe --fensterprobe=1440 --pruefab=269`. Kommen vorher Bilder hinzu, verschiebt sich die Nummer.

| Bild | Zu sehen |
|---|---|
| [Dachaufsicht](Gruendachaufsicht.png) | Freie Streifen an Rand, einspringender Ecke, Abläufen und Lichtkuppel |
| [Schnitt](Gruendachschnitt.png) | Begrünung und Kies auf der Dämmung, eine Betonlage, Aufbau unter der Attika |
| [3D](Gruendach-3D.png) | Höherer Aufbau des Staudenbeets, Kiesflächen |
| [Bereich](Gruendachbereich.png) | Ergebnis und Schichtmengen neben dem Grundriss |
| [Formular](Gruendachformular.png) | Aufbau und Angaben mit Quelle |

Angesehen wurden alle fünf Bilder bei 1440 px, der Bereich bei 720 px und das Formular bei 1280 und 720 px. Zwei Mängel aus der ersten Sichtung sind behoben und im neuen Bild geprüft: Eine extensive Fläche ohne Rückhaltung zeigte „offen“, obwohl oben „Keine Angabe offen“ stand, und im Bereich „Gründach“ lief die Streifenkante durch die Namen der Abläufe. In der Dachaufsicht des Grundrisses besteht dieser zweite Mangel noch.

Nicht im Bild geprüft: die Formulare für Streifen und Durchdringungen, die Dachentwässerung mit begrüntem Dach und die Darstellung auf gedruckten Planblättern. Die Tests belegen die Rechnung und das Verschieben einer Durchdringung über das Formular. Das Formular für die Streifen wird im Test nur geöffnet, das Übernehmen der Werte ist über die Fachoperation und den Fachauftrag geprüft.

## Offene Punkte

- **Tragwerk:** Die Eigenlast steht im Bereich „Gründach“ und in `Gruendach.txt`. Das Tragwerksmodell übernimmt sie noch nicht selbst als Auflast.
- **IFC:** Substrat, Dränschicht und Kiesstreifen werden nicht geschrieben. Die Abdeckungstabelle in IFC-09 nennt das.
- **Abläufe:** Das Dachmodell kennt keinen Durchmesser. Die Streifenbreite zählt deshalb ab der Ablaufmitte.
- **Gauben:** Sie werden nicht von der begrünten Fläche abgezogen. Das Ergebnis meldet es als offen.
- **Dachneigung und Schub:** Zu steile Flächen werden gegen den eingetragenen Grenzwert gemeldet. Schubsicherungen plant das Programm nicht.
- **Randabschluss ohne Attika:** Ein Hinweis erscheint, ein Bauteil dafür gibt es noch nicht.
- **Retentionsdach:** Speicher und Abflussbeiwert dürfen dieselbe Wirkung nicht doppelt enthalten. Das Programm weist darauf hin, prüfen muss es die Planung.
- **Ablaufnamen in der Dachaufsicht:** Im Grundriss läuft die Streifenkante durch „Ablauf 1 · 44,5 m²“. Der Text bleibt lesbar, braucht aber einen hellen Grund wie im Bereich „Gründach“.
- **Planblätter:** Die Begrünung ist auf gedruckten Plänen nicht geprüft.
- **Solarmodule:** Die Kombination mit BIM-22 folgt später.
- **Fachliche Prüfung:** Die Rechenwege sind an synthetischen Werten geprüft. Eine Durchsicht durch die Dach- und Entwässerungsplanung steht aus.

## Vorschlag für die Roadmap

| BIM-23 | Gründach planen | In Prüfung | P1 | M | BIM-13, REG-01, REG-02 | Extensive und intensive Begrünung und Retentionsdach auf Flachdächern, freie Streifen, Kies, Durchdringungen, Schichtmengen, Eigenlast, Höhe gegen die Attika, Übergabe an das Regenwasser | Flächen, Mengen, Last und Abfluss am L-Haus von Hand nachgerechnet, 24 Tests und Prüfbilder im [Bericht](Test/BIM-23/Gruendach.md). Übernahme der Last ins Tragwerk, IFC-Ausgabe, Planblätter und fachliche Durchsicht offen. |
