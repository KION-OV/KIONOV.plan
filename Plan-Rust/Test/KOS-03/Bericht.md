# KOS-03 · Keller, Außenanlagen und Erdarbeiten in den Baukosten

Stand 29. Dezember 2026. Die Sollwerte stammen aus der Handrechnung im [Prüfblatt](Pruefblatt.md). Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Nach einer Änderung rechnen die Baukosten unter Windows am Wohnhaus in 4 bis 7 ms und am Kellerhaus in höchstens 1 ms neu, das Ziel liegt unter 300 ms. Die Prüfbilder sind aufgenommen und angesehen.

## Was sich ändert

Der Bereich „Baukosten“ hat vier neue Gruppen: Abdichtung und Lichtschächte, Schornstein und Feuerstätten, Außenanlagen, Außenleitungen. Die Gruppe der Erdarbeiten enthält jetzt auch die Baugrube.

| Modul | In den Kosten |
|---|---|
| Keller (BIM-37) | Abdichtung am Boden und je Wand, Anschluss, Schutzschicht, Durchdringungen, Lichtschacht, Rost, Drainage |
| Schornstein (BIM-37) | Zug, Reinigungsöffnung, Feuerstätte, Rauchrohr |
| Baugrube (LAND-07) | Aushub je Phase und Bodenklasse, Hinterfüllung nach Herkunft, Abfuhr, Oberboden, Boden im Lager ohne Ziel, Verbau, Stützmauern |
| Freianlagen (LAND-09) | Schichten der Beläge, Rasen, Pflanzen, Mauern, Zäune, Tore, Bäume, Ausstattung, Rückbau |
| Außenleitungen (LAND-10) | Rohr, Schacht, Rohrgraben |

Die Zahlen kommen aus den vorhandenen Modulen. Die Baukosten rechnen keine eigene Geometrie. Projektdateien erhalten keine neuen Felder. Eine Preiswahl läuft weiter über die Fachoperation aus KOS-02, für Hand und KI-Agent gleich und mit einem Rücknahmeschritt.

## Was nur einmal zählt

| Fall | Regel |
|---|---|
| Dämmung vor der Abdichtung | Steht sie im Aufbau aller erdberührten Kellerwände, zählt sie nur dort. Steht sie nur bei einem Teil, bleibt die Schutzschicht offen. |
| Aushub und Wiedereinbau | Der Wiedereinbau steht nur bei der Hinterfüllung. Lagerboden ohne Ziel erscheint als eigener, offener Posten. |
| Auftrag über der Baugrube | Der Anteil über der Grube ist vom Auftrag abgezogen. |
| Schornstein im Dach | Die Durchführung zählt beim Zug und nicht noch einmal als Dacheinbau. |
| Terrasse mit Schichten | Es zählen die Schichten. Die Fläche selbst erscheint nur, wenn der Aufbau fehlt. |
| Zwei Gräben in einer Trasse | Ein gemeinsamer, offener Posten statt zweimal Aushub. |
| Bestand im Garten und bei Leitungen | Steht in der Liste und kostet nichts. |

## Handrechnung

Alle Preise sind erfunden.

| Prüffall | Ergebnis |
|---|---:|
| Keller mit zwei Lichtschächten | 7.213,12 EUR |
| Keller 0,30 m tiefer, Preis der tieferen Lichtschächte fehlt | 6.856,64 EUR, zwei Posten offen |
| Dasselbe mit Preis für 1,40 m Tiefe | 7.776,64 EUR |
| Baugrube in vier Phasen | 12.958,86 EUR, vier Posten offen |
| Terrasse vor und nach dem Verschieben | 1.150,00 EUR |

Im ersten Entwurf des Prüfblatts blieben die Lichtschächte beim tieferen Keller unverändert. Das war falsch: Die Kellerfenster liegen fest über dem Fußboden, also werden die Schächte mit tiefer. Das Prüfblatt ist vor jedem Programmlauf berichtigt worden.

## Preisvorschläge

Einen Vorschlag gibt es nur, wenn Baustoff und Maß zu einer Position passen. Er ist als Vorschlag gekennzeichnet.

| Bauteil | Vorschlag |
|---|---|
| Türen mit Feuerschutz | Stahltüren mit 60 oder 120 Minuten bei etwa 2,10 bis 2,15 m Höhe. Fehlt die Breite, gilt die nächste bis 30 mm darüber, und der Text sagt das. Glastüren mit 60 oder 120 Minuten nach Fläche. |
| Vorbauten | Vordach aus Glas mit Zugstangen als eine Leistung. Die Zugstangen sind darin enthalten. |
| Sparrenholz | Position vorgeschlagen, Betrag offen. Das Dach liefert hier nur Längen, der Querschnitt fehlt. |
| Keller | Bitumenbahn 4 mm am Boden, Dämmung aus Extruderschaum, Drainagematte |
| Schornstein | Runder Zug aus Schamotte, Mineralfaser und Mantelstein, Rauchrohr aus Stahl |
| Baugrube | Aushub von Oberboden, Boden und Fels, Hinterfüllung aus Lager oder Lieferung |
| Freianlagen | Oberboden, Schotter, Sand, Maschendrahtzaun |

Ohne Vorschlag bleiben:

- **Hallen und Shedverglasung.** Es fand sich keine Position, die zu Baustoff und Maß passt.
- **Glastrennwand.** Die Position im Verzeichnis beschreibt eine Ganzglaswand ohne Pfosten und Riegel und hat 2026 keinen Preis.
- **Glastür ohne Feuerschutz.** Die Position ist rahmenlos, die Tür in der App hat eine Zarge.
- **Türen mit 30 Minuten, reiner Rauchschutz, Schiebetüren und Tore.** Dafür fehlt eine passende Position.
- **Weitere.** Wintergarten, übrige Vordächer, Abfuhr, Verbau, Boden ohne Klasse, Rohrgraben, Feuerstätte und wasserundurchlässiger Beton.

Wer für diese Bauteile eine Position oder einen eigenen Preis wählt, bekommt einen Betrag. Sonst bleiben sie offen und zählen nie als null.

## Tests

| Test | Inhalt |
|---|---|
| Keller mit Lichtschacht | Mengen, Beträge, offene Posten, danach 0,30 m tiefer |
| Dämmung der Kellerwand | Allein, in allen Wänden, nur in einem Teil |
| Schornstein mit Ofen | Mengen, keine doppelte Dachdurchführung |
| Baugrube in vier Phasen | 14 Posten mit Menge und Betrag, dazu der offene Rest der Hinterfüllung |
| Aufgefülltes Gelände | Aushub 55,333333 m³, Auftrag 2.328,666667 m³ |
| Verbau und Fehler | Verbaufläche, offener Posten bei fehlendem Gelände |
| Terrasse und Garten | Mengen und Beträge vor und nach dem Verschieben |
| Bestand und Entfall im Garten | Linde, Rasen und Zaun |
| Außenleitungen | Bestand kostet nichts, ein Graben je Trasse |
| Vorschläge | Passende und nicht passende Bauteile |
| Laufzeit | Wohnhaus mit Baugrube, Garten und Leitungen sowie Kellerhaus mit Schornstein. Ziel unter 0,3 s nach einer Änderung, geprüft in der optimierten Fassung |
| Prüfbilder | „Baukosten-Keller“ und „Baukosten-Aussenanlagen“ lassen sich herstellen |

Die ersten drei und die Tests zu vier Phasen, Terrasse, Leitungen, Vorschlägen und Laufzeit stehen in [`kos03.rs`](../../src/mitrechnung/kosten/tests/kos03.rs). Der Lauf gibt die gemessenen Zeiten aus. Damit ist auch die in KOS-02 fehlende Messung vorbereitet.

## Offener Prüfstand

- Vorschläge einmal mit dem amtlichen Verzeichnis im Programm ansehen

## Grenzen

- **Keller ohne Baugrube.** Der Aushub kommt nur aus einer gezeichneten Baugrube. Fehlt sie, fehlt auch die Menge.
- **Kennung von Gruben und Stützmauern.** Gruben haben nur einen Namen, Stützmauern nur eine Nummer. Nach dem Umbenennen einer Grube oder dem Löschen einer Mauer ändert sich die Kennung der betroffenen Posten. Preise je Bauteiltyp bleiben erhalten.
- **Zu viel eingetragener Boden.** Wiedereinbau und Zufuhr zählen nur bis zur Menge der Hinterfüllung.
- **Auflockerung.** Alle Erdmengen gelten im gewachsenen Zustand, auch Abfuhr und Lager.
- **Oberboden im Garten.** Der Vorschlag rechnet mit geliefertem Boden, auch wenn Oberboden aus der Baugrube im Lager liegt.
- **Fehlende Mengen.** Aushub unter Belägen, Verfüllung und Bettung der Rohrgräben, der Graben der Drainage, die Einfassung des Schornsteins am Dach sowie Überlappung und Verschnitt der Abdichtung sind nicht enthalten.
- **Erdarbeiten gelten als Neubau.** Sie haben keinen eigenen Zustand.
- **Enthaltene Bauteile.** Wer für den Zug oder das Glasvordach selbst einen Preis wählt, prüft auch Reinigungsöffnung und Zugstangen. Sie gelten weiter als enthalten.
- **Frühere Preiswahl.** Bei Türen mit 60 oder 120 Minuten Feuerschutz und bei Glasvordächern mit Zugstangen unterscheidet die App jetzt genauer. Eine früher gewählte Position dort bitte neu wählen.
- **Sparrenholz.** Das Verzeichnis 2026 führt die vorgeschlagene Position ohne Preis. Auch mit Querschnitt bleibt der Betrag offen, bis ein eigener Preis eingetragen ist.
