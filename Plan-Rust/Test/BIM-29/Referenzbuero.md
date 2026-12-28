# BIM-29 · Referenzbürogebäude

Ein erfundenes Bürogebäude, das vom leeren Blatt bis zu den Plänen entsteht.
Es gibt kein reales Vorbild. Alle Maße, Produkte und Angaben sind synthetisch.

**Stand:** Entwurf und Prüfblatt. Das Modell ist nicht übersetzt und nicht
getestet. Die Sollmaße in [Pruefblatt.csv](Pruefblatt.csv) sind von Hand
gerechnet, bevor das Modell zum ersten Mal läuft. Ein Wert aus dem Programm wird
nie zum Sollwert.

Das Modell prüft Geometrie und Abläufe. Es ist kein Nachweis für Tragwerk,
Brandschutz, Rettungswege, Barrierefreiheit, Wärme oder Entwässerung und ersetzt
keine fachliche Abnahme.

## Bezug

- x läuft nach Osten, y nach Süden wie auf dem Bildschirm. Maße in Metern.
- Wandmaße gelten zwischen den **Wandachsen**. Das Außenmaß ist die Achse plus
  die halbe Wanddicke auf jeder Seite.
- Die Geschossplatte liegt auf den **Wandachsen** und nicht auf dem Außenmaß.
- Raumflächen sind lichte Flächen zwischen den Wänden. Freistehende Stützen und
  der Aufzugsschacht sind darin nicht abgezogen.
- Ändert sich die Wanddicke in einer Flucht, liegt der Sprung auf dem Achspunkt.

## Gebäude

| Maß | Wert |
|---|---|
| Achsmaß | 36,00 × 18,00 |
| Außenmaß | 36,40 × 18,40 |
| Geschosse | Erdgeschoss und drei Obergeschosse |
| Lichte Höhe | 3,09 |
| Geschossdecke | 0,30 Flachdecke und 0,11 Fußbodenaufbau |
| Geschosshöhe | 3,50 |
| Dachplatte | 0,30 |
| Oberkante Dachplatte | 13,89 |

### Wandaufbauten

| Typ | Schichten von außen nach innen in mm | Dicke |
|---|---|---|
| Außenwand Stahlbeton 40 | 20 Putz, 160 Dämmung, 200 Stahlbeton, 20 Putz | 0,40 |
| Kernwand Stahlbeton 24 | 10, 220 Stahlbeton, 10 | 0,24 |
| Innenwand leicht 12 | 10, 100, 10 | 0,12 |

### Tragstruktur als Geometrie

Außenwände und Kernwände tragen die Decken gemeinsam mit einem Stützenraster.
Je Geschoss stehen vier Stützen 30 × 30 cm bei x 24 und 30 sowie y 7,50 und
12,50. Der Abstand beträgt 6,00 × 5,00. Westlich davon übernehmen Kern und
Außenwände. Es gibt keine Träger. Dicken und Querschnitte sind angenommen und
nicht bemessen.

## Kern und Erschließung

Der Kern liegt zwischen x 6 und 18 sowie y 7 und 12,50. Die Wände auf x 6, 9,
12 und 18 sowie auf y 7 und 12,50 sind Kernwände. Das zweite Treppenhaus schließt bei
x 33 bis 36 mit derselben Tiefe an die Ostwand an.

| Raum | Achsen x | Achsen y |
|---|---|---|
| Treppenhaus 1 | 6 bis 9 | 7 bis 12,50 |
| Aufzugsvorraum mit Aufzug | 9 bis 12 | 7 bis 12,50 |
| WC Damen | 12 bis 15 | 7 bis 10 |
| WC Herren | 15 bis 18 | 7 bis 10 |
| Installationsschacht | 12 bis 13 | 10 bis 12,50 |
| Putzmittel | 13 bis 15 | 10 bis 12,50 |
| Teeküche | 15 bis 18 | 10 bis 12,50 |
| Treppenhaus 2 | 33 bis 36 | 7 bis 12,50 |

Innerhalb des Kerns sind die Wände x 13, x 15 und y 10 leicht.

**Treppen.** Je Treppenhaus drei Läufe übereinander, zusammen sechs Treppen.
U-Form mit Podest, 20 Steigungen zu 17,5 cm, zweimal neun Auftritte zu 28 cm.
Laufbreite 1,20, Auge 0,10. Der Antritt liegt bei y 8,58, die Außenkante des
Podests bei y 12,30. Die Laufachsen liegen bei x 6,85 und 8,15 sowie bei
x 33,81 und 35,11. Der Rand der Deckenöffnung beträgt 5 cm, am Austritt null.
Das Geländer steht am Auge, 1,00 über den Stufenvorderkanten.

**Aufzug.** Eigener Schacht aus 20 cm dicken Wänden im Aufzugsvorraum, lichte
Kontur x 9,32 bis 11,68 und y 10,32 bis 12,18. Die Tür zeigt nach Norden. Vier
Halte. Kabine 1,10 × 1,40, Tür 0,90 × 2,10. Grube 0,30 und Schachtkopf 3,00
sind eine angenommene reduzierte Ausführung. Die Grube endet in der
Bodenplatte, darunter bleiben 11 cm stehen.

**Installationsschacht.** Die Kontur ist der lichte Raum, x 12,12 bis 12,94 und
y 10,06 bis 12,38. Er führt vom Erdgeschoss bis zum dritten Obergeschoss.

## Grundrisse

Der Flur liegt zwischen y 5 und y 7 und reicht über die ganze Länge.

**Erdgeschoss.** Nördlich des Flurs sechs Räume mit 6,00 Achsbreite: Technik,
Lager, Besprechung 1 bis 3 und Poststelle. Südlich das Foyer mit Haupteingang
und östlich der Wand x 21 ein Konferenzbereich.

**Obergeschosse.** Nördlich zehn Zellenbüros mit 3,00 Achsbreite und ein
Besprechungsraum zwischen x 18 und 24. Südlich ein Großraumbüro, das den Kern im
Westen, Süden und Osten umgibt.

### Fassade

| Seite | Öffnungen je Geschoss | Mitten |
|---|---|---|
| Nord | 12 Fenster 1,51 × 1,385 | x 1,50 bis 34,50 alle 3,00 |
| Süd | 12 Fenster 2,51 × 1,385 | x 1,50 bis 34,50 alle 3,00 |
| West | 5 Fenster 1,51 × 1,385 | y 3 bis 15 alle 3,00 |
| Ost | 3 Fenster 1,51 × 1,385 | y 3, 6 und 15 |

Im Erdgeschoss tritt bei x 13,50 der Haupteingang 1,76 × 2,135 an die Stelle des
Südfensters. Treppenhaus 2 hat dort bei y 7,85 einen Ausgang 1,135 × 2,26.

### Innentüren

- Flurwand Nord, alle Geschosse: x 4,50 bis 34,50 alle 6,00. In den
  Obergeschossen zusätzlich x 1,50, 7,50, 13,50, 25,50 und 31,50.
- Kernwand y 7: x 7,50, 10,50, 13,50, 16,50 und 34,50.
- Kernwand y 12,50: x 14,00 zum Putzmittelraum und x 16,50 zur Teeküche.
- Zweiflügelig 1,76 × 2,135 in der Flurwand Süd: x 3,00 und 25,50.

Alle übrigen Innentüren sind 0,885 × 2,01.

## Gründung

Streifenfundamente 0,65 × 0,50 unter Außenwänden, Außenseiten des Kerns und
Treppenhaus 2. Vier Einzelfundamente 1,80 × 1,80 × 0,50 unter den Stützen. Alle
schließen an die Unterseite der Bodenplatte bei −0,41 an, die Sohle liegt bei
−0,91.

## Dach

Flachdach in der Außenwandflucht mit 40 cm breiter Attika, 60 cm über der
höchsten Dachhaut.

- Gefälledämmung mit 2 % und mindestens 120 mm. Abläufe bei (5,30; 9,00) und
  (30,70; 9,00).
- Notabläufe je einen Meter südlich davon, 30 mm über der Abdichtung.
- Lüfter mit 40 cm Durchmesser über dem Installationsschacht bei (12,53; 10,70).
- Dachausstieg 1,00 × 1,20 über dem Antrittspodest von Treppenhaus 2 bei
  (34,46; 7,90).
- Photovoltaik in Ost-West-Aufstellung mit 10° Neigung. Erfundenes Modul
  1,00 × 1,70 mit 400 W, 2,50 Abstand zur Attika, 0,30 zu Hindernissen,
  0,80 Gasse.

### Belegung von Hand

Zwischen den Attiken liegen 35,60 × 17,60, nach dem Randabstand 30,60 × 12,60.
Quer zu den Reihen passen 1 + ⌊(30,60 − 2,0196) / 2,8196⌋ = 11 Doppelreihen,
entlang der Reihen 1 + ⌊(12,60 − 1,70) / 1,72⌋ = 7 Module. Das sind
11 · 2 · 7 = 154 Module. Mittig ausgerichtet beginnt die erste Doppelreihe bei
x 2,892. Beide Abläufe und Notabläufe liegen dann in einer Gasse mit mindestens
0,388 Abstand. Der Lüfter liegt in der vierten Doppelreihe und im fünften Modul
und nimmt dort beide Seiten weg. Bei jeder anderen Ausrichtung nimmt er
mindestens ebenso viel weg. Es bleiben 152 Module.

### Gefälledämmung von Hand

Jeder Ablauf entwässert eine Hälfte mit 17,80 × 17,60. Vom Ablauf bis zum Rand
sind es 5,10, bis zur Mitte 12,70 und nach Norden und Süden je 8,80. Die Dicke
wächst mit dem größeren der beiden Abstände in x und y. Für ein Viertel mit den
Seiten a ≥ b ist das Integral dieses Abstands 2/3 · b³ + b · (a² − b²) / 2.

- a 8,80 und b 5,10: 88,434 + 131,1465 = 219,5805
- a 12,70 und b 8,80: 454,3147 + 368,94 = 823,2547

Zusammen 4 · (219,5805 + 823,2547) = 4171,3407. Mit 2 % sind das 83,4268 m³.
Dazu kommen 0,12 · 626,56 = 75,1872 m³.

## Pläne

Planpaket mit einem Grundriss je Geschoss auf A2 im Maßstab 1:100, dazu
Raumliste, Mengen, Öffnungsliste, Gründungsplan und IFC aus demselben Modell.

## Ablauf

Wände eines Geschosses, gleiche Öffnungen, Raumnamen und Gründungsstreifen
laufen jeweils gesammelt. Zuerst entsteht nur, was alle Geschosse gemeinsam
haben. Danach folgen das erste Obergeschoss, dessen Kopien und zuletzt der
Ausbau im Erdgeschoss. So bleibt der Verlauf unter 100 Schritten, und Strg+Z
führt bis zum leeren Blatt.

## Offene Punkte

1. **Tragwerk:** Bemessung und Nachweise fehlen. Decken, Stützen, Wände,
   Unterzüge und Fundamente gehören in den Arbeitsbereich Tragwerk.
2. **Einzelfundamente:** Der Gründungsplan bietet sie nur im Fenster an. Das
   Modell nutzt die Übernahme aus dem Tragwerk. Ein eigener Auftrag wie bei den
   Streifen fehlt.
3. **Planbuch:** Frei zusammengestellte Blätter mit Schnitt und Ansichten lassen
   sich nur im Fenster anlegen. Deshalb endet das Gebäude beim Planpaket.
4. **Dachgeräte:** Für ein Lüftungsgerät mit Aufstellfläche gibt es keine
   Fachoperation. Als Technik stehen Photovoltaik und Lüfter auf dem Dach.
5. **Dachplatte:** Dachausstieg und Lüfter öffnen seit dem 28. Dezember 2026
   auch die Dachplatte, siehe [BIM-24](../BIM-24/Dacheinbau.md).
6. **Aufzug:** Reduzierte Grube und Schachtkopf brauchen Angaben des Herstellers.
7. **Entwässerung:** Regenspende, Abflussleistung, Leitungen und Fallrohre sind
   nicht angegeben.
8. **Absturzsicherung:** Anschlagpunkte und Wartungswege sind nicht geplant.
9. **Rettungswege und Brandschutz:** Lage und Breite sind nicht geprüft.
   Treppenhaus 1 hat keinen eigenen Ausgang ins Freie.
