# STR-05 · Handrechnung zu Verformung und Reaktionen

Die Sollwerte stehen fest, bevor das Programm sie gerechnet hat. Weicht das Programm ab, wird zuerst das Programm geprüft. Angesetzt ist überall Beton mit E = 31 GPa, ohne Abzug für Risse und ohne Kriechen.

## 1 · Einfeldträger

Querschnitt 30/50 cm, Stützweite 6,00 m, g = 30 kN/m, q = 10 kN/m.

I = 0,30 · 0,50³ / 12 = 3,125 · 10⁻³ m⁴, EI = 96 875 kNm²

| Größe | Rechnung | Soll |
|---|---|---:|
| Auflager G je Seite | 30 · 6 / 2 | 90,0 kN |
| Auflager Q je Seite | 10 · 6 / 2 | 30,0 kN |
| Querkraft am Auflager, G + Q | 40 · 6 / 2 | 120,0 kN |
| Moment in Feldmitte | 40 · 6² / 8 | 180,0 kNm |
| Moment bei 1,50 m | 120 · 1,5 − 40 · 1,5² / 2 | 135,0 kNm |
| Durchbiegung in Feldmitte | 5 · 40 · 6⁴ / (384 · 96 875) | 6,968 mm |
| Durchbiegung bei 1,50 m | q · x · (L³ − 2 L x² + x³) / (24 EI) | 4,965 mm |
| Moment für die Tragfähigkeit | (1,35 · 30 + 1,5 · 10) · 36 / 8 | 249,75 kNm |
| Auflager für die Tragfähigkeit | 55,5 · 3 | 166,5 kN |

Die Nachweise sind dieselben wie in LIVE-05 und müssen aus den übergebenen Schnittgrößen wieder dort landen: Biegung 0,79, Bügel 0,52, Schlankheit 0,91.

## 2 · Träger über zwei Felder

Zwei Felder zu 5,00 m, 20 kN/m.

| Größe | Rechnung | Soll |
|---|---|---:|
| Endauflager | 3/8 · 20 · 5 | 37,5 kN |
| Mittelauflager | 10/8 · 20 · 5 | 125,0 kN |
| Moment über der Mitte | −20 · 5² / 8 | −62,5 kNm |
| Größtes Feldmoment | 9/128 · 20 · 5² | 35,16 kNm |

Summe 37,5 + 125 + 37,5 = 200 = 20 · 10.

Dieser Fall prüft auch die Übergabe. Der Überschlag aus LIVE-05 kannte nur Felder ohne Endmoment. Aus Lasten und Endmomenten muss derselbe Verlauf entstehen wie im Rechenkern.

## 3 · Rahmen mit Verschiebung

Stiele 30/30 cm, h = 4,00 m, Füße eingespannt. Riegel 30/50 cm, L = 6,00 m, biegesteife Ecken.

I_S = 6,75 · 10⁻⁴ m⁴, EI_S = 20 925 kNm², k = (I_R / I_S) · (h / L) = 3,0864

### Waagrechte Kraft 20 kN an einer Ecke

| Größe | Rechnung | Soll |
|---|---|---:|
| Moment am Fuß | H h / 2 · (3k + 1) / (6k + 1) | 21,02 kNm |
| Moment an der Ecke | H h / 2 · 3k / (6k + 1) | 18,98 kNm |
| Lotrechtes Kräftepaar | 2 · 18,98 / 6 | ±6,33 kN |
| Waagrecht je Fuß | 20 / 2 | 10,0 kN |
| Verschiebung der Ecken | h² · (2 · 21,02 − 18,98) / (6 EI_S) | 2,94 mm |

Kontrolle um einen Fußpunkt: 20 · 4 = 80 = 2 · 21,02 + 6,33 · 6.

### Gleichlast 40 kN/m auf dem Riegel

| Größe | Rechnung | Soll |
|---|---|---:|
| Moment an der Ecke | q L² / (6 (k + 2)) | 47,19 kNm |
| Moment am Fuß | q L² / (12 (k + 2)) | 23,59 kNm |
| Schub am Fuß | (47,19 + 23,59) / 4 | 17,69 kN |
| Moment in Riegelmitte | 180 − 47,19 | 132,8 kNm |
| Lotrecht je Fuß | 40 · 6 / 2 | 120,0 kN |

Die Formeln rechnen ohne Längsdehnung. Eine unabhängige ebene Rechnung mit Dehnung (eigenes Skript, nicht der Rechenkern von PLAN) ergibt 21,08 und 21,00 kNm an den Füßen, 2,953 und 2,940 mm an den Ecken und unter Gleichlast 47,13 und 23,52 kNm. Zugelassen ist deshalb 1 % Abweichung von der Handrechnung.

## 4 · Unterzug im Referenzbüro

Unterzug 30/50 cm zwischen den Stützen bei x = 24 und 30 m, dazu 40 kN veränderlich in Feldmitte. Geprüft wird der Unterschied mit und ohne diese Last.

| Größe | Rechnung | Soll |
|---|---|---:|
| Zuwachs je Auflager | 40 / 2 | 20,0 kN |
| Zuwachs des Moments in Feldmitte | 40 · 6 / 4 | 60,0 kNm |
| Zuwachs der Durchbiegung | 40 · 6³ / (48 · 96 875) | 1,858 mm |
