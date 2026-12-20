# Große Projekte öffnen

Beim Wiederöffnen einer lokalen Projektdatei soll die Planerin sofort navigieren können. Der teuerste Arbeitsschritt ist das Lesen und Prüfen aller Bauteile. Währenddessen zeigt CAD die gespeicherte Geometrie in einer drehbaren und vergrößerbaren Ansicht an. Diese Ansicht ist zur Orientierung bestimmt. Zeichnen, Messen, Abfragen und Freigabe bleiben bis zur vollständigen Prüfung gesperrt.

## Weg durch die Anwendung

1. Im Einstieg oder unter Datei ein großes KPLAN-Projekt wählen. Derselbe Weg gilt für den Start mit einer lokalen Projektdatei. Bei einem offenen Arbeitsstand zunächst die bisherige Entscheidung zum Speichern oder Behalten zeigen.
2. Oben stehen KIONOV.plan, Dateiname und Abbrechen. Im Arbeitsbereich die Ansicht drehen, verschieben und zoomen. **Übersicht** setzt die Kamera zurück. Eine Statuszeile unterscheidet den geprüften Darstellungsstand von der laufenden Prüfung der Modelldaten. Keine Prozentangabe ohne bekannte Arbeitsmenge.
3. Sobald die Prüfung fertig ist, wechselt die Ansicht zur normalen 3D-Arbeitsfläche. Die Kameraorientierung bleibt erhalten. Bei einem Fehler oder Abbruch bleibt die bisherige Zeichnung mit vollständigem Verlauf erhalten. Ein unbekannter oder beschädigter Darstellungsstand wird ignoriert.

## Lokale Daten

Die Darstellung enthält nur reduzierte Geometrie und die zugehörigen Ansichtsparameter. Keine Aufnahmen, Beschriftungen, Schlüssel, Fachberechnungen oder Kommentare. Speicherort und Möglichkeiten zur Entfernung werden dokumentiert. Das Projekt ist immer ohne Zusatzdatei nutzbar. Es gilt der [gemeinsame Standard](../../../KIONOV-Design/Standard.md).

## Prüfungen

Ein echter Windows-Lauf protokolliert die Zeit vom Öffnungsauftrag bis zum ersten gedrehten GPU-Bild, die Dauer der vollständigen Modellprüfung und die Zeit bis zur normalen Arbeitsfläche. Ein zweiter Start ohne gespeicherte Ansicht prüft den ersten Einstieg. Zusätzlich Abbruch, veraltete Revision, fehlerhafte Darstellung, gesperrte Datenbank und geänderte Nutzdaten prüfen. Eine reine Fensterzeichnung oder ein statisches Bild erfüllt das Ziel nicht.
