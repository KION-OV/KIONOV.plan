# LIVE-02 · Handrechnung zum Abnahmefall

Stand 28. Dezember 2026 · Diese Werte stehen vor dem ersten Programmlauf fest. **Das Programm dazu ist noch nicht geschrieben, es gibt noch keinen Vergleich.**

## Aufgabe

Zwei Geschosse mit gleichem Grundriss, 7,20 × 5,00 m in den Wandachsen. Betrachtet wird die Decke über dem Erdgeschoss, 18 cm Stahlbeton, frei drehbar auf vier Wänden. Die Wände des Obergeschosses stehen über denen des Erdgeschosses und belasten das Feld nicht.

## Startannahmen

| Größe | Wert | Quelle |
| --- | --- | --- |
| Beton, Stahl | C25/30, B500 | Annahme |
| Betondeckung, Stab | 20 mm, Ø 10 alle 10 cm in vier Lagen | Annahme für Innenräume |
| Stahlbeton | 25 kN/m³ | DIN EN 1991-1-1 Anhang A |
| Belag 15 mm, Estrich 60 mm | je 22 kN/m³ | Annahme nach DIN EN 1991-1-1/NA, am Normtext zu prüfen |
| Trittschalldämmung 35 mm | 1 kN/m³ | Annahme, am Normtext zu prüfen |
| Nutzlast Wohnen, A2 | 1,5 kN/m² | DIN EN 1991-1-1/NA:2010-12 Tab. 6.1DE |

## Last

- g = 0,18 · 25 + 0,015 · 22 + 0,06 · 22 + 0,035 · 1 = **6,185 kN/m²**
- p = 1,35 · 6,185 + 1,5 · 1,5 = **10,60 kN/m²**
- Gesamtlast der Decke im Grenzzustand: 10,60 · 7,20 · 5,00 = **381,6 kN**. Die Summe der Auflagerkräfte muss gleich sein.

## Ohne Mittelwand

- Spannrichtung über die kurze Seite, l = **5,00 m**.
- Nutzhöhe d = 180 − 20 − 5 = 155 mm.
- Biegeschlankheit l/d = 5000 / 155 = 32,3. Grenze nach DIN EN 1992-1-1/NA zu 7.4.2 beim Einfeld 35. Auslastung **0,92**.
- Nötige Nutzhöhe 5000 / 35 = 143 mm, mit 25 mm Randabstand 168 mm. Es reichen **17 cm**.
- Feldmomente nach Navier mit ν = 0,2: über 5,00 m 1,873 und über 7,20 m 1,080 kNm/m je 1 kN/m², im Grenzzustand **19,9** und **11,4 kNm/m**. Schranke für den einachsigen Streifen: 33,1 kNm/m.
- Querkraft höchstens 10,60 · 2,50 = 26,5 kN/m. Widerstand ohne Bügel mit d = 145 mm: 0,495 · 145 = 71,8 kN/m. Auslastung höchstens **0,37**.

Maßgebend ist die Biegeschlankheit.

## Mit Mittelwand in beiden Geschossen

- Zwei Felder 3,60 × 5,00 m, Spannrichtung quer zur neuen Wand, l = **3,60 m**.
- Durchlaufendes Endfeld, K = 1,3. l/d = 23,2, Grenze 45,5. Auslastung **0,51** statt 0,92.

## Mittelwand im Erdgeschoss gelöscht

- Die Decke spannt wieder 5,00 m.
- Die Mittelwand im Obergeschoss steht auf 5,00 m Länge ohne Wand darunter. Erwartet wird eine Warnung mit Sprung zu dieser Wand.
- Die Auslastung aus der Biegeschlankheit beträgt wieder mindestens 0,92. Das Wandgewicht kommt als Linienlast dazu.

## Einachsige Decke über 7,20 m

- l/d = 7200 / 155 = 46,5 gegen 35, Auslastung **1,33**. Nötige Nutzhöhe 206 mm, also mindestens 24 cm Dicke.
