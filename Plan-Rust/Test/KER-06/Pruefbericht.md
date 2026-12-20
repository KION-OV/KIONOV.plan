# KER-06 · Änderungsfolgen an Wänden und Öffnungen

[Bedienweg](Aenderungsfolgen.md) · Kontrollrechnung (`0.9.8-01/Gegenrechnung.json`, lokal) · Projekt (`0.9.8-01/Wandvergleich.kplan`, lokal) · [Python-Programm](Pruefen.py)

Die Windows-Fassung Folgen-1 vom 13. Dezember 2026 hat den SHA-256-Wert `4D7AD10D102380839073549A0D91E312389AE6D63CEBAAB2E5FBB3B726A92EC1`. Die 29 gezielten Rust-Tests betreffen die Änderungsfolgen, Schichtgeometrie, Kosten, Gebäudegliederung, Planverweise und den Bedienweg. Im ersten Durchlauf klickte der Test die gleichnamige Schaltfläche hinter dem Suchfenster an. Die Auswahl der obersten sichtbaren Ebene korrigierte die Bedienprobe. Die drei getesteten Fenstergrößen waren 1.440 × 900, 1.280 × 720 und 720 × 640 logische Pixel.

## Gegenrechnung

Der echte Anwendungseinstieg mit `--folgen-test` erzeugt eine neue Probe mit fünf SQLite-Revisionen. 118, 1, 1, 2 und 0 Objektzeilen wurden geschrieben. Die zusätzliche Wand mit ihrer Tür dient als unabhängige Probe für ein zweites Gebäude. Diese Probe enthält 40 Wände, im üblichen Wohnhaus sind es 39. Das CLI verwendet eine vorgegebene, lokal eingelesene JSON-Antwort für den Agentenvergleich. Es gab dafür keinen Kontozugriff.

| Versuch | Geometrien neu | Übernommen | Wand 122 netto | Mauerwerk mit Beispielpreis |
|---|---:|---:|---:|---:|
| Anfang (`0.9.8-01/Ausgang/Vergleich.json`, lokal) | 40 | 0 | 13,576 m² | 659,90 EUR |
| Agentenvorschlag (`0.9.8-01/Vorschlag/Vergleich.json`, lokal) | 1 | 39 | 13,576 m² | 659,90 EUR |
| Manuelle Verschiebung (`0.9.8-01/Verschoben/Oeffnungen.csv`, lokal) | 1 | 39 | 13,576 m² | 659,90 EUR |
| Fenster 200 mm breiter (`0.9.8-01/Breiter/Wandflaechen.csv`, lokal) | 1 | 39 | 13,260 m² | 644,14 EUR |
| Wand 320 auf 360 mm (`0.9.8-01/Dicker/Positionen.csv`, lokal) | 3 | 37 | 13,260 m² | 644,14 EUR |
| Neuer Kernpreis (`0.9.8-01/Preise/Positionen.csv`, lokal) | 0 | 40 | 13,260 m² | 683,69 EUR |
| Nach Bestätigung (`0.9.8-01/Ergebnis/Vergleich.json`, lokal) | 0 | 40 | 13,260 m² | 683,69 EUR |

Der Rust-Test vergleicht jeden wiederverwendeten Wert mit dem vollständigen Schicht- und Kostenlauf. Das unabhängige Python-Programm liest die Datenbank schreibgeschützt. Es berechnet die Achsflächen, Öffnungsbreiten, Laibungsabstände und Abrechnungsmengen erneut, prüft die tatsächlichen Endkoordinaten, die Rundung auf Cent und die Rechteckgehrung am Mauerwerkskern der Wand 122. Die übernommene Agentenoperation und der manuelle Weg liefern identische Berichte. Ein abgelehnter Vorschlag ändert nichts. Ein inzwischen veralteter Vergleich ließ sich nicht übernehmen.

Beim Löschen und Ersetzen derselben Bauteilnummer erscheinen getrennte Einträge. Prüfungen können einzeln oder für den gewählten Bereich erfolgen. Der gespeicherte Vergleich enthält stabile Kennungen, Eingaben, Schichtgrenzen, Abzüge, Abrechnungsregeln, Planverweise und eine Prüfsumme. Eine manipulierte Prüfsumme wurde sowohl beim internen Übernehmen als auch beim Öffnen abgewiesen.

## Optimierter Stand 0.9.8

Erneute Gegenrechnung · Änderungsfolgen (`0.9.8-02/Gegenrechnung.json`, lokal) nach **--folgen-test** unter Windows. Geprüfte Programmdatei KIONOV.plan (`../../KIONOV-plan-0.9.8.exe`, lokal) mit SHA-256 `E67975282733CBC950185AFC125C1DBF8CD4B0B37F68C788F0FB51B391C3055A`. Die unabhängige Auswertung lief auch für diesen Stand vollständig durch.

## Geltungsbereich

Die selektive Neuberechnung betrifft Wandgeometrien, Öffnungen, die Schichtmengen und die daran gebundenen Kosten. Der Vergleich wird beim Aufruf aus den Achsen der betroffenen Geschosse ermittelt. Es gibt eine Grenze von 16.000 Wänden pro interaktiver Auswahl. Die Prüfung aller Anschlüsse benötigt weiterhin einen Durchlauf durch die Achsen. Ausgaben und freigegebene Blätter werden weder im Hintergrund überschrieben noch automatisch neu freigegeben. Der Bereich Hülle und die weiteren Fachrechnungen behalten vorerst ihre eigenen Gültigkeitsprüfungen. Der gezielte Austausch geänderter GPU-Puffer ist GPU-05. Ein vollständiger Abhängigkeitsgraph über sämtliche Fachmodelle ist damit noch offen.
