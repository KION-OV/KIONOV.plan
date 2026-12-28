# BIM-36 · Sparrenlage mit Auswechslungen und Tragangaben

## Plan

### Umfang

- Sparren, die eine Gaube, ein Dachfenster oder eine andere Dachöffnung kreuzen, enden davor und dahinter an einem Wechsel. Liegt die Öffnung zwischen zwei Sparren, bleibt die Lage unverändert.
- Jeder Sparren, Schifter, Grat- und Kehlsparren und jeder Wechsel steht einzeln in den Tragangaben, mit dauerhafter Kennung, Lage, Länge, Neigung und Einzugsbreite.
- Grundriss, Mengen, Bericht am Dach, Fachauftrag des KI-Agenten und Tragangaben lesen dieselbe Lage.

Nicht enthalten: Querschnitt, Nachweis, Verbindungsmittel, Pfetten und ein vorgeschlagener Achsabstand.

### Abnahme

1. Mansarddach und Satteldach treffen die Handrechnung, ohne und mit Öffnung.
2. Öffnung versetzen, zurücknehmen und das Projekt erneut öffnen: Die Lage folgt, die Kennungen unveränderter Sparren bleiben.
3. Eine Öffnung zwischen zwei Sparren ändert nichts.
4. Eine Tragangabe an einem Sparren bleibt bei diesem Sparren.

## Handrechnung

Festgelegt vor dem ersten Vergleich mit dem Programm. Grundriss 10 × 8 m ohne Dachüberstand. Längen sind wahre Längen an der Dachhaut, „waagerecht“ ist im Grundriss gemessen. Die Maße sind frei gewählte Prüfwerte. [Sparrenlage.py](Sparrenlage.py) tastet dieselben Achsen ohne PLAN in Schritten von 0,1 mm ab.

### Mansarddach mit Giebeln, höchstens 0,70 m

Unten 2 : 1, Knick 2 m über der Traufe, oben 2 : 3. 10 m / 0,70 m ergibt 15 Felder zu 0,6667 m und 16 Achsen. Die Schleppgaube ist 1,60 m breit und 1,00 m hoch, beginnt 0,20 m hinter der Traufe und hat 1 : 4 Neigung. Sie endet 0,20 + 1 / (2 − 0,25) = 0,7714 m hinter der Traufe.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| **Ohne Öffnung** | | |
| Sparren | 16 Achsen · 2 Seiten · 2 Stufen | 64 Stück |
| Länge | 32 · √5 + 32 · √13 | 186,932 m |
| Einzugsbreite innen und am Giebel | 0,6667 und 0,6667 / 2 | 0,667 m und 0,333 m |
| **Gaube mit der Mitte bei 5,00 m** | reicht von 4,20 bis 5,80 m | |
| Gekreuzte Achsen | 4,667 und 5,333 m | 2 |
| Stücke unter und über der Gaube | 0,20 · √5 und (1 − 0,7714) · √5 | 0,447 m und 0,511 m |
| Sparren | 64 − 2 + 4 | 66 Stück |
| Länge | 186,932 − 2 · 0,5714 · √5 | 184,376 m |
| Wechsel | 2 · (6,00 − 4,00) | 2 Stück, 4,000 m |
| Einzugsbreite der Wechsel, unten und oben | 0,20 / 2 und 0,2286 / 2 | 0,100 m und 0,114 m |
| **Gaube nach 4,00 m versetzt** | reicht von 3,20 bis 4,80 m | |
| Gekreuzte Achsen | 3,333, 4,000 und 4,667 m | 3 |
| Sparren | 64 − 3 + 6 | 67 Stück |
| Länge | 186,932 − 3 · 0,5714 · √5 | 183,099 m |
| Wechsel | 2 · (5,333 − 2,667) | 2 Stück, 5,333 m |

### Satteldach mit Dachfenster 780 × 1400 mm, höchstens 1,00 m

Neigung 3 : 4, der Kosinus ist 0,8. Das Fenster ist im Grundriss 0,78 × 1,12 m groß, seine Mitte liegt 2,00 m hinter der Traufe. Es reicht dort von 1,44 bis 2,56 m.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| **Ohne Öffnung** | 11 Achsen · 2 Seiten, je 4 / 0,8 = 5,00 m | 22 Stück, 110,000 m |
| **Fenster mit der Mitte auf der Achse bei 5,00 m** | | |
| Stücke darunter und darüber | 1,44 / 0,8 und (4 − 2,56) / 0,8 | je 1,800 m |
| Sparren | 22 − 1 + 2 und 110 − 1,40 | 23 Stück, 108,600 m |
| Wechsel | 2 · (6 − 4) | 2 Stück, 4,000 m |
| Einzugsbreite der Wechsel | 1,44 / 2 | je 0,720 m |
| **Fenster nach 5,50 m versetzt** | 5,11 bis 5,89 m, zwischen zwei Achsen | 22 Stück, 110,000 m, kein Wechsel |
| **Zwei Fenster bei 4,00 und 5,00 m** | kein durchlaufender Sparren dazwischen | |
| Sparren | 22 − 2 + 4 und 110 − 2 · 1,40 | 24 Stück, 107,200 m |
| Gemeinsame Wechsel | 2 · (6 − 3) | 2 Stück, 6,000 m |
| **Zwei Fenster bei 3,00 und 5,00 m** | Sparren bei 4,00 m läuft durch | |
| Sparren | 22 − 2 + 4 und 110 − 2 · 1,40 | 24 Stück, 107,200 m |
| Wechsel | 4 · 2,00 | 4 Stück, 8,000 m |

### Zeltdach mit Dachfenster am Grat, höchstens 1,00 m

Neigung 3 : 4 an den langen Seiten, Spitze 3,00 m über der Traufe. Die Fenstermitte liegt 3,00 m neben der Ecke und 1,40 m hinter der Traufe. Es reicht dort von 0,84 bis 1,96 m.

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Schifter und Gratsparren ohne Öffnung | aus [Dachformen.md](Dachformen.md) | 32 und 4 Stück |
| Achse bei 3,00 m, waagerecht | 3 · 4 / 5 | 2,40 m |
| Stücke unter und über dem Fenster | 0,84 / 0,8 und (2,40 − 1,96) / 0,8 | 1,050 m und 0,550 m |
| Unterer Wechsel | von Achse 2,00 bis 4,00 m | 2,000 m |
| Oberer Wechsel | vom Grat bei 1,96 · 5 / 4 = 2,45 m bis 4,00 m | 1,550 m |
| Gratsparren | √(5² + 4² + 3²) und arctan(3 / √41) | 7,071 m und 25,10° |
| Mittlere Einzugsbreite am Grat | halbe Grundfläche je Grat 80 / 8 = 10 m², geteilt durch √41 | 1,562 m |
