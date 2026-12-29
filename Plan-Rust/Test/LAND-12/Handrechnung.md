# LAND-12 · Handrechnung zu Absteckung, Schnitten und Differenzmengen

Diese Sollwerte sind vor dem ersten Lauf entstanden und stammen nicht aus dem Programm. Alle Maße, Koordinaten und Bezeichnungen sind erfunden.

## 1 Ausgangslage

Grundlage ist das synthetische Hanghaus aus LAND-01 mit der Zufahrt und dem Zugang aus LAND-08.

- Lokale Meter, X nach rechts, Y nach unten. Projekt-Null ist der Fußboden im EG mit 640,000 m.
- Der Bestand ist die Ebene z = 640,10 + 0,01 · x − 0,09 · y zwischen −10 und 20 m.
- Die Planung hat Höhenpunkte auf dem Raster x = −10, −7, −3, 0, 8,18, 8,55, 10,1, 12, 16,5, 20 und y = −10, −2, 0, 2, 4, 8, 11,5, 20. Alle Rasterlinien sind Bruchkanten.

Für den Weltbezug gilt ein erfundenes System: EPSG:25832, Höhenbezug „Übungsbezug H1“, Projekt-Null bei Ost 600.000,000, Nord 5.200.000,000 und Höhe 640,000, Drehung 30°, Maßstab 1.

Ost = 600.000 + x · cos 30° + y · sin 30°
Nord = 5.200.000 + x · sin 30° − y · cos 30°

## 2 Absteckpunkte

Die Außenwände von Haus und Anbau sind 0,36 m dick, die der Garage 0,24 m. Die Ecken liegen um die halbe Dicke außerhalb der Wandachsen. Höhe ist der Fußboden im EG.

| Punkt | x | y | Ost | Nord | Höhe |
|---|---:|---:|---:|---:|---:|
| Haus, Ecke 1 | −0,18 | −0,18 | 599.999,7541 | 5.200.000,0659 | 640,000 |
| Haus, Ecke 2 | 8,18 | −0,18 | 600.006,9941 | 5.200.004,2459 | 640,000 |
| Haus, Ecke 3 | 8,18 | 1,82 | 600.007,9941 | 5.200.002,5138 | 640,000 |
| Haus, Ecke 4 | 16,18 | 1,82 | 600.014,9223 | 5.200.006,5138 | 640,000 |
| Haus, Ecke 5 | 16,18 | 8,18 | 600.018,1023 | 5.200.001,0059 | 640,000 |
| Haus, Ecke 6 | −0,18 | 8,18 | 600.003,9341 | 5.199.992,8259 | 640,000 |
| Garage, Ecke 1 | −7,12 | −2,12 | 599.992,7739 | 5.199.998,2760 | 640,000 |
| Garage, Ecke 2 | −2,88 | −2,12 | 599.996,4458 | 5.200.000,3960 | 640,000 |
| Garage, Ecke 3 | −2,88 | 4,12 | 599.999,5658 | 5.199.994,9920 | 640,000 |
| Garage, Ecke 4 | −7,12 | 4,12 | 599.995,8939 | 5.199.992,8720 | 640,000 |

Probe für Haus, Ecke 1: Ost = −0,18 · 0,866025 − 0,18 · 0,5 = −0,245885. Nord = −0,18 · 0,5 + 0,18 · 0,866025 = +0,065885.

**Versprung.** Zwei Wände liegen auf derselben Achse y = 0, die erste von x = 0 bis 6 mit 0,36 m Dicke, die zweite von x = 6 bis 10 mit 0,30 m. Die Außenseite springt bei x = 6 um (0,36 − 0,30) / 2 = 0,03 m. Beide Ecken (6; −0,18) und (6; −0,15) brauchen einen eigenen Punkt.

Die Zufahrt läuft von (−5, −10) nach (−5, −2) und ist 4 m breit. Sie hat an den Enden keine eigene Höhe. Es zählt das Mittel der beiden Ränder auf dem Gelände.

- Anfang: Bestand am Rand 641,00 + 0,01 · x. Bei x = −7 sind es 640,930 m, bei x = −3 sind es 640,970 m, das Mittel ist 640,950 m.
- Ende: Planung am Garagentor 640,000 − 0,040 = 639,960 m.
- Gefälle: (639,960 − 640,950) / 8 = −12,375 %.

| Punkt | x | y | Ost | Nord | Höhe |
|---|---:|---:|---:|---:|---:|
| Zufahrt, Achse, Anfang | −5 | −10 | 599.990,6699 | 5.200.006,1603 | 640,950 |
| Zufahrt, links, Anfang | −3 | −10 | 599.992,4019 | 5.200.007,1603 | 640,970 |
| Zufahrt, rechts, Anfang | −7 | −10 | 599.988,9378 | 5.200.005,1603 | 640,930 |
| Zufahrt, Achse, Ende | −5 | −2 | 599.994,6699 | 5.199.999,2321 | 639,960 |

Für die Leitungen gibt es zwei erfundene Züge. AL-01 läuft von (2, 8,4) mit der Sohle 637,900 nach (2, 18) mit der Sohle 637,700. Der Anfang liegt bei Ost 600.005,9321 und Nord 5.199.993,7254, das Ende bei Ost 600.010,7321 und Nord 5.199.985,4115. AL-02 hat keine Höhe. Ihre Punkte müssen ohne Höhe und mit dem Vermerk „offen“ erscheinen, nicht mit 0.

## 3 Geländeschnitt

Der Querschnitt B–B läuft in Ost-West-Richtung durch die Mitte des Hauses, also auf y = 4. Diese Linie ist eine Bruchkante der Planung. Der Bestand ist dort 639,74 + 0,01 · x.

| x | Bestand | Planung | Unterschied |
|---:|---:|---:|---:|
| −10 | 639,640 | 639,640 | 0,000 |
| −7 | 639,670 | 639,960 | +0,290 |
| −3 | 639,710 | 639,960 | +0,250 |
| 0 | 639,740 | 639,560 | −0,180 |
| 10,1 | 639,841 | 639,560 | −0,281 |
| 12 | 639,860 | 639,960 | +0,100 |
| 16,5 | 639,905 | 639,960 | +0,055 |
| 20 | 639,940 | 639,940 | 0,000 |

Die Vorzeichen wechseln bei x = −3 + 3 · 0,25 / 0,43 = −1,255814 und bei x = 10,1 + 1,9 · 0,281 / 0,381 = 11,501312.

- Auftrag: 0,435000 + 1,080000 + 0,218023 + 0,024934 + 0,348750 + 0,096250 = **2,202957 m²**
- Abtrag: 0,113023 + 2,328050 + 0,196884 = **2,637957 m²**

Eine eigene Linie von (6, 0) nach (6, 11,5) quert vier Felder, in denen die Planung eben ist. Die Unterschiede an y = 0, 2, 4, 8 und 11,5 sind −0,340, −0,160, −0,240, −0,680 und −1,065 m.

- Abtrag: 0,50 + 0,40 + 1,84 + 3,05375 = **5,79375 m²**, Auftrag 0.

## 4 Differenzmengen

**Exakter Fall.** Zwei Netze über 10 × 10 m. Das alte ist eben auf 100,00 m. Das neue steigt von 99,90 m bei x = 0 auf 100,10 m bei x = 10. Die Netze schneiden sich bei x = 5. Abtrag und Auftrag sind je ½ · 5 · 0,10 · 10 = **2,500 m³**.

**Hanghaus.** Das EG wird um 10 cm angehoben. Alle Punkte am Rand bleiben, die inneren steigen um 6,7 bis 10 cm. Kein Punkt sinkt, der Abtrag ist also 0. Je Rasterfeld ist das Volumen Fläche / 3 mal der Summe der drei Höhenunterschiede je Dreieck. Welche Diagonale das Netz wählt, ist von Hand nicht festgelegt. Die Summe aller 63 Felder ergibt mit der jeweils kleineren und der jeweils größeren Möglichkeit

53,60 m³ ≤ Auftrag ≤ 55,46 m³.

Zusätzlich gilt eine Probe, die ohne die Mengenrechnung des Programms auskommt: Beide Planungen stehen als Dreiecke in den LandXML-Dateien. Die Summe der Prismen über einer festen Bezugshöhe, neu minus alt, muss denselben Auftrag ergeben.

Durch die Anhebung ändern sich alle Höhen der Gebäudepunkte um +0,100 m, die Lage bleibt. Das Tor der Garage steigt von 639,960 auf 640,060 m, der Anfang der Zufahrt an der Straße bleibt bei 640,950 m.

## 5 Abweichung einer Rückmessung

Ein Punkt wird mit +12 mm in Ost, −9 mm in Nord und +5 mm in der Höhe zurückgemessen. Die Abweichung in der Lage ist √(12² + 9²) = **15,0 mm**, in der Höhe **+5,0 mm**. Bei einer eingegebenen Toleranz von 20 mm ist der Punkt eingehalten, bei 10 mm nicht. Ohne Eingabe gibt es kein Urteil. Das Programm schlägt keinen Wert vor.
