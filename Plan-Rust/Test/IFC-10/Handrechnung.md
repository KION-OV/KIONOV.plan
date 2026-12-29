# IFC-10 · Handrechnung zur Prüfdatei

Diese Sollwerte wurden vor dem ersten Programmlauf aus [Fachbauteile-mm.ifc](Fachbauteile-mm.ifc) gerechnet. Die Datei ist von Hand geschrieben und synthetisch. Längen stehen dort in Millimetern, PLAN rechnet in Metern. Plan-Y zeigt nach unten, IFC-Y nach oben. Ohne Gebäudemodell liegt das einzige Geschoss auf ±0 mit 2,50 m lichter Höhe.

## Einlesen

| Bauteil | Rechnung | Sollwert |
|---|---|---|
| Wand, Achse | Körper y von 2000 − 360 = 1640 bis 2000, Mitte 1820. x von 1000 bis 6000 | a (1 / −1,82), b (6 / −1,82), Dicke 0,36, Höhe 2,80 |
| Wand, Außenseite | `AXIS2`, `NEGATIVE`, Versatz 0: Schicht 1 liegt bei y = 2000. Von a nach b gesehen links | Außenputz links von a nach b |
| Wand, Schichten | 10 + 160 + 175 + 15 | 360 mm |
| Fenster | x von 1000 + 1600 ± 600, Brüstung 900, Höhe 1400 | a (2,0 / −1,82), b (3,2 / −1,82), Brüstung 0,90, Höhe 1,40 |
| Wand, Nettofläche | 5,0 · 2,8 − 1,2 · 1,4 = 14,0 − 1,68 | 12,32 m² |
| Wand, Nettovolumen | 12,32 · 0,36 | 4,4352 m³ |
| Stütze 1 | 0,30 · 0,40 · 2,60. Drehung +30° in IFC, also −30° im Plan | Fuß (3 / −5), 330°, 0,312 m³ |
| Stütze 2, HEB 200 | 2 · 200 · 15 + (200 − 2 · 15) · 9 = 6000 + 1530 = 7530 mm² (ohne Ausrundung), · 2,50 m | Fuß (7 / −5), 0,018825 m³ |
| Träger | Achse 2,24 + 0,32 / 2 = Oberkante 2,40, also 2,50 − 2,40 unter der Decke. 0,16 · 0,32 · 4,00 | a (3 / −7), b (7 / −7), Abstand 0,10, 0,2048 m³ |
| Rohr 1 | Ø 28 × 1,5 von (2 / 3 / 0,5) nach (5 / 3 / 0,5) | 3,00 m |
| Rohr 2 | senkrecht von (5 / 3 / 0,5) nach (5 / 3 / 2,0), gemeinsamer Knoten mit Rohr 1 | 1,50 m |
| Rohr 1, Werkstoff | π · (14² − 12,5²) = π · 39,75 = 124,878 mm², · 3000 mm | 0,000374635 m³ |
| Kanal 1 | 0,25 · 0,15 · 2,00, Auslass am Ende (4 / 4 / 2,2) | 0,075 m³ |

## Offen und nicht zu raten

| Bauteil | Grund |
|---|---|
| Stütze 3 | IPE 200 (Höhe 200, Breite 100, Steg 5,6, Flansch 8,5) ist in PLAN nicht hinterlegt, S355 ebenfalls nicht |
| Kanal 2 | „RLT 1“ mit `VENTILATION` sagt nicht, ob Zuluft oder Abluft |
| Pumpe | PLAN führt keine Pumpe als Bauteil |

## Ändern, schreiben, erneut lesen

| Änderung | Rechnung | Sollwert nach dem Rücklesen |
|---|---|---|
| Wand 2,80 → 3,00 m hoch | 5,0 · 3,0 − 1,68 = 13,32 m², · 0,36 | 4,7952 m³ |
| Wand, Kern 175 → 200 mm | Dicke 10 + 160 + 200 + 15 = 385 mm. 13,32 · 0,385 | 5,1282 m³ |
| Stütze 1, Breite 300 → 350 mm | 0,35 · 0,40 · 2,60 | 0,364 m³ |
| Rohr 1, Ø 28 → 35 mm | Wandstärke unbekannt, deshalb Vollkreis. π · 17,5² · 3000 mm = 962,113 mm² · 3000 mm | 0,002886338 m³ |

Die GlobalIds enden in der Datei auf 110 (Wand), 139 (Öffnung), 140 (Fenster), 210, 260 und 280 (Stützen), 310 (Träger), 330 und 360 (Rohre), 380 und 430 (Kanäle), 410 (Auslass) und 450 (Pumpe). Nach jedem Austausch müssen genau diese Kennungen wieder erscheinen.

## Informationsverlust in der Prüfdatei

| Bauteil | Eigenschaft | Soll |
|---|---|---|
| Wand | Maße, Lage, Schichtdicken, vier Baustoffe | übernommen |
| Wand | Name, Beschreibung, Objekttyp „AW 36“, Tag, `SOLIDWALL`, Schichtnamen, `Pset_WallCommon`, Klassifikation 331 | extern |
| Fenster | Öffnungsmaße | übernommen |
| Fenster | Name, Objekttyp, Tag, `SINGLE_PANEL` | Name, Objekttyp und Tag extern. Teilung verloren |
| Stütze 1 | Querschnitt, Drehung, Höhe, Stahlbeton | übernommen |
| Stütze 1 | `Pset_Pruefung` mit 35 mm Betondeckung, Typ „STB 30/40“ | extern, 35 mm bleiben 35 mm |
| Stütze 1 | Mengen 2600 mm und 0,312 m³ | extern, nach einer Maßänderung verloren |
| Stütze 1 | Farbe | verloren |
| Rohr 1 | Verlauf, Außendurchmesser, Anlage Trinkwasser | übernommen |
| Rohr 1 | Kupfer, Isolierung, Anlage „TW kalt“ | extern |
| Rohr 1 | Wandstärke 1,5 mm | extern, nach einer Änderung des Durchmessers verloren |
| Rohr 1 | Anschluss (`IfcDistributionPort`) | verloren |
