# BIM-47 · Handrechnung

Alle Sollwerte standen vor dem ersten Programmlauf fest. Maße, Produkte und Angaben sind frei gewählte Prüfwerte. Die Nummern folgen den Lücken, die beim Zusammenführen der Pakete offen blieben.

## 2 · Öffnungen in der Dachplatte und Leitungen

Musterhaus mit einem Geschoss und Flachdach, die Einbauten stammen aus [BIM-24](../BIM-24/Dacheinbau.md): Lichtkuppel 1,20 × 1,20 m bei x = 6 m und y = 4 m, Lüfter Ø 200 mm bei x = 9 m und y = 4 m. Die Leitungen haben keine Reserve.

| Leitung | Rechnung | Erwartet |
|---|---|---|
| Kanal 250 × 150 mm, lotrecht bei x = 6 m, ohne Lichtkuppel | Platte geschlossen | Kollision |
| derselbe Kanal mit Lichtkuppel | 6 + 0,125 = 6,125 m, Öffnung bis 6,600 m | frei |
| Kanal bei x = 6,45 m | 6,45 + 0,125 = 6,575 m | frei |
| Kanal bei x = 6,48 m | 6,48 + 0,125 = 6,605 m | Kollision |
| Leitung 100 × 100 mm im Lüfter | Ecke bei 50 · √2 = 70,7 mm, Radius 100 mm | frei |
| Leitung 150 × 150 mm im Lüfter | Ecke bei 75 · √2 = 106,1 mm | Kollision |
| waagerecht in der Platte von 5,5 bis 6,5 m | Öffnung von 5,4 bis 6,6 m | frei |
| waagerecht in der Platte von 5,5 bis 7,0 m | Rest 6,6 bis 7,0 m | Kollision, Mitte bei 6,8 m |

Dreieckiger Luftraum mit den Ecken 2 / 1, 4 / 1 und 2 / 3, seine Schräge liegt auf x + y = 5. Eine Leitung von 200 × 200 mm bei 2,5 / 1,5 hat ihre äußerste Ecke bei 2,6 + 1,6 = 4,2 und ist frei. Bei 2,95 / 1,95 liegt die Ecke bei 3,05 + 2,05 = 5,1 über der Platte.

## 1 · Einbauten in der Abschnittsgrenze zum Dach

Prüfhaus aus [BRA-01](../BRA-01/Brandabschnitte.md) mit 10 × 6 m und zwei Geschossen, darüber ein Flachdach mit 2 % Gefälle. BA 1 ist oben Raum A mit 4 × 6 m, BA 2 oben Raum B mit 6 × 6 m ohne den Schacht von 2 × 2 m. Das Maß bergauf ist im Grundriss durch √1,0004 = 1,00019998 geteilt.

| Einbau | Lage x / y | Rechnung | Fläche m² |
|---|---|---|---:|
| Lichtkuppel 1, 1,20 × 1,20 m | 7,5 / 4,0 über BA 2 | 1,44 / 1,00019998 | 1,439712 |
| Lichtkuppel 2, 1,20 × 1,20 m | 4,0 / 4,5 über der Wand | je Seite 1,439712 / 2 | 0,719856 |
| Lüfter 1, Ø 200 mm | 2,0 / 3,0 über BA 1 | π · 0,01 | 0,031416 |

| Dachfläche | Brutto m² | Einbauten m² | Netto m² |
|---|---:|---:|---:|
| BA 1 gegen außen | 4 · 6 = 24 | 0,719856 + 0,031416 = 0,751272 | 23,248728 |
| BA 2 gegen außen | 6 · 6 − 2 · 2 = 32 | 1,439712 + 0,719856 = 2,159568 | 29,840432 |

Erwartete Meldungen: Lichtkuppel 1 öffnet das Dach über BA 2 auf 1,44 m² und ist nicht belegt. Lichtkuppel 2 liegt über BA 1 und BA 2. Eine Leitung 100 × 100 mm passt durch den Lüfter, eine Leitung 250 × 250 mm nicht (halbe Seite 125 mm, Radius 100 mm).

## 3 · Dach nach dem Wintergarten

Haus aus [BIM-38](../BIM-38/Vorbauten.md) mit 10 × 8 m Außenmaß und 40 cm dicken Wänden. Der Wintergarten mit 4 × 3 m Außenmaß liegt vor der Südwand zwischen x = 3 und 7 m sowie y = 8 und 11 m. Hier entsteht er zuerst, danach folgen Gebäude und Dach.

| Nr. | Größe | Rechnung | Erwartet |
|---|---|---|---:|
| Z1 | Boden- und Dachplatte in den Wandachsen | 9,60 · 7,60 | 72,96 m² |
| Z2 | Dachumriss in der Außenwandflucht | 10,00 · 8,00 | 80,00 m² |
| Z3 | Von Hand gezeichnetes Dach 10 × 11 m über dem Wintergarten | 4,00 · 3,00 | 12,00 m² mit Hinweis |

Mit den Wänden des Wintergartens wäre der Dachumriss 80 + 12 = 92 m² groß gewesen.

Das Glasdach schließt 2,65 m über dem Fußboden an und fällt auf 3 m um 0,45 m. Seine Neigung ist 0,15, die Oberkante liegt an der Hauswand bei 2,65 + 0,10 · √(1 + 0,15²) = 2,751 m. Das Flachdach liegt auf der Dachplatte über 2,80 m Raumhöhe. Ein Überstand von 50 cm hat dort Luft. Einen Meter tiefer liegt seine Unterseite unter 2,75 m und schneidet das Glasdach.

## 4 · Zweites Haus auf dem Grundstück

Garten aus [LAND-09](../LAND-09/Handrechnung.md) auf 24 × 24 = 576 m², vor dem Verschieben der Terrasse. Dazu das Haus aus [BIM-40](../BIM-40/Handrechnung.md) mit 6 × 10 m Außenmaß. Seine Platte liegt in den Wandachsen von 0,15 bis 5,85 m und von 0,15 bis 9,85 m, das sind 5,70 · 9,70 = 55,29 m².

| Lage x / y | Drehung | Platte x | Platte y | Gebäude m² | Staudenbeet m² | Rasen m² | ohne Angabe m² |
|---|---:|---|---|---:|---:|---:|---:|
| 40 / 0 | 0° | außerhalb | außerhalb | 0 | 12 | 96 | 431 |
| 14 / 1 | 0° | 14,15 bis 19,85 | 1,15 bis 10,85 | 55,29 | 12 | 96 | 431 − 55,29 = 375,71 |
| 14 / 12 | 90° | 14,15 bis 23,85 | 6,15 bis 11,85 | 55,29 | 12 | 96 | 375,71 |
| 14 / 8 | 0° | 14,15 bis 19,85 | 8,15 bis 17,85 | 55,29 | 6,7275 | 90,7275 | 386,255 |

In der letzten Zeile ragt die Platte 1,85 m in den Garten, der bei y = 16 m beginnt. Auf das Beet bis x = 17 m entfallen 2,85 · 1,85 = 5,2725 m², auf den Rasen von 17 bis 19,85 m ebenfalls 5,2725 m². Ohne Angabe bleiben 431 − 5,70 · 7,85 = 386,255 m². Die Summe aller Felder ist in jeder Zeile 576 m².

Am zweiten und dritten Haus einer Reihe weist das Programm neue Angaben zu Gelände, Grundstück, Vermessung und Leitungen im Außenbereich ab. Die Meldung endet mit „Zuerst zu Haus 1 wechseln.“

## 5 · Gleicher Name, anderer Wandaufbau

Der Wandtyp „Innenwand 20“ besteht aus 12,5 + 175 + 12,5 = 200 mm. Ein zweiter Aufruf nennt denselben Namen mit 12,5 + 115 + 12,5 = 140 mm. Die zweite Wand erhält den vorhandenen Typ und wird 0,20 m dick. Die Meldung nennt „Kern 175,0 statt 115,0 mm“. Eine Rücknahme bringt die Wand auf 0,12 m zurück. Mit gleichem Aufbau bleibt die Meldung aus.

## 6 · Glasraster im Raumtyp

Büro aus [BIM-39](../BIM-39/Pruefblatt.md), innen 6,00 × 5,00 m, Glastrennwand 3,00 m hoch, Profile 50 mm, Glastür 1,00 × 2,10 m von 1,00 bis 2,00 m. Das Raster beginnt am Wandanfang.

| Raster | links der Tür | über der Tür | rechts der Tür, 4,00 m | Glasfläche |
|---|---|---|---|---:|
| 1,00 m | 0,90 | 1,00 × 0,80 | 0,95 + 0,95 + 0,95 + 0,90 = 3,75 | 2,90 · 4,65 + 0,80 = 14,285 m² |
| 2,00 m | 0,90 | 1,00 × 0,80 | 1,95 + 1,90 = 3,85 | 2,90 · 4,75 + 0,80 = 14,575 m² |

Vom Wandanfang gelesen ergeben sich 0,90 / 1,00 / 0,95 / 0,95 / 0,95 / 0,90 m. Im gespiegelten Raum läuft die Wand anders herum, die Folge lautet 0,90 / 0,95 / 0,95 / 0,95 / 1,00 / 0,90 m bei gleicher Glasfläche.

Ein Raumtyp mit drei Räumen hat 3 Glastrennwände. Wird das Raster in einem Raum auf 2,00 m geändert, weicht nur dieser ab. Nach der Übernahme in den Typ haben alle drei 14,575 m². Eine Rücknahme stellt 14,285 m² in den beiden anderen wieder her. Eine Gruppen- oder Geschosskopie ohne Raumtyp trägt ebenfalls 14,285 m².

## 7 · Schornstein in der Raumfläche

Prüfhaus aus der [Handrechnung Schornstein](../BIM-37/Handrechnung-Schornstein.md): außen 10,00 × 8,00 m, Wände 0,30 m, also innen 9,40 × 7,40 = 69,56 m² je Geschoss. Der Zug steht im Keller und geht durch beide Geschosse, außen 0,44 × 0,44 = 0,1936 m².

| Fall | Keller | Erdgeschoss |
|---|---:|---:|
| ohne Zug, auch nach der Rücknahme | 69,56 m² | 69,56 m² |
| Zug bei x = 6,00 m, y = 2,50 m | 69,3664 m² | 69,3664 m² |
| Mitte auf der Innenkante der Westwand, 0,22 × 0,44 = 0,0968 m² im Raum | 69,4632 m² | 69,4632 m² |
| Fuß 1,80 m über dem Kellerboden, 0,50 m unter der Decke | 69,56 m² | 69,3664 m² |
| Luftraum 2,00 × 2,00 m um den Zug im Erdgeschoss | 69,3664 m² | 69,56 − 4,00 = 65,56 m² |

Beide Geschosse zusammen: 138,7328 m². Keller als Energiezone: 69,3664 · 2,30 = 159,54272 m³.

Die Wohnfläche nach § 3 Abs. 3 Nr. 1 WoFlV zieht Schornsteine erst ab mehr als 1,50 m Höhe und mehr als 0,1 m² Grundfläche ab. Im Haus aus [BIM-34](../BIM-34/Pruefblatt.md) hat „Wohnen West“ 36,036 m²:

| Zug außen | Netto-Raumfläche | Wohnfläche | Konstruktionsfläche im Erdgeschoss |
|---|---:|---:|---:|
| 0,30 × 0,30 = 0,09 m² | 35,946 m² | 36,036 m² | 26,258 + 0,09 = 26,348 m² |
| 0,44 × 0,44 = 0,1936 m² | 35,8424 m² | 35,8424 m² | 26,258 + 0,1936 = 26,4516 m² |

## 8 · Balkone in den Umbauphasen

Prüfhaus aus [BIM-32](../BIM-32/Balkone.md). Im Bestand stehen BK-01 im Erdgeschoss und BK-02 ein Geschoss höher, beide 4,00 × 1,80 = 7,20 m². BK-01 hat 2 % Gefälle über 1,80 m, die Platte ist deshalb im Mittel 0,018 m dünner. Im Umbau wird BK-01 0,25 m dick, BK-02 entfällt und BK-03 mit 3,00 × 1,50 m und 0,20 m Dicke kommt im Erdgeschoss dazu.

| Balkon | Bestand | Rückbau | Neubau |
|---|---:|---:|---:|
| BK-01 | 7,20 · (0,20 − 0,018) = 1,3104 m³ | 1,3104 m³ | 7,20 · (0,25 − 0,018) = 1,6704 m³ |
| BK-02 | 7,20 · 0,20 = 1,44 m³ | 1,44 m³ | – |
| BK-03 | – | – | 4,50 · 0,20 = 0,90 m³ |

Rückbau zusammen 2,7504 m³ Beton auf 14,40 m². Trägt jemand bei BK-02 nur Namen und Belag nach, bleibt er Bestand. Ein Bestand aus einer älteren Datei nennt keine Balkone. Dann entsteht keine Zeile, und beide Geschosse stehen als offen da.

## 9 · Wärmeverluste gehören zur Energie

Zwei Räume mit je 5,00 × 4,00 × 2,50 m aus [LIVE-03](../LIVE-03/Energie-und-Raumluft.md). Die Werte stehen dort im [Prüfblatt](../LIVE-03/Pruefblatt.csv). Geändert hat sich nur, in welchem Fach sie erscheinen.

| Fall | Energie | Raumluft |
|---|---|---|
| ohne Außentemperatur, Räume ohne Namen | 716,5686 / 32 = 22,3928 W/K und 680,4477 / 32 = 21,2640 W/K | offen, „Luftmengen fehlen“ |
| −12 °C, Räume „Wohnen“ und „Bad“ | Bad 883,6564 W, Wohnen 604,8339 W | Zuluft 45 m³/h, Abluft 45 m³/h |
| ohne Außentemperatur, „Wohnen“ und „Bad“ | nur W/K | Zuluft 45 m³/h, Abluft 45 m³/h |

Die Heizlasten der Räume ergeben zusammen mehr als der Wärmeverlust des Gebäudes. Im Raum gelten 0,5 Luftwechsel je Stunde, im Gebäude 0,25: 716,5686 + 680,4477 − 0,25 · 100 · 0,34 · 32 = 1125,0163 W.
