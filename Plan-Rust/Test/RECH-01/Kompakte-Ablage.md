# RECH-01 · Kompakte Ablage großer Rechenläufe

1. Januar 2027 · PLAN 0.10.0 · Drei gezielte Rust-Tests und eine isolierte Archivprobe bestanden.

## Messung am synthetischen BIM-20-Haus

Aus der schreibgeschützten Projektkopie wurde nur `book.rechenarchiv.tragwerk` gelesen. Die SHA-256-Prüfsumme der Datei blieb gleich. Das Prüfprogramm verwendete die PLAN-Rechenmodule mit einem auf die Archivfelder und die Projektkennung beschränkten Projektkopf.

- Der alte Lauf mit 257 Eingaben und 171.354 Ergebnissen belegte 19.529.954 Byte. Der Block einschließlich Kennung und Prüfwert belegt 4.047.023 Byte. Die entpackten JSON-Bytes stimmten vollständig überein. Die Einheitenliste enthält nun auch das verwendete `rad`.
- Der Basislauf und fünf synthetisch veränderte Belege belegten zusammen 24.281.394 Byte im Archivfeld. Nach dem Einlesen stimmten alle sechs Läufe einschließlich Reihenfolge, Kennungen und Werten überein. Keiner erhielt eine Freigabe. Fünf Projektkopien lieferten bytegleiches Archiv-JSON.
- Bei sonst gleichem Inhalt ergäben sich für `project.body` rechnerisch 43.687.279 − 19.530.057 + 24.281.394 = **48.438.616 Byte**. Die Grenze bleibt bei 128 MiB. Gesamtprojekt und aktiver Gebäudelauf sind in der Integration nativ zu prüfen.

## Grenzen und Fehlerfälle

`rechnung::kompakt::packen` und `entpacken` verarbeiten je KPLAN-Z1-Block bis 256 MiB Rohdaten. Beim Schreiben des Facharchivs werden Läufe ab 256 KiB gepackt. Größere Läufe über 256 MiB werden geteilt. Die gepackten Läufe dürfen je Facharchiv zusammen 512 MiB Rohdaten umfassen. Geprüft wurden die Budgetgrenze und ein Byte darüber anhand der Längenfelder.

Kleine Archive blieben in Version 1 lesbar. Version 2 enthielt auch kleine, offene JSON-Objekte. Unbekannte Fassungen blieben erhalten. Ein fremdes Projekt, vertauschte Läufe, fehlerhafte Prüfsummen, ungültige, verkürzte und angehängte Daten wurden abgewiesen. Bei 64 KiB Testteilgröße fielen auch vertauschte und fehlende Teile auf. Ein Schreibversuch auf ein beschädigtes Archiv ließ dessen Inhalt unverändert.

Eine gesonderte Softwareprobe erhielt eine Freigabe durch eine fiktive Prüfperson. Nach dem Einlesen blieb sie am selben Lauf. Die frühere Projektkopie blieb ohne Freigabe. Keine Tragwerksrechnung oder fachliche Abnahme.
