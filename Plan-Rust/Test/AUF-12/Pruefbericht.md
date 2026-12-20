# AUF-12 · Nachweis einzelner Bauteilwerte

[Bedienweg](Bauteilquellen.md) · Prüfprojekt (`0.9.8-01/Quellen.kplan`, lokal) · Gegenrechnung (`0.9.8-01/Gegenrechnung.json`, lokal) · Stand nach Korrektur (`0.9.8-01/Angepasst/Eigenschaften.csv`, lokal) · Feldbuch (`0.9.8-01/Feldbuch.csv`, lokal) · Verlauf (`0.9.8-01/Angepasst/Verlauf.csv`, lokal)

## Was belegt ist

Die erste durchgängige Windows-Probe verwendet die Entwicklungsfassung Netze-1. Der Rust-Aufruf `--quellen-test` erzeugt einen neuen nummerierten Ordner mit sechs Revisionen eines synthetischen Wohnhauses. [Pruefen.py](Pruefen.py) liest die Projektdatenbank über SQLite im Nur-Lese-Modus, rekonstruiert die SHA-256-Kette aus den Einzelbestandteilen, berechnet Nettofläche und Öffnungen aus den gespeicherten Koordinaten und vergleicht Feldbuch, CSV und JSON. Der Prüfer verwendet nur die Python-Standardbibliothek.

| Revision | Geänderte Objektzeilen | Nachweis |
| --- | ---: | --- |
| 1 | 116 | Ausgangsstand. Wand 122 ist 6.000 mm lang, WH-122 beträgt 5.973 ± 2 mm. |
| 2 | 0 | Annahmen getrennt für Dämmung und Kern, Bestätigung und Widerruf am Kern. |
| 3 | 0 | Neuer Beleg bestätigt Mauerwerk. Der Dämmstoff bleibt ungeklärt. |
| 4 | 3 | Punkt B der Wand 122, die angrenzende Wand 123 und die Lage der Tür 126 ändern sich. Der frühere Materialbeleg gehört zu einem alten Stand. |
| 5 | 3 | Rücknahme mit identischem Inhalt zu Revision 3, einschließlich früherer Aussagen. |
| 6 | 3 | Wiederholung mit identischem Inhalt zu Revision 4. |

Die Achsfläche sinkt von 13,576 auf 13,495 m². Die ursprüngliche Beobachtung bleibt einschließlich ihrer Belegnummer erhalten. Sie wird im Kontrollbericht als zum Anpassen verwendet markiert. Eine solche Strecke ist für die Ermittlung des Kontrollanteils und des Perzentils gesperrt. Wiederverwendete Objektnummern und echte Kopien erben keine Aussagen. Veraltete Vorschauen, ein veränderter Beleg und ein ungültiges Glied einer Serie hinterlassen keine teilweise Übernahme.

Die getrennte Testantwort (`0.9.8-01/Testantwort/Belege.json`, lokal) ist eine bewusst vorgegebene synthetische Antwort. Fünf Eigenschaften sind nachvollziehbar. Der vorgeschlagene Kern mit 185 mm und die Dämmung mit 195 mm werden manuell zu 175 und 205 mm korrigiert. Diese Nachweisprobe hat keinen externen KI-Auftrag ausgelöst. Die unabhängige Liveprobe mit dem lokalen Modell gehört zur [Wandtypprüfung](../KER-05/Pruefbericht.md).

## Fehler im Entwicklungsablauf

Beim ersten Durchlauf blieben zwei vollständige Testarbeitsplätze gleichzeitig auf dem Windows-Stack. Der Prozess endete nach der ersten Szene mit einem Stacküberlauf. Die Teilablage `0.9.8` ist verworfen. Die beiden Projekte besitzen jetzt getrennte Lebenszeiten. Bei der unabhängigen Kontrolle wurde außerdem die JSON-Schlüsselreihenfolge vereinheitlicht. Der vollständige Lauf liegt unter `0.9.8-01`.

## Wiederholung mit voller Optimierung

Projekt (`0.9.8-02/Quellen.kplan`, lokal) · Unabhängige Auswertung (`0.9.8-02/Gegenrechnung.json`, lokal) · Feldbuch (`0.9.8-02/Feldbuch.csv`, lokal)

Die EXE Netze-2 mit SHA-256 `4726CE1BEF6FECDD85C3FDBEAD5D2B76C2E3E094B5F1F0B227F221917A49F37E` hat alle sechs Stände erneut geschrieben und eingelesen. Nach dem Anpassen der Wand WH-122 an 5.973 ± 2 mm blieben die Quellen erhalten. 13,576 m² wurden zu 13,495 m². Die Zählung der unabhängigen Kontrollen schließt das verwendete Maß aus. Die Korrektur der KI-Eigenschaften nutzte im Test eine fest vorgegebene Antwort. Die echten lokalen Modelltests stehen getrennt unter [Wandtypen](../KER-05/Pruefbericht.md).

Die native Fensterprobe lief in sieben Einstellungen von 720 bis 1.440 logischen Pixeln. Übersicht (`../Fenster/0.9.8/1280/Quellen.png`, lokal), Verlauf bei 150 % (`../Fenster/0.9.8/720-150/Quellenverlauf.png`, lokal) und Übernahme bei wenig Platz (`../Fenster/0.9.8/720/Messung.png`, lokal) wurden gesichtet. Zwei Bilder hatten anfangs den Dateinamen Beleg. Für die spätere Wiederholung erhalten der mobile Beleg und die Materialannahme getrennte Namen.

## Optimierter Stand 0.9.8

Erneute Gegenrechnung · Bauteilnachweis (`0.9.8-03/Gegenrechnung.json`, lokal) nach **--quellen-test** unter Windows. Geprüfte Programmdatei KIONOV.plan (`../../KIONOV-plan-0.9.8.exe`, lokal) mit SHA-256 `E67975282733CBC950185AFC125C1DBF8CD4B0B37F68C788F0FB51B391C3055A`. Die unabhängige Auswertung lief auch für diesen Stand vollständig durch.

Die erste optimierte Gesamtreihe hat eine überholte Erwartung im Test der Neumessung gezeigt. Der Test unterschied nur Nummer und Beleg. Nach dem Wandversatz gilt eine umbenannte Kontrolle am früheren Ort weiterhin als verschoben. Die Korrektur im Test verknüpft die neue Beobachtung über dieselbe Funktion wie die Eingabemaske mit der aktuellen Lage von Wand #122. Danach sind alle 629 Tests im separaten Offline-Lauf mit geringerer Optimierung der Anwendung bestanden. Der Programmcode der optimierten EXE wurde dafür nicht geändert.

## Grenzen

Die Herkunft wird für Längen, Höhen, einzelne Schichtangaben, Öffnungen und die Achsfläche geführt. Historische Belege enthalten frühere Zahlenstände. Sie sind keine qualifizierten Signaturen. Ein ID-Abgleich erkennt keine absichtliche Neueingabe derselben Beobachtung unter geänderter Quelle und neuer Nummer. Vor-Ort-Kontrollen und die Zuordnung eines Baustoffs zu einem Foto bleiben fachliche Arbeit. Ein zusammenhängendes, automatisch aus den Scans abgeleitetes BIM-Modell ist ein weiteres Arbeitspaket.
