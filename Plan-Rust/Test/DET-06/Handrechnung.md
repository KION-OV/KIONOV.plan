# DET-06 · Handrechnung

Vor dem Code gerechnet, am 29. Dezember 2026. Alle Angaben sind synthetisch. Maße in Millimetern, Tiefen ab der fertigen Außenfläche nach innen.

## Wand und Fenster

| Schicht | Dicke | von | bis |
|---|---:|---:|---:|
| Außenputz | 10 | 0 | 10 |
| Mineralwolle | 160 | 10 | 170 |
| Mauerwerk | 175 | 170 | 345 |
| Innenputz | 15 | 345 | 360 |

Fenster F-10, Rohbauöffnung 1200 × 1300. Rahmentiefe 82.

Die Bänder sind je 100 breit. Innen sind 30 auf dem Rahmen und 50 auf dem Bauteil nötig, außen 30 und 40.

## Bestand und Vorschlag

| Größe | Rechenweg | Bestand | Vorschlag |
|---|---|---:|---:|
| Einrückung | Eingabe | 155 | 145 |
| Fuge | Eingabe | 12 | 15 |
| Anschlag der äußeren Laibung | Eingabe | 28 | 35 |
| Rahmen von | Einrückung | 155 | 145 |
| Rahmen bis | Einrückung + 82 | 237 | 227 |
| Rahmen in der Dämmschicht | 170 − Einrückung | 15 | 25 |
| Rahmen im Mauerwerk | Rahmenende − 170 | 67 | 57 |
| Dämmung auf dem Rahmen | Anschlag − 10 Putz | 18 | 25 |
| Freie Laibung hinter dem Rahmen | 345 − Rahmenende | 108 | 118 |
| Bandbedarf innen | 30 + Fuge + 50 | 92 | 95 |
| Bandbedarf außen | 30 + Fuge + 40 | 82 | 85 |
| Stockbreite | 1200 − 2 × Fuge | 1176 | 1170 |
| Stockhöhe | 1300 − 2 × Fuge | 1276 | 1270 |
| Sichtbare Stockbreite außen | Stockbreite − 2 × Anschlag | 1120 | 1100 |

Kontrolle der Rahmentiefe: 15 + 67 = 82 und 25 + 57 = 82.

Ein 92 mm breites Band reicht innen im Bestand genau. Nach der Übernahme der Lage fehlen 95 − 92 = 3 mm.

## Abnahmefall

Dämmanschluss zurückgewiesen, Lage übernommen:

| Größe | Rechenweg | Soll |
|---|---|---:|
| Rahmen | 145 bis 145 + 82 | 145 bis 227 |
| Fuge | aus dem Vorschlag | 15 |
| Anschlag | bleibt wie im Bestand | 28 |
| Dämmung auf dem Rahmen | 28 − 10 | 18 |
| Rahmen in der Dämmschicht | 170 − 145 | 25 |
| Stockbreite | 1200 − 2 × 15 | 1170 |
| Sichtbare Stockbreite außen | 1170 − 2 × 28 | 1114 |

Ein Rücknahmeschritt stellt den Bestand vollständig wieder her: Rahmen 155 bis 237, Fuge 12, Anschlag 28, sichtbare Breite 1120.

## Serie mit abweichender Wand

Im Beispielhaus mit zwölf Fenstern behalten F-20 und F-60 ihre Rahmenlage, weil ihre Wand anders aufgebaut ist. Wird nur die Lage übernommen, gilt:

| Fenster | Einrückung | Fuge | Überdämmung | Überstand |
|---|---:|---:|---:|---:|
| zehn Fenster wie die Vorlage | 145 | 15 | wie im Bestand | wie im Bestand |
| F-20 | 115 | 15 | wie im Bestand | wie im Bestand |
| F-60 | 135 | 15 | wie im Bestand | wie im Bestand |

## Versetzter Text im Detail

Maßstab 1:5. Ein Punkt 100 mm rechts vom Ursprung des Details liegt auf dem Blatt 100 / 5 = 20 mm rechts davon. Wird ein Text um 100 mm nach links und 50 mm nach oben gesetzt, wandert er auf dem Blatt um 20 mm und 10 mm.
