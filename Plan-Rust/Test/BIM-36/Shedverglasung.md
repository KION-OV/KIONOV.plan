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

## Umsetzung

### Zuordnung

- Jede Glasfläche steht in der Raumhülle als Bauteil der Art „Fenster“ gegen Außenluft, mit Kennung, Fläche, Neigung 90° und Richtung ab Planoben. Die Richtung ab Nord kommt dazu, sobald in der Analyse eine belegte Nordrichtung steht. Ohne sie bleibt sie offen.
- Über mehreren Räumen teilt PLAN die Fläche nach der Länge in den Raumachsen. Ein Raum reicht höchstens 0,60 m über seine Wandachse hinaus und nie weiter als bis zur Mitte zum nächsten Raum. Liegt Glas über keinem Raum, nennt ein Hinweis die Fläche.
- Zuständig sind die Räume im Bezugsgeschoss des Dachs.
- Ändern sich Zahl, Richtung oder Neigung der Sheds, liest die Raumhülle die Flächen neu.

### Angaben zur Verglasung

| Angabe | Grenzen | Ohne Eingabe |
|---|---|---|
| Aufbau | bis 80 Zeichen | offen |
| U-Wert | 0,1 bis 10 W/(m²K) | offen, die Heizlast fragt danach |
| g-Wert | 0 bis 1 | offen, der Hinweis am Raum nennt es |
| Quelle und Stand | Pflicht, gelten gemeinsam für alle Werte | Eingabe wird abgelehnt |

- Die Angaben gelten für alle Glasflächen eines Dachs. PLAN schlägt keinen Wert vor.
- Eingabe im Rechtsklickmenü am Dach unter „Shedverglasung“ oder über den Fachauftrag „Dachform und Sparrenlage“. Beide verwenden dieselbe Fachoperation mit einem Rücknahmeschritt.
- Zahl und Richtung der Sheds lassen die Angaben stehen. Wird aus dem Sheddach eine andere Dachform, entfernt PLAN sie und nennt das im Bericht. Die Rücknahme stellt sie wieder her.
- Projekte ohne diese Angaben schreiben kein neues Feld und bleiben lesbar.

### Übergabe

| Empfänger | Stand |
|---|---|
| Heizlast | Liest Fläche und U-Wert je Glasfläche. Ein U-Wert lässt sich auch dort eingeben, die Angabe am Dach hat Vorrang. |
| Mitlaufende Energieberechnung | Bekommt die Flächen über dieselbe Raumhülle. Zusammen geprüft ist das noch nicht. |
| Tageslicht | Fläche, Richtung, Neigung und g-Wert liegen am Bauteil bereit. PLAN hat noch keine Tageslichtberechnung, die sie liest. |

## Tests

| Test | Inhalt |
|---|---|
| `analyse/raumhuelle/shedglas/tests.rs` | Anteile, Summe, Richtung, Kennungen, Zahl und Richtung ändern, zurücknehmen, erneut öffnen, Angaben, Glas ohne Raum |
| `baukoerper/dach/shedglas/tests.rs` | Setzen, Ablehnen, Zurücknehmen, Öffnen, Wechsel der Dachform, Eingabe im Menü, Fachauftrag |
| `heizlast/tests/shedglas.rs` | Offener U-Wert, Wärmestrom mit Angabe am Dach und mit Eingabe in der Heizlast |

Das Prüfbild `Dachform-Sheddach-Heizlast` ist aufgenommen und angesehen.

## Grenzen und offene Punkte

- Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein.
- Die Raumhülle setzt unter dem Sheddach weiter eine waagerechte Decke zum Dachraum an. Das Glas zählt trotzdem zum Raum. Dachflächen, Stirnwände und Luftraum der Sheds fehlen, ein Hinweis am Raum nennt das. Für eine offene Halle müsste das ganze Sheddach die Hülle bilden. Die Analyse kann als gedämmte Hülle bisher nur einen einzelnen Dachkörper wählen.
- Die Energiestudie im Analysefenster und die Besonnung dort lesen eigene Flächen und enthalten die Shedverglasung nicht.
- Mengentabelle und Mengenbericht nennen Aufbau und U-Wert am Glas weiter als offen, auch wenn sie eingetragen sind.
- Die IFC-Datei enthält die Glasflächen, aber noch keinen U-Wert, g-Wert und Aufbau.
- Rahmen und Sprossen sind nicht erfasst. Die Fläche ist das lichte Maß zwischen den Dachflächen.
