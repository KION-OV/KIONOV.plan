# CAD NG 0.9.2 · Messwerte des Büroparks

Die Angaben zur Fläche beziehen sich auf die Innenkante aller Büros und Flure. Der Speicherwert ist der höchste während des Laufs beobachtete Arbeitssatz des CAD-Prozesses. Für die Modellmessung startet kein KI-Dienst.

| Projekt | Objekte gesamt | aktive Ebene | Geschosse | Räume gesamt | m² pro Ebene | JSON in MB | Spitze in MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Modell klein (`Bueropark-klein.json`, lokal) | 688 | 344 | 2 | 100 | 1.440,5004 | 0,32 | 26,4 |
| Modell mittel (`Bueropark-mittel.json`, lokal) | 10.176 | 2.544 | 4 | 1.464 | 10.832,9292 | 2,01 | 36,1 |
| Modell gross (`Bueropark-gross.json`, lokal) | 54.144 | 6.768 | 8 | 7.776 | 28.900,7784 | 10,95 | 101,1 |
| Modell xxl (`Bueropark-xxl.json`, lokal) | 107.904 | 13.488 | 8 | 15.456 | 57.840,4584 | 21,97 | 181,0 |

## Bedienung in Millisekunden

Die Tabellenfelder zeigen Median und 95. Perzentil in dieser Reihenfolge. Die erste Ausführung dient zum Aufwärmen. Es folgen die angegebenen Messungen. Bei fünf Durchläufen ist das 95. Perzentil der höchste Einzelwert.

| Vorgang | Läufe | klein (`klein.json`, lokal) | mittel (`mittel.json`, lokal) | gross (`gross.json`, lokal) | xxl (`xxl.json`, lokal) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Räume erkennen | 12 | 0,19 / 0,25 | 2,85 / 3,38 | 5,25 / 6,28 | 12,87 / 14,99 |
| Fang und Treffertest | 80 | 0,02 / 0,02 | 0,16 / 0,22 | 0,32 / 0,44 | 0,62 / 0,77 |
| Planausschnitt | 20 | 0,95 / 1,26 | 1,57 / 1,94 | 0,68 / 0,84 | 1,22 / 1,36 |
| Übersicht | 20 | 1,43 / 2,20 | 9,12 / 10,59 | 21,56 / 25,45 | 43,24 / 46,41 |
| Fenster verschieben und zurücknehmen | 20 | 0,14 / 0,24 | 2,76 / 3,60 | 13,33 / 16,93 | 29,88 / 34,42 |
| Direktvorschau DE und IT | 20 | 0,10 / 0,12 | 1,37 / 1,61 | 7,80 / 10,99 | 14,85 / 16,88 |
| Projekt dekodieren | 5 | 1,37 / 1,49 | 17,83 / 19,24 | 101,48 / 106,18 | 186,82 / 203,48 |

## Gleiche Modelle vor und nach den Änderungen

Der alte Stand mit nachgerüsteter Messroutine konnte nur im kleinsten Modell Räume feststellen. Die beiden Zeitspalten beziehen sich auf die unveränderten Schritte im aktiven Grundriss, jeweils Median in ms.

| Modell | Räume je Ebene 0.9.1 → 0.9.2 | Ausschnitt 0.9.1 → 0.9.2 | Verschieben mit Rücknahme 0.9.1 → 0.9.2 | Datei in MB 0.9.1 → 0.9.2 |
| --- | ---: | ---: | ---: | ---: |
| klein (`Referenz-091/klein.json`, lokal) | 50 → 50 | 0,90 → 0,95 | 0,42 → 0,14 | 0,32 → 0,32 |
| mittel (`Referenz-091/mittel.json`, lokal) | 0 → 366 | 2,98 → 1,57 | 9,77 → 2,76 | 5,11 → 2,01 |
| gross (`Referenz-091/gross.json`, lokal) | 0 → 972 | 8,13 → 0,68 | 50,47 → 13,33 | 28,51 → 10,95 |
| xxl (`Referenz-091/xxl.json`, lokal) | 0 → 1.932 | 16,84 → 1,22 | 109,40 → 29,88 | 56,96 → 21,97 |

## Einfluss weiterer Prozesse

Ein zusätzlicher XXL-Lauf mit gleichzeitigem Rust-Build (`Unter-Last/xxl.json`, lokal) dokumentiert die Schwankung. Die übrige Systemlast wurde nicht kontrolliert.

| Vorgang | Median ohne eigenen Build in ms | Median während Build in ms |
| --- | ---: | ---: |
| Räume erkennen | 12,87 | 26,77 |
| Fang und Treffertest | 0,62 | 1,41 |
| Planausschnitt | 1,22 | 2,51 |
| Übersicht | 43,24 | 76,35 |
| Fenster verschieben und zurücknehmen | 29,88 | 59,91 |
| Direktvorschau DE und IT | 14,85 | 30,49 |
| Projekt dekodieren | 186,82 | 418,61 |

[Prüfumfang und Grenzen](Pruefbericht.md) · Datenvergleich (`Gegenprobe.json`, lokal)
