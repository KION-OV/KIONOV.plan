# RECH-01 · Kompakte Ablage großer Rechenläufe

1. Januar 2027 · PLAN 0.10.0 · Drei gezielte Rust-Tests und eine isolierte Archivprobe bestanden.

## Messung am synthetischen BIM-20-Haus

Aus der schreibgeschützten Projektkopie wurde nur `book.rechenarchiv.tragwerk` gelesen. Die SHA-256-Prüfsumme der Datei blieb gleich. Das Prüfprogramm verwendete die PLAN-Rechenmodule mit einem auf die Archivfelder und die Projektkennung beschränkten Projektkopf.

- Der alte Lauf mit 257 Eingaben und 171.354 Ergebnissen belegte 19.529.954 Byte. Der Block einschließlich Kennung und Prüfwert belegt 4.047.023 Byte. Die entpackten JSON-Bytes stimmten vollständig überein. Die Einheitenliste enthält nun auch das verwendete `rad`.
- Der Basislauf und fünf synthetisch veränderte Belege belegten zusammen 24.281.394 Byte im Archivfeld. Nach dem Einlesen stimmten alle sechs Läufe einschließlich Reihenfolge, Kennungen und Werten überein. Keiner erhielt eine Freigabe. Fünf Projektkopien lieferten bytegleiches Archiv-JSON.
- Bei sonst gleichem Inhalt ergäben sich für `project.body` rechnerisch 43.687.279 − 19.530.057 + 24.281.394 = **48.438.616 Byte**. Die Grenze bleibt bei 128 MiB. Im folgenden Verbundlauf ist auch das aktive Ergebnis verdichtet.

## Grenzen und Fehlerfälle

`rechnung::kompakt::packen` und `entpacken` verarbeiten je KPLAN-Z1-Block bis 256 MiB Rohdaten. Beim Schreiben des Facharchivs werden Läufe ab 256 KiB gepackt. Größere Läufe über 256 MiB werden geteilt. Die gepackten Läufe dürfen je Facharchiv zusammen 512 MiB Rohdaten umfassen. Geprüft wurden die Budgetgrenze und ein Byte darüber anhand der Längenfelder.

Kleine Archive blieben in Version 1 lesbar. Version 2 enthielt auch kleine, offene JSON-Objekte. Unbekannte Fassungen blieben erhalten. Ein fremdes Projekt, vertauschte Läufe, fehlerhafte Prüfsummen, ungültige, verkürzte und angehängte Daten wurden abgewiesen. Bei 64 KiB Testteilgröße fielen auch vertauschte und fehlende Teile auf. Ein Schreibversuch auf ein beschädigtes Archiv ließ dessen Inhalt unverändert.

Eine gesonderte Softwareprobe erhielt eine Freigabe durch eine fiktive Prüfperson. Nach dem Einlesen blieb sie am selben Lauf. Die frühere Projektkopie blieb ohne Freigabe. Keine Tragwerksrechnung oder fachliche Abnahme.

## Aktiver Gebäudelauf und Archiv in derselben Projektdatei

Das aktive Ergebnis gehört zum rücknehmbaren Eingabesatz. Das Archiv erhält den vollständigen Beleg dauerhaft. Beim Ablegen eines aktiven Laufs ab 8.192 Werten vergleicht PLAN die protokollierten Knotenwege und Schalenkräfte anhand der Ortskennungen, der Bits des Zahlenwerts und der Einheit mit den gespeicherten Feldern. Bei vollständiger Übereinstimmung reicht dort die einmalige Ablage der Zahlen. Beim Öffnen wird die Wertetabelle aus den damaligen Feldern aufgebaut und gegen die ursprüngliche Laufkennung geprüft. Der Löser läuft dabei nicht. Bei einer mehrdeutigen Zuordnung bleibt die vollständige Tabelle im Block. Kopien des Projekts verwenden denselben unveränderlichen Block.

Bestehende unverdichtete Ergebnisse lassen sich weiterhin lesen. Ein erneutes Öffnen wandelt sie nicht von sich aus um. Große aktive Ergebnisse verwenden bei neuer Ablage einen KPLAN-Z1-Block. Für die daraus wiederhergestellte Tabelle gelten zusätzlich höchstens 4.194.304 ausgelagerte Einträge und ein Budget von 512 MiB für die Schlüssel zuzüglich 32 Byte je Eintrag. Ältere Programmstände, die diese Blockfassung noch nicht kennen, sind für die neu geschriebenen Projekte nicht geeignet.

Beim synthetischen BIM-20-Haus lagen 148.980 der 171.354 Ergebniswerte auch an den Knoten und Schalenelementen vor. Die übrigen 22.374 Werte blieben separat erhalten. Der Block des aktiven Ergebnisses belegt 3.162.674 Byte.

| Prüfstand | Projektkopf `project.body` | Native Projektdatei |
|---|---:|---:|
| Ausgangsdatei mit einem Beleg | 43.687.279 Byte | 43.769.856 Byte |
| Neue Datei mit sechs Belegen | 27.765.189 Byte | 27.832.320 Byte |

Der Vergleich verwendet einen Gebäudelauf und fünf ausdrücklich gekennzeichnete Kopien für die Speicherprüfung. Beim nativen Speichern und Wiederöffnen blieben das Modell, die aktive Rechnung, die Reihenfolge der Belege und ihre Zuordnung erhalten. Die unabhängige Prüfung der SQLite-Dateien verglich 1.028.124 Werte samt Einheiten einschließlich der Vorzeichen von Null. Der übrige Projektkopf blieb gleich. Kein Beleg erhielt eine Freigabe.

Der gezielte Verbundlauf bestand alle 13 ausgewählten Prüfungen. Darin enthalten war die sonst ausgelassene Prüfung `rech01_sechs_belege_im_wohnhaus`. Sie benötigt die synthetische Ausgangsdatei unter `target/RECH-01-BIM20-v1.kplan` und wird mit `--include-ignored` gezielt ausgewählt. Die alte Datei bleibt unberührt. Mit `PLAN_RECH01_BELEG=1` bleibt die neu angelegte Datei für einen Vergleich unter eigenem Namen erhalten. Die Prüfung umfasst keine Aussage zur Konvergenz der Bemessung.
