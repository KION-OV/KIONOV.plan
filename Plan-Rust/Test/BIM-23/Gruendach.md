# BIM-23 · Gründach planen

## Plan

### Umfang

- Begrünte Flächen auf einem Dach aus BIM-13: extensiv, intensiv oder Retentionsdach. Jede Fläche hat eigene Dicken für Substrat, Dränschicht, Retentionslage, Schutzlage und Wurzelschutzbahn.
- Vegetationsfreie Streifen an Dachrand, Attika, Abläufen, Durchdringungen und Gauben. Die Streifen entstehen aus der Dachgeometrie und laufen bei jeder Änderung mit.
- Schubschwellen auf geneigten Dächern und ein Randprofil an Dachkanten ohne Attika.
- Drei Dachtypen ohne eigene Vegetationsschichten: ein Aufbau für die vorhandene Dachplatte ohne zweite Betonlage, nach dem Muster von `flach-warm-platte`, und je ein Aufbau mit Stahlbeton und mit Brettsperrholz.
- Ergebnisse: begrünte Fläche, Kiesstreifen, Schichtmengen, Aufbauhöhe gegen die Attika, Eigenlast trocken und wassergesättigt.
- Übergabe an die vorhandene Regenwasserrechnung: Abflussbeiwert je Teilfläche und Rückhaltevolumen, jeweils mit Quelle. Eine zweite Rechnung entsteht nicht.
- Darstellung in Dachaufsicht, Schnitt, 3D und Mengen. Bedienung von Hand und über den KI-Agenten mit derselben Fachoperation.

Nicht enthalten: Tragfähigkeit (Tragwerk), Feuchte und Wärme (KIONOV.buildingphysics), Pflanzenauswahl und Pflege. Solarmodule plant BIM-22, beide Pakete stimmen sich über Durchdringungen und Aufbauhöhe ab.

### Datenmodell

`Gruendach` hängt über die Dachkennung an einem Dach und liegt bei den Dächern im Ausbau des Baukörpers. Ältere Projekte haben keinen Eintrag und öffnen unverändert.

| Teil | Inhalt |
|---|---|
| `Gruendach` | Dach, Flächen, Kiesdicke, Durchdringungen, Randprofil, belegte Angaben für das ganze Dach |
| `Feld` | Kennung, Name, Begrünungsart, eigener Umriss oder das übrige Dach, Schichtdicken, Schubschwellen, belegte Angaben |
| `Randprofil` | Höhe und Breite des Profils an Dachkanten ohne Attika |
| `Schwellen` | Abstand in der Dachneigung, Höhe und Breite der Schubschwellen |
| `Durchdringung` | Kennung, Name, Ort, Breite und Tiefe |
| Angaben am Dach | Streifenbreite am Rand, an Abläufen, an Durchdringungen und Gauben, Mindestüberstand der Attika, Kieslast, Abflussbeiwert des Kiesstreifens |
| Angaben an der Fläche | Eigenlast trocken und wassergesättigt, Abflussbeiwert, Rückhaltung, größte Dachneigung, Mindestdicke des Substrats, Dachneigung, ab der eine Schubsicherung nötig ist, und ob der Abflussbeiwert die Rückhaltung schon enthält |

Ein Ablauf des Dachs kennt zusätzlich seinen Durchmesser in Millimetern. Eingetragen wird er in der Dachentwässerung. Fehlt er, bleibt die Datei wie bisher.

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

- Das Dach wird in konvexe Stücke zerlegt, die es genau einmal bedecken: Durchdringungen, Gauben, begrünte Flächen, Kiesstreifen und übrige Dachfläche. Alle Ansichten, Mengen und das Regenwasser lesen diese eine Zerlegung.
- Der Randstreifen läuft an jeder Außenkante und an Höhenversätzen entlang, auch um einspringende Ecken. Hinter einer Attika beginnt er an ihrer Innenseite.
- Um einen Ablauf bleibt ein Quadrat frei. Die eingegebene Breite zählt ab dem Rand des Ablaufs. Ohne eingetragenen Durchmesser zählt sie ab der Mitte, und ein Hinweis nennt das. Um eine Durchdringung oder Gaube zählt sie ab deren Rand.
- Volumen und Eigenlast gehen über die wahre Fläche in der Dachneigung, die Rückhaltung über die Grundfläche.
- Freie Höhe der Attika = Oberkante Attika − höchste Stelle des Aufbaus. Sie wird je begrünter Fläche und am Kiesstreifen geprüft.
- An Dachkanten ohne Attika steht das Randprofil außen bündig an der Kante. Es nimmt keine Fläche weg. Fehlt es, bleibt der Randabschluss offen. Ist es niedriger als der Aufbau an der Kante, erscheint eine Warnung.
- Schubschwellen liegen auf Höhenlinien, gemessen ab der tiefsten Stelle der Dachfläche. Das Programm nennt Anzahl, Länge und den Hangabtrieb je Meter: wassergesättigte Eigenlast × Abstand × sin α, ohne Reibung und ohne Teilsicherheitsbeiwert. Ob die Schwellen und ihre Befestigung halten, prüft das Tragwerk. Ihr Volumen ist im Substrat nicht abgezogen.
- Fehlt eine Last, ein Beiwert, eine Breite oder ein Mindestmaß, bleibt das Ergebnis offen. Null oder ein üblicher Wert wird nie eingesetzt.

### Übergabe an das Regenwasser

REG-01 rechnet weiter allein. Der Schritt „abflusswirksame Fläche“ eines Ablaufs bekommt zusätzliche Eingaben: begrünte Fläche und Kies seines Einzugsgebiets, jeweils mit eigenem Beiwert und Quelle. Der Beiwert des Dachs gilt nur noch für den Rest. Bedecken Begrünung und Kies das Dach ganz, fragt die Dachentwässerung nicht mehr danach. Dächer ohne Begrünung rechnen wie bisher.

Bei einem Retentionsdach zählt die eingetragene Rückhaltung in REG-02 als vorhandener Speicher, und zwar nur für Flächen, deren Wasser über die zugeordneten Fallrohre läuft. Voraussetzung ist die Angabe, dass der Abflussbeiwert die Rückhaltung nicht enthält. Enthält er sie schon, zählt sie kein zweites Mal. Fehlt die Angabe, bleibt sie offen und das Volumen zählt nicht.

### Übergabe an das Tragwerk

- Der Probelauf setzt die wassergesättigte Eigenlast einer Begrünung auf der Dachplatte als ständige Last zusätzlich zur Dachauflast an, gleichmäßig über die ganze Platte. Das Ergebnis nennt Last, Fläche und Dach. Die Verteilung ist vereinfacht: Ein schweres Beet wirkt nicht örtlich.
- Enthält die eingetragene Dachauflast die Begrünung schon, schaltet ein Haken die zusätzliche Last ab.
- Eine Begrünung mit offener Last und eine Begrünung auf einem Dach mit eigener Tragschicht stehen unter „Nicht enthalten“.
- Die Tragangaben zeigen Eigenlast und Hangabtrieb zum Ablesen vor der Übergabe an KIONOV.struct.

### Zusammen mit der Solaranlage

- Durchdringungen des Gründachs sind für BIM-22 Hindernisse mit dem dort eingetragenen Abstand. Eine später gesetzte Lichtkuppel macht betroffene Module ungültig, die Vorschau nennt das.
- Ein Modulfeld über der Begrünung steht auf der Oberkante des Aufbaus.
- Das Gründach nennt Zahl und Fläche der Module über der Begrünung. Module parallel zum Dach und Begrünung an derselben Stelle ergeben eine Warnung. Wie viel Schatten die Pflanzen vertragen, beurteilt das Programm nicht.

### Ausgabe

- IFC: je Schicht, Kiesstreifen, Schubschwellen einer Fläche und Randprofil ein `IfcCovering` mit eigenem Körper, Dicke, Fläche und Volumen oder Länge. Durchdringungen und die Quellen der Kennwerte fehlen.
- Planblatt `Gruendach.pdf` im Ausgabepaket: Aufsicht je Dach auf A3 im passenden Maßstab mit Schichten, Streifen, Abläufen, Eigenlast und offenen Punkten.
- Mengen: eigene Tabelle für Schubschwellen und Randprofile.

### Bedienung

„Gründach“ steht im Befehlsfeld, im Browser unter „Listen“ und im Rechtsklickmenü des Dachs als „Begrünung …“. Links liegt der Grundriss, rechts stehen Ergebnis, Quellen und Befunde. Im schmalen Fenster steht die Spalte unter dem Grundriss. Jede Änderung zeigt zuerst eine Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück. Der KI-Agent nutzt mit dem Fachauftrag „Gründach“ dieselbe Fachoperation.

Das Ausgabepaket enthält `Gruendach.txt` mit Flächen, Schichtmengen, Eigenlast und Quellen und das Planblatt `Gruendach.pdf`.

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

Weitere Fälle, wieder mit frei gewählten Prüfwerten:

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Abläufe mit 200 mm Durchmesser, begrünt West und Ost | 34,125 − 1,0² − 2² und 34,125 − 8 − 1,0² | 29,125 und 25,125 m² |
| L-Dach ohne Attika, Randprofil | 24 + 16 × 1,0002 | 40,003 m |
| Satteldach 10 × 6 m mit 35°, begrünt | (10 − 2 × 0,5) × (6 − 2 × 0,5) | 45,00 m² |
| Schleppgaube 2 m breit, Tiefe | 1,0 / (tan 35° − tan 10°) | 1,909 m |
| Fläche der Gaube | 2 × 1,909 | 3,818 m² |
| Begrünt mit Gaube, Streifen 0,50 m | 45 − 3 × 2,509 | 37,474 m² |
| Schubschwellen alle 1,0 m | je Seite 3 / cos 35° = 3,66 m, also 3 Schwellen zu 9 m | 6 Stück, 54 m |
| Hangabtrieb je Schwelle | 1,6 × 1,0 × sin 35° | 0,918 kN/m |
| Mehrlast im Probelauf | wie Eigenlast wassergesättigt am L-Haus | 108,03 kN |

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

Lauf vom 27. Dezember 2026, Release-Bau unter Windows. Das Testprogramm enthält 2462 Tests, 14 davon sind seit dem gemeinsamen Stand vom 26. Dezember neu.

- Ganzer Lauf: 2391 bestehen, keiner scheitert, 71 sind als ignoriert markiert.
- Neu geprüft sind Abläufe mit Durchmesser, Gauben, Randprofil, Schubschwellen, Rückhaltung ohne doppelte Zählung, Auflast im Probelauf, IFC, Solaranlage und Planblatt. Dazu kommen der Streifen am Ortgang und die Einzugsfläche an der einspringenden Ecke.
- Die Handrechnung oben, der verschobene Ablauf und der Speicher des Retentionsdachs sind einzeln belegt. Ein Raster mit 5 cm Teilung prüft unabhängig von der Zerlegung, dass die Begrünung in keinen Streifen reicht.
- Die Bedienung ist mit echten Maus- und Tastenereignissen bei 1440 × 900, 1280 × 720, 1024 × 768 und 720 × 640 geprüft.

## Prüfbilder

Haus am Hof mit Flachdach auf der Dachplatte, 0,35 m hoher Attika, zwei Abläufen mit 100 mm Durchmesser, Lichtkuppel, extensiver Fläche und Staudenbeet. Die Dachfläche ist 11,64 × 7,64 − 4 × 2 = 80,93 m². Die beiden letzten Bilder zeigen dasselbe Haus mit Satteldach. Aufruf: `kionov-plan.exe --fensterprobe=1440 --pruefab=269`. Kommen vorher Bilder hinzu, verschiebt sich die Nummer.

| Bild | Zu sehen |
|---|---|
| [Dachaufsicht](Gruendachaufsicht.png) | Freie Streifen an Rand, einspringender Ecke, Abläufen und Lichtkuppel, Ablaufnamen auf hellem Grund |
| [Schnitt](Gruendachschnitt.png) | Begrünung und Kies auf der Dämmung, eine Betonlage, Aufbau unter der Attika |
| [3D](Gruendach-3D.png) | Höherer Aufbau des Staudenbeets, Kiesflächen |
| [Bereich](Gruendachbereich.png) | Ergebnis und Schichtmengen neben dem Grundriss |
| [Formular](Gruendachformular.png) | Aufbau, Schubschwellen und Angaben mit Quelle |
| [Streifen, Rand und Kies](Gruendachstreifen.png) | Streifenbreiten, Kiesdicke und Angaben mit Quelle |
| [Durchdringung](Gruendachdurchdringung.png) | Lage und Größe der Lichtkuppel |
| [Dachentwässerung](Gruendachentwaesserung.png) | Einzugsflächen und Abfluss mit begrüntem Dach |
| [Geneigtes Dach](Gruendach-Steildach.png) | Begrünung mit Schubschwellen, Randprofil und Gaube |
| [Geneigtes Dach im Bereich](Gruendach-Steildachbereich.png) | Schubschwellen und Streifen um die Gaube im Grundriss |
| [Planblatt Flachdach](Planblatt-Flachdach.png) | `Gruendach.pdf` des L-Hauses in A3 |
| [Planblatt Satteldach](Planblatt-Satteldach.png) | `Gruendach.pdf` mit Schubschwellen und Randprofil |

Alle zehn Fensterbilder sind bei 1440 und 720 px angesehen, vier davon auch bei 1024 px, dazu die beiden Planblätter. Der Schnitt auf einem Blatt des Planbuchs ist ebenfalls geprüft und zeigt Begrünung und Kies. Er liegt hier nicht als Bild bei, weil das Dach im Testaufbau auf 3,00 m Höhe sitzt und dort die Dachplatte verdeckt. Im Schnitt aus dem Programm liegt der Aufbau auf der Platte.

Beim Ansehen fielen fünf Mängel auf, die vorher kein Test gemeldet hatte. Alle sind behoben:

- **Streifen am Ortgang:** Bei einem Satteldach konnte der Kiesstreifen an einem Ortgang ganz entfallen. Begrünte Fläche, Kies und Eigenlast waren dann falsch. Ursache war eine Probe genau auf dem First. Ein Test prüft jetzt 60 Satteldächer in verschiedenen Größen und Drehungen.
- **Dachentwässerung:** Die Einzugsfläche lief in der Zeichnung über die einspringende Ecke des L-Hauses hinaus. Die Zahlen waren richtig. Auch dafür gibt es einen Test.
- **Formular:** Die Einheit verschwand, sobald ein Feld ausgefüllt war. Sie steht jetzt immer neben dem Feld.
- **Planblatt:** Die Innenkante der Attika war an der Tiefseite dünner gezeichnet als an den übrigen Seiten.
- **Bereich:** Bei einem Dach ohne Ablauf stand der Streifen um Abläufe als offen da. Die Zeile entfällt dort.

## Offene Punkte

- **Fachliche Durchsicht:** Alle Rechenwege sind an synthetischen Werten geprüft. Eine Durchsicht durch die Dach-, Entwässerungs- und Tragwerksplanung steht aus. Das kann nur eine Fachperson leisten.

Bewusste Grenzen dieser Fassung:

- Der Probelauf verteilt die Last der Begrünung gleichmäßig über die Dachplatte. Ein schweres Beet wirkt nicht örtlich. Dächer mit eigener Tragschicht bekommen die Last nicht automatisch.
- Schubschwellen und Randprofil sind Bauteile mit Maßen, Körper und Menge. Ihre Tragfähigkeit und Befestigung sind nicht nachgewiesen. An Ecken stoßen die Profile stumpf aneinander, ein Gehrungsschnitt fehlt.
- Die IFC-Datei enthält weder Durchdringungen noch die Quellen der Kennwerte.
- Der gedruckte Grundriss zeigt weiterhin keine Dachaufsicht. Dafür gibt es das eigene Planblatt.
- Ein Ablauf wird als Kreis mit seinem Durchmesser geführt, der freie Streifen darum als Quadrat.
- Im Schnitt bleibt zwischen Dachplatte und Gefälledämmung zur hohen Seite Luft. Das Dachmodell aus BIM-13 rechnet mit gleichmäßiger Dicke und führt den Punkt im eigenen Bericht.
- Die Eigenlast der Solarmodule ist in der Last der Begrünung nicht enthalten.
- Dacheinbauten bekommen denselben Streifen wie eigene Durchdringungen. Wartungswege und der Freiraum um Anschlagpunkte bleiben ohne Begrünung und ohne Kies. Ihr Belag fehlt in Mengen und Eigenlast, ein Hinweis nennt die Fläche.

## Vorschlag für die Roadmap

| BIM-23 | Gründach planen | In Prüfung | P1 | M | BIM-13, REG-01, REG-02 | Extensive und intensive Begrünung und Retentionsdach auf flachen und geneigten Dächern, freie Streifen um Rand, Abläufe, Durchdringungen und Gauben, Kies, Schubschwellen, Randprofil, Schichtmengen, Eigenlast, Übergabe an Regenwasser, Probelauf im Tragwerk, IFC und Planblatt, Abstimmung mit der Solaranlage | Flächen, Mengen, Last, Hangabtrieb und Abfluss von Hand nachgerechnet, Tests und Prüfbilder im [Bericht](Test/BIM-23/Gruendach.md). Fachliche Durchsicht offen. |
