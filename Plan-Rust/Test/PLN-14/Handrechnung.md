# PLN-14 · Handrechnung zu Ausführungsschnitten und Ansichten

Gerechnet am 29. Dezember 2026 vor dem ersten Lauf, nur aus den Eingaben der beiden Referenzgebäude. Alle Höhen in Metern über ±0,00 (Oberkante Fertigfußboden Erdgeschoss). Die Werte stehen maschinenlesbar in [Pruefblatt.csv](Pruefblatt.csv).

## 1. Referenzwohnhaus · Höhen

Eingaben: lichte Höhen ab Fertigfußboden bis Unterkante Rohdecke 2,73 / 2,73 / 2,50. Geschossdecke 0,22 roh und 0,11 Bodenaufbau (15 Belag, 60 Estrich, 35 Trittschalldämmung). Dachplatte 0,20.

| Geschoss | OK Fertigboden | OK Rohdecke | UK Rohdecke darüber |
|---|---:|---:|---:|
| UG | −3,06 | −3,17 | −0,33 |
| EG | ±0,00 | −0,11 | +2,73 |
| OG | +3,06 | +2,95 | +5,56 |

Lichte Rohbauhöhe = lichte Höhe + Bodenaufbau: 2,73 + 0,11 = 2,84 in UG und EG, 2,50 + 0,11 = 2,61 im OG.

**Geschosshöhe = Rohdecke + Aufbau + lichte Höhe + Abhängung**

- UG: 0,22 + 0,11 + 2,73 + 0 = 3,06 = 0 − (−3,06)
- EG: 0,22 + 0,11 + 2,73 + 0 = 3,06 = 3,06 − 0
- OG bis OK Dachplatte: 0,20 + 0 + 2,50 + 0 = 2,70 = 5,76 − 3,06

**Rohbaukette am Rand:** −3,39 (UK Bodenplatte) + 0,22 + 2,84 + 0,22 + 2,84 + 0,22 + 2,61 + 0,20 = 5,76 (OK Dachplatte). Summe 9,15.

**Gründung:** Streifen 0,65 × 0,50 unter der Bodenplatte. UK Bodenplatte UG −3,06 − 0,11 − 0,22 = −3,39, Sohle −3,89. Anbau: Bodenplatte OK −0,11, 0,25 dick, UK −0,36, Sohle −0,86.

**Dach Haupthaus:** Ziegeldach 415 mm, 35°. Senkrechte Dicke 0,415 / cos 35° = 0,415 / 0,81915 = 0,50662. Traufe in der Außenwandflucht 5,76 + 0,50662 = 6,26662, auf Millimeter 6,267. First 6,267 + 4,68 · tan 35° = 6,267 + 4,68 · 0,70021 = 9,54398. Kniestock ab OK Dachplatte bis Unterkante Dachaufbau 6,267 − 0,50662 − 5,76 = 0,0004, also null: Das Dach liegt auf der Dachplatte.

**Dach Anbau:** Blechdach 389 mm, 10°. Traufe 2,73 + 0,389 / cos 10° = 3,125. First 3,125 + 3,97 · tan 10° = 3,825.

## 2. Referenzwohnhaus · Öffnungen

Rohbau Breite × Höhe, Brüstung ab Fertigfußboden. Gleiche Werte in Schnitt, Ansicht, Grundriss und Fensterliste.

| Öffnung | b × h | Brüstung fertig | Brüstung roh | UK Sturz über FFB | bis UK Rohdecke |
|---|---|---:|---:|---:|---:|
| EG Nord x = 1,80 | 1,51 × 1,385 | 0,90 | 1,01 | 2,285 | 0,445 |
| EG Süd x = 2,00 | 1,51 × 1,385 | 0,90 | 1,01 | 2,285 | 0,445 |
| OG Nord x = 1,80 | 1,51 × 1,385 | 0,90 | 1,01 | 2,285 | 0,215 |
| EG West Haustür y = 4,90 | 1,135 × 2,26 | 0,00 | 0,11 | 2,260 | 0,470 |
| Innentür | 0,885 × 2,01 | 0,00 | 0,11 | 2,010 | 0,720 |

Rohbaukette EG Nord: 1,01 + 1,385 + 0,445 = 2,84. OG Nord: 1,01 + 1,385 + 0,215 = 2,61. Haustür: 0,11 + 2,26 + 0,47 = 2,84.
Absolute Höhen EG Nord: Brüstung +0,900, Sturz +2,285. OG Nord: Brüstung 3,06 + 0,90 = +3,960, Sturz 3,06 + 2,285 = +5,345.

## 3. Referenzwohnhaus · Schnitt quer, x = 1,80 von y = −1,50 bis 10,50

Geschnitten: Nordwand, Wand A, Wand B, Südwand. In EG und OG Fenster Nord (1,045 bis 2,555), Tür A bei 1,50 (1,0575 bis 1,9425), Tür B bei 2,00 (1,5575 bis 2,4425), Fenster Süd (1,245 bis 2,755). x = 1,80 liegt in allen vier Öffnungen. Im UG nur die beiden Türen.

Waagerechte Kette: 0,36 + 3,20 + 0,24 + 2,22 + 0,12 + 2,86 + 0,36 = 9,36 = 9,00 + 2 · 0,18.
Räume: 3,50 − 0,18 − 0,12 = 3,20. 5,90 − 3,50 − 0,12 − 0,06 = 2,22. 9,00 − 5,90 − 0,06 − 0,18 = 2,86.

Der First liegt bei y = 4,50, also an Station 6,00.

**Rohbaukette im EG, nur tragender Kern:** Außenwand 15 / 90 / 240 / 15 mm von außen nach innen, Achse in der Wandmitte. Kern Nord von −0,18 + 0,105 = −0,075 bis 0,165. Innenwand A 15 / 210 / 15, Kern 3,395 bis 3,605. Innenwand B 10 / 100 / 10, Kern 5,85 bis 5,95. Kern Süd 8,835 bis 9,075. Kette 0,24 + 3,23 + 0,21 + 2,245 + 0,10 + 2,885 + 0,24 = 9,15.

## 4. Referenzwohnhaus · Schnitt durch die Treppe, y = 4,68 von x = −1,50 bis 15,50

Zwei gleiche Läufe UG → EG und EG → OG: 17 Steigungen, Antritt x = 3,50, Austritt x = 7,82.

- Steigung 3,06 / 17 = 0,180. Auftritt 4,32 / 16 = 0,270. Schrittmaß 2 · 18 + 27 = 63 cm.
- Lauflänge 16 · 0,27 = 4,32.
- Die Deckenöffnung beginnt hinter dem dritten Auftritt. Durchgangshöhe unter der Decke 2,73 − 3 · 0,18 = 2,19.
- Unter dem Lauf des oberen Geschosses bleibt mehr: Neigung tan α = 18 / 27, cos α = 0,83205. Laufplatte 0,18 senkrecht zur Schräge = 0,18 / 0,83205 = 0,21633 lotrecht. 3,06 − 0,18 − 0,21633 = 2,66367. Maßgebend bleibt 2,19.
- Die Haustür West (4,3325 bis 5,4675) liegt im Schnitt, ebenso im OG das Fenster West (4,395 bis 5,405).

## 5. Referenzhotel · Höhen

Lichte Höhen 3,17 im EG und 2,77 in drei Zimmergeschossen.

| Geschoss | OK Fertigboden | OK Rohdecke | UK Rohdecke darüber | lichte Rohbauhöhe |
|---|---:|---:|---:|---:|
| EG | ±0,00 | −0,11 | +3,17 | 3,28 |
| 1. OG | +3,50 | +3,39 | +6,27 | 2,88 |
| 2. OG | +6,60 | +6,49 | +9,37 | 2,88 |
| 3. OG | +9,70 | +9,59 | +12,47 | 2,88 |

Geschosshöhen: 0,22 + 0,11 + 3,17 = 3,50. 0,22 + 0,11 + 2,77 = 3,10. 3. OG bis OK Dachplatte 0,20 + 2,77 = 2,97 = 12,67 − 9,70. UK Bodenplatte −0,33, Sohle der Streifen −0,83.

## 6. Referenzhotel · Schnitt durch Treppe und Fenster, x = 1,90 von y = −1,50 bis 15,50

Westliches Treppenhaus mit U-Podesttreppe: Antritt (0,875 / 4,30), Lauf nach Norden, Breite 1,25, Auge 0,10. Achse des zweiten Laufs x = 0,875 + 1,25 + 0,10 = 2,225, also 1,60 bis 2,85. Die Linie x = 1,90 trifft Podest und zweiten Lauf.

- 20 Steigungen. 18 Auftritte in zwei Läufen zu je 9, dazu das Podest. Auftritt 0,29, Lauflänge 9 · 0,29 = 2,61. Podest von y = 4,30 − 2,61 = 1,69 bis 1,69 − 1,25 = 0,44.
- EG: Steigung 3,50 / 20 = 0,175. Podest 10 · 0,175 = +1,75. Schrittmaß 2 · 17,5 + 29 = 64 cm.
- Obergeschosse: Steigung 3,10 / 20 = 0,155. Podeste 3,50 + 1,55 = +5,05 und 6,60 + 1,55 = +8,15. Schrittmaß 2 · 15,5 + 29 = 60 cm.
- Durchgangshöhe im zweiten Lauf des EG: Über der Stufe n liegt der Lauf des 1. OG. Neigung oben tan α = 15,5 / 29, cos α = 0,88194, Laufplatte lotrecht 0,18 / 0,88194 = 0,20410. An der Vorderkante der Stufe n (n = 11 bis 19): 3,50 + 0,155 n − 0,155 − 0,20410 − 0,175 n = 3,14090 − 0,02 n. Kleinster Wert bei n = 19: 2,7609.
- Im 1. OG sind beide Läufe gleich: 3,10 − 0,155 − 0,20410 = 2,7409.
- Im 2. OG liegt über dem Lauf die Dachplatte: 12,47 − (6,60 + 19 · 0,155) = 12,47 − 9,545 = 2,925.
- Freie Höhe unter dem Podest im EG: 1,75 − 0,18 = 1,57.

Öffnungen in der Linie: Flurtüren Nord EG und OG bei 1,50 (1,0575 bis 1,9425), Flurtür Süd EG 1,50 und OG 2,00 (1,5575 bis 2,4425), Fenster Süd EG 1,01 × 1,385 bei 1,50 (0,995 bis 2,005) und OG 2,51 × 1,385 bei 3,00 (1,745 bis 4,255).

| Fenster Süd | Brüstung roh | Höhe | bis UK Rohdecke | Summe |
|---|---:|---:|---:|---:|
| EG | 1,01 | 1,385 | 0,885 | 3,28 |
| OG | 1,01 | 1,385 | 0,485 | 2,88 |

Absolut: EG Brüstung +0,900 und Sturz +2,285. 1. OG +4,400 und +5,785.

## 7. Zusätze mit eigenen Eingaben

Die Referenzgebäude enthalten weder Gelände noch Abhängung noch Unterzug. Die Prüfung ergänzt sie am Wohnhaus:

- **Gelände:** Ebene durch (−5 / −5 / −0,30), (15 / −5 / −0,30), (15 / 15 / −0,80), (−5 / 15 / −0,80). z(y) = −0,30 − 0,025 · (y + 5). An der Nordwand y = −0,18: −0,4205. An der Südwand y = 9,18: −0,6545.
- **Fallrohr:** Rinne an der Südtraufe des Haupthauses, Fallrohr Ø 100 mm mit freiem unterem Ende auf ±0,00. In der Südansicht endet es unten bei ±0,000 und steht vor der Wand.
- **Abhängung:** Decke DB-02 im Raum Südwest des EG, 200 mm Abhängung und 12,5 mm Platte. Unterkante 2,73 − 0,2125 = +2,5175. Geschosshöhe 0,22 + 0,11 + 2,5175 + 0,2125 = 3,06.
- **Unterzug:** Stahlbeton 30/50 im EG quer zum Schnitt, Oberkante an UK Rohdecke. Unterkante 2,73 − 0,50 = +2,23, lichte Höhe darunter 2,23.

## 8. Kanten, die ein Maß brauchen

Gezählt am Wohnhaus im Schnitt quer (Abschnitt 3), vor dem ersten Lauf. Die Prüfung vor der Ausgabe verlangt für jede dieser Kanten eine Station in einer Maßkette.

- Geschosse: OK Rohdecke, OK Fertigfußboden und UK Rohdecke darüber in UG, EG und OG: 3 · 3 = 9.
- Öffnungen: 2 Türen im UG, je 2 Fenster und 2 Türen in EG und OG, also 10. Unterkante und Oberkante: 10 · 2 = 20.
- Wände: 4 Wände in 3 Geschossen mit je 2 Rohbaukanten: 4 · 3 · 2 = 24.
- Dazu Sohle, Oberkante und seitliche Kanten jedes geschnittenen Fundaments.

In jeder Ansicht sind es die Fertigfußböden der 3 Geschosse und die Oberkante des Gebäudes, also 4.
