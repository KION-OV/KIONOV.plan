# REG-04 · Handrechnung zur Grundstücksentwässerung

29. Dezember 2026 · vor dem ersten Vergleich mit dem Programm festgelegt · nur synthetische Daten

Alle Regenspenden und Abflussbeiwerte sind frei gewählte Prüfwerte ohne Bezug zu einer Norm oder zu einem Ort.

## 1. Grundstück

24 × 24 m, x zeigt nach Osten, y nach Süden. Der Hang fällt gleichmäßig nach Süden: z = 101 − 0,05 · y, also von 101,00 m auf 99,80 m. Im südwestlichen Teil liegt eine Senke mit rautenförmigem Rand und einem Tiefpunkt in der Mitte.

| Punkt | x | y | Höhe | Lage |
|---|---:|---:|---:|---|
| W | 2 | 20 | 100,00 | Rand, auf dem Hang |
| N | 4 | 18 | 100,10 | Rand, auf dem Hang |
| E | 6 | 20 | 100,00 | Rand, auf dem Hang |
| S | 4 | 22 | 99,90 | Rand, tiefste Stelle |
| C | 4 | 20 | 99,40 | Tiefpunkt |

Eine Rinne (OW-001) liegt von (3 | 22) bis (5 | 22) und geht durch S. Damit läuft die volle Senke an einer festgelegten Stelle in eine geplante Anlage über. Das ist der kontrollierte Überlauf.

## 2. Senke

| Größe | Rechnung | Wert |
|---|---|---:|
| Wasserspiegel beim Überlaufen | Höhe von S | 99,90 m |
| Tiefe | 99,90 − 99,40 | 0,50 m |
| Kante C–N unter Wasser | 2 · 0,50 / 0,70 | 10/7 m |
| Kante C–W und C–E unter Wasser | 2 · 0,50 / 0,60 | 10/6 m |
| Wasserfläche Nordhälfte | 2 · ½ · 10/6 · 10/7 | 2,380952 m² |
| Wasserfläche Südhälfte | 2 · ½ · 10/6 · 2 | 3,333333 m² |
| Wasserfläche | Summe | 5,714286 m² |
| Volumen | Fläche · Tiefe / 3, Pyramide mit Spitze C | **0,952381 m³** |

## 3. Einzugsgebiete

Auf dem Hang läuft Wasser genau nach Süden. Was zwischen x = 2 und x = 6 oberhalb der Raute fällt, erreicht die Senke. Was westlich oder östlich davon fällt, läuft vorbei. Die Rinne ist 2 m breit und fängt zusätzlich den Streifen zwischen Raute und Rinne.

| Gebiet | Rechnung | Fläche |
|---|---|---:|
| Hang oberhalb der Raute | 2 · ∫ (22 − x) dx von 2 bis 4 | 76,0 m² |
| Raute | 4 · 4 / 2 | 8,0 m² |
| Senke zusammen | | **84,0 m²** |
| Rinne direkt | 2 · ∫ (4 − x) dx von 3 bis 4 | **1,0 m²** |

Mit dem Abflussbeiwert 0,3 für die Grünfläche: Senke 25,2 m², Rinne 0,3 m² abflusswirksam.

## 4. Regen 200 l/(s·ha) über 60 min

Regenhöhe 200 · 3600 / 10 000 = 72 mm.

| Größe | Rechnung | Wert |
|---|---|---:|
| Zulauf zur Senke | 25,2 · 0,072 | 1,814400 m³ |
| bleibt in der Senke | Volumen aus Abschnitt 2 | 0,952381 m³ |
| Überlauf in die Rinne | Differenz | **0,862019 m³** |
| direkt in die Rinne | 0,3 · 0,072 | 0,021600 m³ |
| Volumen ab Rinne | Summe | **0,883619 m³** |
| Abfluss ab Rinne | (0,3 + 25,2) · 200 / 10 000 | **0,51 l/s** |

Der Abfluss gilt, sobald die Senke voll ist. Vorher kommt nur der direkte Zulauf an. Die Senke zählt deshalb mit ihrer ganzen Fläche zum Abfluss, beim Volumen fehlt die Füllung.

## 5. Leitungsnetz

| Strecke | von | bis |
|---|---|---|
| AL-01 | Rinne OW-001 (4 \| 22) | Schacht AS-01 (12 \| 22) |
| AL-02 | Balkon BK-01 | Schacht AS-01 |
| AL-03 | Schacht AS-01 | Grundstücksgrenze (24 \| 23) |

Der Balkon misst 3,0 × 1,5 m und hat einen Ablauf. Abflussbeiwert 1,0.

| Strecke | wirksam mit Senke | Abfluss | Volumen |
|---|---:|---:|---:|
| AL-01 | 25,5 m² | 0,51 l/s | 0,883619 m³ |
| AL-02 | 4,5 m² | 4,5 · 200 / 10 000 = 0,09 l/s | 4,5 · 0,072 = 0,324 m³ |
| AL-03 | 30,0 m² | **0,60 l/s** | **1,207619 m³** |

## 6. Gegenprobe ohne Überlauf: 300 l/(s·ha) über 10 min

Regenhöhe 18 mm. Der Senke fließen 25,2 · 0,018 = 0,4536 m³ zu, weniger als ihr Volumen. Sie läuft nicht über.

| Strecke | Abfluss | Volumen |
|---|---:|---:|
| AL-01 | 0,3 · 0,03 = 0,009 l/s | 0,0054 m³ |
| AL-02 | 4,5 · 0,03 = 0,135 l/s | 0,081 m³ |
| AL-03 | 0,144 l/s | 0,0864 m³ |

## 7. Grenzfall ohne Anschluss und ohne Versickerung

Dasselbe Netz, am Ende von AL-03 steht kein Ziel. Eine Versickerung oder Rückhaltung ist nicht eingetragen. Erwartet wird kein Ergebnis „0“ und kein stilles Ende: AL-03 führt weiter 0,60 l/s und 1,207619 m³. Beides steht als offener Befund ohne Ziel im Lageplan und im Bericht.

## 8. Dach am L-Haus aus REG-01

300 l/(s·ha) über 5 min, Beiwert 0,9. Fallrohr Südwest mit 20,25 m² Grundfläche:

| Größe | Rechnung | Wert |
|---|---|---:|
| wirksam | 20,25 · 0,9 | 18,225 m² |
| Abfluss | 18,225 · 0,03 | 0,54675 l/s |
| Volumen | 18,225 · 0,009 | 0,164025 m³ |

Der Abfluss muss dem Wert aus REG-01 genau entsprechen, denn beide lesen denselben Rechenschritt für die abflusswirksame Fläche.
