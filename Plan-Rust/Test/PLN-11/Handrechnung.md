# PLN-11 · Handrechnung

Stand 29. Dezember 2026. Die Sollwerte wurden vor dem ersten Lauf von Hand gerechnet und werden nicht an das Programm angepasst.

## Beispiel

Synthetisches Beispielhaus mit vier Blättern. Fenster 18 liegt im Erdgeschoss in der Westwand 6.

| Größe | Wert |
|---|---:|
| Wandachse 6 | x = 0,00 m, von y = 8,00 m nach y = 0,00 m |
| Wanddicke | 360 mm, Außenfläche bei x = −0,18 m |
| Aufbau von außen | 10 Putz, 160 Dämmung, 175 Mauerwerk, 15 Putz |
| Fenster 18 | y = 0,55 m bis y = 2,70 m |
| Fuge seitlich | 12 mm |
| Einbautiefe des Rahmens | 155 mm ab Außenfläche |
| Anschlag seitlich, Ausgabe 1 | 28 mm |
| Anschlag seitlich, Ausgabe 2 | 40 mm |

Geändert wird nur die äußere Laibung. Ihre Tiefe ab Rohbaukante ist Fuge plus Anschlag.

- Ausgabe 1: 12 + 28 = 40 mm
- Ausgabe 2: 12 + 40 = 52 mm
- Putz auf der Laibung: der kleinste Wert aus 10 mm, 46 % der Tiefe und 9 mm. 46 % von 40 mm sind 18,4 mm. Es bleiben in beiden Fällen 9 mm.

Die Markierung ist das umschließende Rechteck aller sichtbar geänderten Linien mit 2 mm Rand auf dem Papier.

## Laibungsdetail 1:5

Bezugspunkt ist die Rohbaukante an der Außenfläche. Auf dem Papier läuft die Öffnung nach rechts und die Wandtiefe nach unten.

| Rand | Rechnung im Modell | Papier 1:5 | Mit 2 mm Rand |
|---|---|---:|---:|
| Links | Beginn der Dämmschleifen: 0,026 × (40 − 9) = 0,806 mm | 0,16 mm | −1,84 mm |
| Rechts | Neue Laibung: 52 mm | 10,40 mm | 12,40 mm |
| Oben | Außenfläche: 0 mm | 0,00 mm | −2,00 mm |
| Unten | Vorderkante Rahmen: 155 mm | 31,00 mm | 33,00 mm |

Größe der Markierung: 14,24 × 35,00 mm.

### Lage auf Blatt A-02

Die Ansicht steht bei x = 334 mm und y = 167 mm. Die Zeichnung beginnt 3 mm rechts und 11 mm unter diesem Punkt, also bei 337 / 178 mm.

Abstand von der linken Kante der Zeichnung bis zur Rohbaukante:

| Teil | Rechnung | mm |
|---|---|---:|
| Gezeigte Wand | 200 / 5 | 40,000 |
| Maßkette | 5 mm Abstand | 5,000 |
| Halbes Feld der dreistelligen Maßzahl | (0,62 × 3 + 0,6) × 2,2 / 2 | 2,706 |
| Textspalte | 38 mm | 38,000 |
| Summe | | 85,706 |

Abstand von der oberen Kante der Zeichnung bis zur Außenfläche: Maßstrich 0,70 mm, Zeile „AUSSEN“ 3,00 mm darüber, halbe Zeilenhöhe 0,65 × 2,2 = 1,43 mm. Summe 5,13 mm.

Die Rohbaukante liegt damit bei 337 + 85,706 = 422,71 mm und 178 + 5,13 = 183,13 mm.

| Blatt | x von | x bis | y von | y bis |
|---|---:|---:|---:|---:|
| A-02, Ansicht bei 334 / 167 | 420,87 | 435,11 | 181,13 | 216,13 |
| D-01, Ansicht bei 211 / 30 | 297,87 | 312,11 | 44,13 | 79,13 |

Dazu kommen vier geänderte Angaben als einfache Rahmen: der Text am Bezugspunkt „Anschlag seitlich“, in der Maßtafel „Laibung außen“ und „Anschlag seitlich“, darunter die Zahl der offenen Angaben. Mit der Quelle ist eine Angabe weniger offen. Berühren sich zwei Rahmen, fasst das Programm sie zu einem zusammen. Gezählt werden deshalb die Texte, nicht die Rahmen.

## Grundriss 1:50

Bezugspunkt ist der Modellnullpunkt, 1 m sind 20 mm auf dem Papier.

Je Fensterseite bleibt die Dämmung von 0 bis 31 mm unverändert. Alles zwischen der alten Putzinnenkante bei 40 − 9 = 31 mm und der neuen Laibung bei 52 mm ändert sich. Das sind 21 mm oder 0,42 mm auf dem Papier. Die Tiefe reicht von der Außenfläche bis 155 − 3 = 152 mm, 3 mm bleiben für das Dichtband frei. Das sind 3,04 mm auf dem Papier.

| Seite | y im Modell | y Papier | y mit Rand | x Papier | x mit Rand |
|---|---|---:|---:|---:|---:|
| Oben, y = 0,55 m | 0,581 bis 0,602 m | 11,62 bis 12,04 | 9,62 bis 14,04 | −3,60 bis −0,56 | −5,60 bis 1,44 |
| Unten, y = 2,70 m | 2,648 bis 2,669 m | 52,96 bis 53,38 | 50,96 bis 55,38 | −3,60 bis −0,56 | −5,60 bis 1,44 |

Größe je Markierung: 7,04 × 4,42 mm. Der Abstand der beiden Markierungen beträgt 36,92 mm, sie bleiben getrennt.

## Erwartung je Blatt

| Blatt | Inhalt | Index | Markierung |
|---|---|---|---|
| A-01 | Grundriss EG, Schnitt, Südansicht | A → B | zwei Wolken im Grundriss, Schnitt und Ansicht ohne |
| A-02 | Grundriss OG, Westansicht, Laibung | A → B | eine Wolke und vier Angaben an der Laibung |
| D-01 | Sohlbank, Laibung, Sturz, Schnitt, Westansicht | A → B | eine Wolke und vier Angaben an der Laibung |
| D-02 | Sockel, Deckenrand | A bleibt | keine |

Schnitt und Ansichten lesen den seitlichen Anschlag nicht. Der Schnitt zeigt Sohlbank und Sturz, die Ansichten zeigen die Rohbauöffnung.

## Verschieben ohne Modelländerung

Die Ansicht „Laibung“ rückt auf A-02 um 6 mm nach rechts, das Blatt erhält einen anderen Namen und eine Raumbeschriftung im Erdgeschoss liegt 0,8 m neben ihrem Platz. Erwartet werden null Markierungen und auf allen vier Blättern weiter Index A.

Wird danach die Laibung geändert, liegt die Wolke auf A-02 genau 6 mm weiter rechts: 426,87 bis 441,11 mm.
