# STR-02 · Handrechnung zu Stabmodell und Lagern

Die Sollwerte stehen fest, bevor das Programm sie gerechnet hat. Weicht das Programm ab, wird zuerst das Programm geprüft.

## Zählung der Bindungen

In der Ebene hat ein Knoten drei Freiheitsgrade: waagrecht, lotrecht und Drehung. Ein Stab bringt drei Bindungen mit, je Gelenk eine weniger.

| Fall | Freie Stäbe × 3 | Bindungen | Ergebnis |
|---|---:|---:|---|
| Zwei Pendelstützen, Träger mit Gelenken an beiden Enden, keine seitliche Halterung | 9 | 4 (zwei Fußgelenke) + 4 (zwei Kopfgelenke) = 8 | beweglich, ein Freiheitsgrad waagrecht |
| wie oben, Decke hält den Kopf waagrecht | 9 | 9 | unbeweglich |
| wie oben, beide Stützenfüße eingespannt | 9 | 6 + 4 = 10 | unbeweglich |
| Träger mit nur einem gelenkigen Auflager | 3 | 2 | beweglich, dreht sich um das Auflager |

Erwartete Meldung zur ersten Zeile: Sie nennt beide Stützen und den Träger, die waagrechte Richtung und was hilft. Schnittgrößen werden in diesem Fall nicht ausgegeben.

## Bildung des Modells

Träger 30/50 auf zwei Stützen 30/30 im Achsabstand 6,00 m, Unterkante Träger auf Oberkante Stütze.

| Größe | Soll |
|---|---|
| Stäbe | 3 (zwei Stützen, ein Träger) |
| Lager am Fuß | 2, in X, Y und Z gehalten |
| Halterung am Kopf durch die Decke | 2, in X und Y gehalten, in Z frei |
| Eigengewicht Träger | 0,30 · 0,50 · 25 = 3,75 kN/m, zusammen 22,5 kN |
| Steht der Träger im Stützenraster 0,30 m neben der Achse | Ende wird auf die Stützenachse gezogen, die Verschiebung steht bei den Annahmen |
| Dritte Stütze in Feldmitte | 5 Stäbe, der Träger läuft über der Mittelstütze durch |
| Träger ohne Stütze und ohne Wand | „ohne Auflager“, keine Schnittgrößen |

## Summe der Lasten

Die Bilanz wird nicht dem Rechenkern entnommen. Sie entsteht aus den Lasten des Modells und den einzeln aufsummierten Auflagerkräften. Erlaubte Abweichung: 0,1 % der größten Last, mindestens 0,01 kN.
