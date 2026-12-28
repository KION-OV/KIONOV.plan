# BIM-34 · Prüfblatt zum Abnahmefall

Festgelegt am 28. Dezember 2026, bevor der Rechenkern geschrieben war. Das Haus ist erfunden. Maße in Metern, x nach Osten, y nach Süden.

## Haus

| Bauteil | Lage |
|---|---|
| Außenwände, 0,40 dick | Achsen 0 bis 15,00 und 0 bis 10,00, in beiden Geschossen |
| Flurwand, 0,20 | EG, y = 2,00 von x = 0 bis 10,00 |
| Technikwand, 0,10 | EG, x = 8,00 von y = 0 bis 2,00 |
| Trennwand A\|B, 0,24 | EG, x = 5,00 von y = 2,00 bis 10,00 |
| Trennwand B\|C, 0,24 | EG, x = 10,00 von y = 0 bis 10,00 |
| Trennwand Dachboden\|C, 0,24 | DG, x = 10,00 von y = 0 bis 10,00 |
| Lichte Höhe | EG 2,67 · DG 2,50 unter der Dachplatte |
| Geschossplatten | Rohplatte 0,22 und Aufbau 0,11 |
| Satteldach, 45° | First parallel zu x, Dachunterseite in der Außenflucht 0,50 über Fußboden DG, Aufbau 0,415 quer zur Dachfläche |
| Treppe in C | 0,90 breit, 4,20 lang, 16 Steigungen, Öffnung im DG 1,00 × 2,80 |
| Balkon im DG an der Ostseite | 1,50 × 4,00 |

Einheiten: Wohnung A und Wohnung B im EG, Wohnung C über EG und DG mit Treppe und Balkon, dazu Gemeinschaft mit Flur, Technik und Dachboden.

## Handrechnung vor der Änderung

- A = 4,68 × 7,70 = **36,036 m²**, B = 4,76 × 7,70 = **36,652 m²**
- C im EG = 4,68 × 9,60 = 44,928 m². Davon ab der Treppenlauf mit 0,90 × 4,20 = 3,78 m², bleiben 41,148 m².
- C im DG = 44,928 m². Die Dachunterseite liegt bei y = 0,20 auf 0,90 m, bei y = 0,30 auf 1,00 m, bei y = 1,30 auf 2,00 m und bei y = 1,80 auf 2,50 m, auf der Südseite spiegelgleich.
  - unter 1 m: 2 × 0,10 × 4,68 = 0,936 m²
  - von 1 m bis unter 2 m: 2 × 1,00 × 4,68 = 9,360 m², zur Hälfte 4,680 m²
  - ab 2 m: 7,40 × 4,68 = 34,632 m², ohne Treppenöffnung 34,632 − 2,80 = 31,832 m²
- Balkon 6,00 m² zu einem Viertel = 1,50 m²
- **Wohnfläche C nach WoFlV** = 41,148 + 31,832 + 4,680 + 1,500 = **79,160 m²**
- BGF je Geschoss = 15,40 × 10,40 = **160,160 m²**
- NRF EG = 13,175 + 3,111 + 36,036 + 36,652 + 44,928 = **133,902 m²**, KGF = **26,258 m²**. Gegenprobe über die Wände: 20,000 + 2,304 + 1,936 + 1,848 + 0,170 = 26,258 m².
- NRF DG = 92,928 + 44,928 = **137,856 m²**, KGF = 20,000 + 2,304 = **22,304 m²**. Die Treppenöffnung zählt im oberen Geschoss mit (Annahme, siehe Bericht).
- BRI EG = 160,16 × (0,33 + 2,67) = **480,480 m³**
- BRI DG = 160,16 × (0,33 + mittlere Dachhöhe). Traufe außen 0,50 + 0,415 × √2 = 1,086899, First 5,20 höher, Mittel 3,686899. Ergebnis **643,346 m³**.
- Konventionalfläche A = 36,036 × 1,25 = **45,045 m²**. Bei C fehlt eine belegte Regel für Schrägen. Berechnet wird nur der Teil mit voller Geschosshöhe: (41,148 + 6,40 × 4,68 − 2,80) × 1,25 + 1,50 = **86,875 m²**, offen bleiben 3,20 × 4,68 = **14,976 m²**.

## Änderung

Die Trennwand A|B rückt von x = 5,00 auf x = 5,50.

| Einheit | vorher | nachher | Differenz |
|---|---:|---:|---:|
| Wohnung A | 36,036 m² | 39,886 m² | +3,850 m² |
| Wohnung B | 36,652 m² | 32,802 m² | −3,850 m² |
| Wohnung C | 79,160 m² | 79,160 m² | 0 |

BGF, NRF und BRI bleiben gleich. Nach Strg+Z und nach dem erneuten Öffnen gelten wieder die Werte vor der Änderung.

[Gegenrechnung.py](Gegenrechnung.py) summiert die Höhen unter dem Dach streifenweise und liest weder Programmcode noch Programmausgaben. Ihr Ergebnis steht in [Sollwerte.csv](Sollwerte.csv).

## Gaube und Teilgeschoss

Ergänzt am 28. Dezember 2026, bevor das Programm zum ersten Mal lief.

**Schleppgaube über C**, x = 11,50 bis 13,50 auf der Nordseite, Front 1,00 hinter der Außenflucht und 1,20 über der Dachfläche, Neigung 15°.

- Das Gaubendach trifft die Dachfläche nach 1,20 ÷ (1 − tan 15°) = 1,6392 m.
- Rauminhalt: 2,00 × 1,20 × 1,6392 ÷ 2 = 1,9671 m³ zusätzlich, BRI DG = **645,314 m³**
- Unter der Gaube liegt die Dachunterseite überall über 2 m. Der Streifen von y = 0,80 bis 1,30 zählt damit voll: 2,00 × 0,50 = 1,00 m², Wohnfläche C = 79,160 + 0,500 = **79,660 m²**.

**Teilgeschoss in A**, 2,00 × 2,00, Fußboden 0,90 höher. Darüber bleiben 1,77 m, die Fläche zählt zur Hälfte: 36,036 − 2,000 = **34,036 m²**. Die Netto-Raumfläche bleibt 36,036 m².

**Luftraum im Dachboden**, 2,00 × 2,00: NRF und BGF je 4,00 m² kleiner, KGF und BRI gleich. **Stütze in A**: 0,30 × 0,30 = 0,09 m² liegt unter 0,1 m² und mindert die Wohnfläche nicht, 0,40 × 0,40 mindert sie um 0,16 m². Beide zählen zur Konstruktionsfläche.

## Zweites Beispiel zur Konventionalfläche

Ein [Vortrag zur Südtiroler Wohnbauförderung](https://slideplayer.org/slide/14806517/) rechnet 80 m² Wohnfläche, 20 m² Garage, 30 m² Keller und 12 m² Balkon zu **124 m²**: 80 × 1,25 + 20 × 0,60 + 30 × 0,30 + 12 × 0,25.
