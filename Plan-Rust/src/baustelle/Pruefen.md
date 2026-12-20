# Übergabe an die Baustelle

Für lokale Entwurfsaufträge, Rückgaben und die Übernahme von Wänden aus SURVEY siehe [Fachmodule in PLAN](../../Test/BAU-01/Fachmodule.md).

## Beispiel offline durchspielen

Alle Pfade beziehen sich auf den Ordner `Plan-Rust`. Die Beispieldaten sind synthetisch.

1. Im Browser `Test/Baustelle/Ausgabe-01/Start.html` öffnen. Über „Index vergleichen“ die Datei `Test/Baustelle/Ausgabe-02/Planindex.json` auswählen. Die erste Zeichnung wird als veraltet markiert. Blatt A-01 trägt in Ausgabe 01 den Index A und in Ausgabe 02 den Index B.
2. Unter „PDF prüfen“ zuerst das Planbuch der zweiten Ausgabe auswählen. Der abweichende Prüfwert sperrt das Sichern. Mit dem PDF aus demselben Paket kann das Formular wieder verwendet werden.
3. Einen Prüfpunkt auswählen und eine Rückmeldung als Datei sichern. Die HTML-Seite behält die Eingaben nur, solange sie geöffnet ist. Den Download im örtlichen Downloadordner kontrollieren.
4. In KIONOV CAD NG `Test/Baustelle/Muster.kionov.json` öffnen. Unter „Baustelle“ den Eingang aufrufen und die JSON-Datei auswählen. Rückmeldungen zu früheren Zeichnungen erst nach Prüfung der ursprünglichen Blattfassung historisch zuordnen. Ein zweiter Import derselben Kennung wird abgewiesen.
5. Mit `Ausgabe-02/Start.html` ein Protokoll zum Prüfpunkt und einen unabhängigen Tagebucheintrag erstellen. Die Zuordnung im Journal kontrollieren und das Projekt bei Bedarf unter neuem Namen sichern.

## Eigenes Paket erstellen

Im Planbuch eine Ausgabe sichern. In „Baustelle“ den Ausgabeordner mit dem Planbuch-Manifest prüfen und das neue Paket in einen lokalen Ordner schreiben. Danach das CAD-Projekt mit dem Übergaberegister speichern, damit Rückmeldungen nach einem Neustart zugeordnet werden können.

Das Paket enthält das ursprüngliche PDF, die Schriftlizenz, den Planindex, Prüfsummen und das lokale Formular. Offene BCF-Themen einschließlich ihrer vorhandenen Kommentare und Bilder liegen zusätzlich als BCF-Datei bei. Den Inhalt vor einer Weitergabe selbst prüfen. Die Baustelle erhält keine CAD-Projektdatei. Ohne einen neueren Vergleichsindex kann die offline geöffnete Ausgabe keine spätere Revision erkennen.

Die Prüfsummen sichern den Bezug zur Ausgabe. Sie ersetzen weder eine persönliche Unterschrift noch die fachliche Freigabe. Ein Journaleintrag verändert keinen Plan und schließt kein BCF-Thema.

## Wiederholbare lokale Prüfung

- Beim ersten Rust-Testlauf `KIONOV_BAU_BELEGE=1` setzen. Der Test `paket_mit_drei_eintragstypen_und_zwei_ausgaben` erzeugt die Beispieldaten unter `Test/Baustelle`. Jede Neuerzeugung erhält eigene Kennungen.
- Danach die Variable entfernen und in `Plan-Rust` den Befehl `node src/baustelle/Test.cjs` mit der vorhandenen Playwright-Installation ausführen. Die drei JSON-Dateien sowie Bildschirmaufnahmen und Prüfbericht landen in `Test/Baustelle/Browser`. Der optionale Schalter `--edge` verwendet den lokalen Edge-Browser und einen getrennten Belegordner.
- Ausschließlich für den anschließenden Rust-Test `lokale_downloads_ueber_den_echten_eingang_ins_journal` die Variable `KIONOV_BAU_BROWSER=1` setzen. Er verwendet die Dateien aus `Browser`. Das Musterprojekt auf dem Datenträger bleibt unverändert.
