# PLN-19 · Handrechnung zu den Installationsplänen

Stand 29. Dezember 2026. Die Sollwerte stehen vor dem ersten Programmlauf fest und werden nicht an das Programm angepasst. Das Beispiel ist das erfundene Referenzwohnhaus, Erdgeschoss, mit einem eigens gezeichneten Leitungsnetz. Alle Lagen in Metern, x nach Osten, y nach Süden.

## Rohbaukanten

Rohkante = Wandachse ± halbe Wanddicke, abzüglich der Bekleidung auf dieser Seite. Aufbau von außen nach innen in Millimetern.

| Wand | Achse | Aufbau | Fertige Raumseite | Rohkante |
|---|---|---|---|---|
| Nord | y = 0 | 15 / 90 / 240 / 15 | 0,180 | 0,180 − 0,015 = **0,165** |
| Ost | x = 10 | wie Nord | 9,820 | **9,835** |
| Süd | y = 9 | wie Nord | 8,820 | **8,835** |
| West | x = 0 | wie Nord | 0,180 | **0,165** |
| A | y = 3,5 | 15 / 210 / 15 | 3,380 und 3,620 | **3,395** und **3,605** |
| B | y = 5,9 | 10 / 100 / 10 | 5,840 und 5,960 | **5,850** und **5,950** |
| C | x = 6 | 10 / 100 / 10 | 5,940 und 6,060 | **5,950** und **6,050** |
| D | x = 4 | 10 / 100 / 10 | 3,940 und 4,060 | **3,950** und **4,050** |

Eine Kette beginnt und endet an einer Rohkante. Ihre Summe ist deshalb die rohe Raumlänge.

## 1 · Elektro im Raum Südwest

Rohmaß 3,950 − 0,165 = **3,785** auf 8,835 − 5,950 = **2,885**.

| Punkt | x | y | Höhe über OKFF | Stromkreis |
|---|---|---|---|---|
| Schalter, Wand B | 2,70 | 5,96 | 1,05 | E-01, von der Leuchte |
| Steckdose, Wand B | 2,70 | 5,96 | 0,30 | E-02 |
| Abzweigdose, Wand B | 2,80 | 5,96 | 2,40 | keiner, kein Verbraucher |
| Steckdose, Wand D | 3,94 | 7,00 | 0,30 | E-02 |
| Steckdose, Südwand | 3,30 | 8,82 | 0,30 | E-02 |
| Steckdose, Südwand | 0,70 | 8,82 | 0,30 | offen, absichtlich nicht zugeordnet |
| Leuchte, Decke | 2,00 | 7,40 | 2,73 | E-01 |

| Kette | Rechnung | Abschnitte | Summe |
|---|---|---|---|
| Wand B | 2,70 − 0,165 · 2,80 − 2,70 · 3,95 − 2,80 | 2,535 · 0,100 · 1,150 | 3,785 |
| Wand D | 7,00 − 5,95 · 8,835 − 7,00 | 1,050 · 1,835 | 2,885 |
| Südwand | 0,70 − 0,165 · 3,30 − 0,70 · 3,95 − 3,30 | 0,535 · 2,600 · 0,650 | 3,785 |
| Leuchte längs | 2,00 − 0,165 · 3,95 − 2,00 | 1,835 · 1,950 | 3,785 |
| Leuchte quer | 7,40 − 5,95 · 8,835 − 7,40 | 1,450 · 1,435 | 2,885 |

Schalter und Steckdose an Wand B stehen übereinander. Sie bekommen eine gemeinsame Station.

Schaltverbindung: Schalter → Leuchte. Der Weg im Netz läuft nur über diese eine Strecke. Die Steckdosen hängen an der Abzweigdose und werden nicht geschaltet.

Der Verteiler steht im Flur an Wand A bei x = 3,20, 1,40 m über OKFF. Kette der Wand A: 3,20 − 0,165 = 3,035 und 9,835 − 3,20 = 6,635, Summe 9,670 = 9,835 − 0,165.

Stückliste des Blatts: 1 Verteiler, 1 Leuchte, 1 Schalter, 4 Steckdosen, 1 Abzweigdose.

## 2 · Bad im Nordosten mit Gefälleleitung

Rohmaß 9,835 − 6,050 = **3,785** auf 3,395 − 0,165 = **3,230**.

| Punkt | x | y | Achse über OKFF |
|---|---|---|---|
| Fallstrang | 6,25 | 3,25 | −0,140 |
| Zusammenfluss | 7,25 | 3,25 | −0,120 |
| Bogen Dusche | 9,25 | 3,25 | −0,080 |
| Bodenablauf Dusche | 9,25 | 1,25 | −0,040 |
| Bogen Waschtisch | 6,25 | 1,40 | −0,103 |
| Waschtisch, Wand C | 6,06 | 1,40 | 0,550 |
| WC, Wand A | 7,25 | 3,38 | 0,180 |

Gefälle = Höhenunterschied der Achse ÷ waagerechte Länge. Sohle = Achse − halber Innendurchmesser.

| Strecke in Fließrichtung | Länge | Höhenunterschied | Gefälle | DN, innen | Sohle Anfang | Sohle Ende |
|---|---|---|---|---|---|---|
| Zusammenfluss → Fallstrang | 1,00 | 0,020 | **2,0 %** | 100, 100 mm | −0,170 | −0,190 |
| Bogen Dusche → Zusammenfluss | 2,00 | 0,040 | **2,0 %** | 50, 50 mm | −0,105 | −0,145 |
| Dusche → Bogen Dusche | 2,00 | 0,040 | **2,0 %** | 50, 50 mm | −0,065 | −0,105 |
| Bogen Waschtisch → Fallstrang | 1,85 | 0,037 | **2,0 %** | 50, innen offen | offen | offen |

WC und Waschtisch fallen auf ihren letzten Zentimetern steiler als 1:1. Dort steht kein Gefälle in Prozent.

Trinkwasser kalt: Strang bei 6,45 / 3,25, Bögen bei 6,45 / 1,30, 9,65 / 3,25 und 9,65 / 0,80, Abzweig bei 7,05 / 3,25, alle 0,06 m unter OKFF. Entnahme Waschtisch 6,06 / 1,30 auf 0,55 m, WC 7,05 / 3,38 auf 0,90 m, Dusche 9,82 / 0,80 auf 1,10 m.

| Kette | Abschnitte | Summe |
|---|---|---|
| Wand C, y = 1,30 und 1,40 | 1,135 · 0,100 · 1,995 | 3,230 |
| Wand A, x = 7,05 und 7,25 | 1,000 · 0,200 · 2,585 | 3,785 |
| Ostwand, y = 0,80 | 0,635 · 2,595 | 3,230 |
| Leitungen längs, x = 6,25 · 6,45 · 7,05 · 7,25 · 9,25 · 9,65 | 0,200 · 0,200 · 0,600 · 0,200 · 2,000 · 0,400 · 0,185 | 3,785 |
| Leitungen quer, y = 0,80 · 1,25 · 1,30 · 1,40 · 3,25 | 0,635 · 0,450 · 0,050 · 0,100 · 1,850 · 0,145 | 3,230 |

Stückliste Abwasser im Geschoss: 3 Entwässerungsgegenstände. DN 100 waagerecht 1,00 m und WC-Anschluss √(0,13² + 0,30²) = 0,327 m. Trinkwasser: 3 Entnahmestellen.

## 3 · Kanalzug im Raum Nordwest

Rohmaß 5,950 − 0,165 = **5,785** auf 3,395 − 0,165 = **3,230**. Achse aller Kanäle 2,45 m über OKFF.

| Punkt | x | y | Luftmenge |
|---|---|---|---|
| Gerät | 0,80 | 2,60 | |
| Abzweig | 3,00 | 2,60 | |
| Bogen | 5,20 | 2,60 | |
| Auslass 1 | 3,00 | 1,00 | 60 m³/h |
| Auslass 2 | 5,20 | 1,00 | 45 m³/h |

| Strecke | Länge | Maß b × h | Luftmenge | Unterkante über OKFF |
|---|---|---|---|---|
| Gerät → Abzweig | 2,20 | 250 × 150 | 60 + 45 = **105 m³/h** | 2,45 − 0,075 = **2,375** |
| Abzweig → Auslass 1 | 1,60 | 160 × 100 | **60 m³/h** | 2,45 − 0,050 = **2,400** |
| Abzweig → Bogen | 2,20 | 160 × 100 | **45 m³/h** | **2,400** |
| Bogen → Auslass 2 | 1,60 | 160 × 100 | **45 m³/h** | **2,400** |

| Kette | Abschnitte | Summe |
|---|---|---|
| längs, x = 0,80 · 3,00 · 5,20 | 0,635 · 2,200 · 2,200 · 0,750 | 5,785 |
| quer, y = 1,00 · 2,60 | 0,835 · 1,600 · 0,795 | 3,230 |

Stückliste: 250 × 150 mit 2,20 m, 160 × 100 mit 1,60 + 2,20 + 1,60 = 5,40 m, 2 Auslässe mit zusammen 105 m³/h.
