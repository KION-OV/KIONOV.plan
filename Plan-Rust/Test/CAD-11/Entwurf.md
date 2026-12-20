# CAD-11 · Bauteilfamilien im Planungsbüro

## Aufgabe

Ein Architekturbüro hat zwei Wohnprojekte. Ein zweiflügeliges Fenster soll in beiden einsetzbar sein. Ein Projekt ist bereits abgegeben. Das andere bekommt einen breiteren Stulp und auf Wunsch geänderte Rohbaumaße. Ein neuer Bibliotheksstand muss zunächst erkennbar sein. Die Übernahme ist eine explizite Handlung pro Projekt. Nicht alle Fenster eines Hauses sollen dieselben Breiten haben.

## Oberfläche

- **Fensterfamilien** über Suche und das gewählte Fenster öffnen. Bestehende Bürovorlagen, der im Projekt verankerte Stand und Änderungen am Entwurf sind getrennt erkennbar. Ein neuer Entwurf braucht keine feste Netzwerkverbindung.
- Eine beschriftete Ansicht zeigt links und rechts die Flügel, Glaslichte, Teilung, Rahmen und Anschläge. Der Größenunterschied zu vorher ist prüfbar. Bedienung und Maße folgen dem Editor am Bauteil. Für schmale Breiten zwischen Zeichnung und Werten wechseln.
- **Ins Projekt übernehmen** führt über eine Prüfung mit Quellenkennung, Versionsnummer, Vorgaben, Maßen jeder gewählten Öffnung, Konflikten und betroffenen Geschossen. Eigene Maße und Änderungen an einem einzelnen Fenster sind optisch von den Vorgaben der Familie getrennt. Zurück und Verwerfen bleiben möglich.
- **Im Büro sichern** legt einen neuen, prüfsummengeschützten Stand in einem eigenen lokalen Verzeichnis an. Bei einer geänderten oder fehlenden Vorlage bleiben die eingebetteten Werte im Haus vollständig nutzbar. Eine aktualisierte Bibliothek ändert kein Projekt von selbst. Eine Rücknahme im Haus entfernt keine Bürovorlage.
- Direkte Eingabe, bestätigtes Diktat und Textauftrag haben dieselben Parametergrenzen. Ein Agent darf Eigenschaften an den gewählten Fenstern vorbereiten. Er kann weder das Projekt freigeben noch unaufgefordert einen Bibliotheksstand ersetzen.

## Prüfung und Grenzen

1. Im Wohnhaus eine zweiflügelige Familie mit festgelegten Grenzmaßen definieren. Ein lokales Maß innerhalb der Spanne erhalten. Ein unzulässiges Maß oder eine zu kleine Restglasfläche weist der Kern zurück.
2. Dieselbe Vorlage in einer zweiten unabhängigen Projektdatei nutzen. Die erste Version als separaten Ausgabestand festhalten. In Projekt zwei eine geänderte Version veröffentlichen und übernehmen.
3. Die erste Datei erneut mit neuer, entfernter und gezielt beschädigter Vorlage öffnen. Dateidigest, Maße, Ausgabebild und eingebettete Version bleiben gleich. Ein widersprüchlicher Import wird abgewiesen.
4. Übernahme, Rücknahme, abweichende Öffnungsbreite, Symbol und 3D-Teilung, Fensterliste und IFC separat prüfen. Eine Familie ist keine Herstellerfreigabe. Die Grenzen des Beispiels sind fiktive Planungsparameter.
