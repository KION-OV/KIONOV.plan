# BIM-36 · Shedverglasung in der Raumhülle

## Handrechnung

Festgelegt vor dem ersten Vergleich mit dem Programm. Haus mit 10 × 8 m Außenmaß und 36 cm Außenwand, Sheddach ohne Überstand mit 4 Sheds, Neigung 2 : 5, Dachdicke 415 mm. Alle Maße und Kennwerte sind frei gewählte Prüfwerte. X zeigt im Plan nach rechts, Y nach unten.

### Glasflächen

| Größe | Rechnung | Ergebnis |
|---|---|---|
| Lotrechte Dachdicke | 0,415 · √1,16 | 0,446969 m |
| Lichte Höhe | 2,50 · 0,4 − 0,446969 | 0,553031 m |
| Eine Glasfläche | 8 · 0,553031 | 4,424251 m² |
| Drei Glasflächen bei x = 2,50, 5,00 und 7,50 m | 3 · 4,424251 | **13,272752 m²** |
| Richtung | Glas zeigt im Plan nach links | 270° ab Planoben |
| Mit Nord 30° rechts von Planoben | 270° − 30° | 240° ab Nord |

### Anteile je Raum

Die Glasflächen laufen von Außenkante zu Außenkante. Zwischen zwei Räumen liegt die Grenze in der Achse der Innenwand. Der Streifen über der Außenwand zählt zum Raum dahinter.

| Fall | Raum | Rechnung | Ergebnis |
|---|---|---|---|
| Innenwand bei y = 3 m | oben | 3/8 von jeder Fläche | 3 · 1,659094 = 4,977282 m² |
| | unten | 5/8 von jeder Fläche | 3 · 2,765157 = 8,295470 m² |
| | zusammen | | 13,272752 m² |
| Innenwand bei x = 4 m | links | Fläche bei x = 2,50 m | 4,424251 m² |
| | rechts | Flächen bei x = 5,00 und 7,50 m | 8,848501 m² |

### Zahl und Richtung ändern

Innenwand bei y = 3 m.

| Änderung | Rechnung | Ergebnis |
|---|---|---|
| Glas nach oben, 4 Sheds je 2,00 m | 2,00 · 0,4 − 0,446969 = 0,353031 m, Länge 10 m | 3,530313 m² je Fläche, 0° ab Planoben |
| Fläche bei y = 2 m | Raum oben | 3,530313 m² |
| Flächen bei y = 4 und 6 m | Raum unten | 7,060626 m² |
| Danach 2 Sheds je 4,00 m | 4,00 · 0,4 − 0,446969 = 1,153031 m, Länge 10 m | 11,530313 m² bei y = 4 m, Raum unten |

### Wärmestrom

U-Wert 1,30 W/(m²K), innen 20 °C, außen −10 °C.

| Raum | Rechnung | Ergebnis |
|---|---|---|
| oben | 4,977282 · 1,3 · 30 | 194,114 W |
| unten | 8,295470 · 1,3 · 30 | 323,523 W |
| zusammen | 13,272752 · 1,3 · 30 | 517,637 W |
