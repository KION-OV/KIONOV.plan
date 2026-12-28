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

## Satteldachgaube, Rücksprung und zurückgesetztes Obergeschoss

Ergänzt am 28. Dezember 2026, bevor die zugehörigen Tests geschrieben waren.

**Satteldachgaube über C**, x = 11,30 bis 13,70 auf der Nordseite, Front 0,50 hinter der Außenflucht und 0,50 über der Dachfläche, Neigung 45°. Der Abstand vom Gaubenfirst heißt a, höchstens 1,20.

- Oberkante über der Traufe des Hauptdachs: Gaube 0,50 + 0,50 + 1,20 − a = 2,20 − a, Hauptdach t im Abstand t von der Außenflucht. Die Gaube liegt bis t = 2,20 − a höher.
- Zusätzlicher Rauminhalt: 2 × ∫ (1,70 − a)² ÷ 2 über a von 0 bis 1,20 = (1,70³ − 0,50³) ÷ 3 = **1,596 m³**, BRI DG = **644,942 m³**
- Dachunterseite unter der Gaube: 0,50 + 2,20 − a = 2,70 − a. Sie liegt bis a = 0,70 mindestens auf 2,00 m. Im Hauptdach beginnt diese Höhe bei t = 1,50. Vom Streifen t = 0,50 bis 1,50 zählen damit 1,40 × 1,00 = 1,40 m² voll statt halb.
- C im DG: 33,232 m² ab 2 m, 7,960 m² von 1 bis 2 m, 0,936 m² darunter. Wohnfläche C = 79,160 + 0,700 = **79,860 m²**

**Flaches Haus mit zwei Geschossen** für die beiden nächsten Fälle: Außenwände 0,30 dick auf den Achsen 0 bis 10,00 und 0 bis 8,00, lichte Höhe 2,67 und 2,50, Geschossplatten 0,33, Dachplatte 0,20. Je Geschoss ein Raum.

- EG: BGF = 10,30 × 8,30 = **85,490 m²**, NRF = 9,70 × 7,70 = **74,690 m²**, KGF = **10,800 m²**

**Rücksprung** über dem EG an der Südwestecke, Kontur x = −1,00 bis 3,00 und y = 6,00 bis 9,00. Die Außenwände des OG bleiben gezeichnet.

- Teil im Gebäude: 3,15 × 2,15 = 6,7725 m². Teil im Raum: 2,85 × 1,85 = 5,2725 m².
- OG: BGF = **78,718 m²**, NRF = **69,418 m²**, KGF = **9,300 m²**
- Die Terrasse liegt im OG auf dem EG: **6,773 m²** bis zur Außenkante der Wand darunter. Der Streifen der Kontur außerhalb des Hauses zählt nicht.
- Wohnfläche einer Einheit aus Raum und Terrasse: 69,4175 + 6,7725 ÷ 4 = **71,111 m²**
- BRI EG = 85,49 × 3,00 + 6,7725 × 0,33 = **258,705 m³**. Unter der Terrasse zählt deren Platte mit (Annahme). BRI OG = 78,7175 × (0,33 + 2,50 + 0,20) = **238,514 m³**

**Zurückgesetztes OG**, Außenwände auf den Achsen 0 bis 10,00 und 0 bis 5,00, Dachplatte bis y = 5,00. Die Platte über dem EG bleibt vollständig.

- OG: BGF = 10,30 × 5,30 = **54,590 m²**, NRF = 9,70 × 4,70 = **45,590 m²**, KGF = **9,000 m²**
- BRI EG = 256,470 + (85,490 − 54,590) × 0,33 = **266,667 m³**, BRI OG = 54,590 × 3,03 = **165,408 m³**

## Zweites Beispiel zur Konventionalfläche

Ein [Vortrag zur Südtiroler Wohnbauförderung](https://slideplayer.org/slide/14806517/) rechnet 80 m² Wohnfläche, 20 m² Garage, 30 m² Keller und 12 m² Balkon zu **124 m²**: 80 × 1,25 + 20 × 0,60 + 30 × 0,30 + 12 × 0,25.
