# Kontrollen vor der Weitergabe

Im **Wohnhaus mit Anbau** über **Aufmaß → Maßkontrolle** einsteigen. Alternativ **Strg+K** und „Maßkontrolle“ wählen. Im Feldbuch zuvor Änderungen übernehmen. Die Kontrolle verwendet den gespeicherten oder gerade übernommenen Modellstand. In der schmalen Ansicht zwischen **Liste** und **Messort** wechseln.

## Am Wohnhaus ausprobieren

1. **Gebäude** öffnen. Die erste Nachmessstelle ist Wand #122. Im Modell ist sie 6.000 mm lang, im synthetischen Feldbuch 5.973 mm. **Zeigen #122** führt an die Wand. Im Messort die beiden Endpunkte und die Differenz von 27 mm prüfen.
2. **Detail** auswählen. Für Fenster #125 gibt es ein separates Maß mit 3 mm Abweichung. **Stand prüfen** zeigt genau die einbezogenen Messungen und die Grenze. Wer prüft, trägt Name, Datum und Begründung ein. **Prüfstand bestätigen** erzeugt einen internen Vermerk mit Prüfsumme. Eine einzelne Strecke belegt nur diese kleine Stichprobe. Die Übung ist als synthetisch gekennzeichnet.
3. **Fertigung** öffnen. Die Tür #127 ist 1.600 mm breit und ihr Kontrollmaß ist identisch. Sie bleibt trotzdem gesperrt. Der Nachweis der Einzelprüfung vor Ort fehlt. Im **Feldbuch** den tatsächlichen Vor-Ort-Beleg einer eigenen Messung mit Band oder Laser hinterlegen. Ein Freitextvermerk ist keine unabhängige Bestätigung seiner Richtigkeit.
4. Eine bestätigte Strecke verschieben. Auch bei gleicher Breite oder Länge verlangt die Maßkontrolle jetzt einen neuen Nachweis. **Strg+Z** stellt den vorherigen Zustand wieder her. Beim nächsten Speichern landet die Rücknahme als neuer Stand in der Projektdatei.

## Neue Messung oder Korrektur

**Messung korrigieren …** berichtigt eine Fehleingabe. Die bisherige Kennung bleibt erhalten. **Neu messen …** dient der Nachmessung am heutigen Ort. Dabei ersetzt eine neue Kennung mit neuem Beleg die bisherige Messung im Feldbuch. Wer ein Maß zum Anpassen der Geometrie verwendet oder zurückweist, muss eine unabhängige Gegenmessung erfassen. Der frühere Beleg bleibt am Bauteil nachvollziehbar.

## Umfang und Grenzen

* Der Filter bestimmt zusammen mit der Kategorie den exakten Prüfumfang. **Nur offene Maße** ändert allein die Anzeige.
* Skalierungsstrecken sind keine Kontrollstrecken. Dieselben Endpunkte in anderer Reihenfolge, verschobene Bauteile, ungeklärte Bildbezüge, problematische Unsicherheiten und fehlende Originale verhindern eine Bestätigung. Das System kann nicht erkennen, ob eine Person tatsächlich unabhängig vor Ort gemessen hat.
* Für Gebäude gelten 20 mm, für separat aufgenommene Anschlussdetails 5 mm. Mindestens 95 Prozent der unabhängigen Kontrollen müssen einschließlich der Grenze im Ziel liegen. Die verbleibenden Ausreißer sind einzeln sichtbar. Eine leere Messgruppe ist kein Nachweis. Für Fertigungsmaße braucht **jede** Strecke eine eigene Kontrolle und einen Vermerk.
* **Bericht …** erzeugt für die gewählte Kategorie eine lesbare Liste der Nachmessstellen, die Einzelwerte als CSV und einen maschinenlesbaren Prüfstand. Zugeordnete Aufnahmen werden vor Bestätigung und Export erneut lokal geprüft.
* Die Prüfsumme schützt vor unbemerkten Abweichungen zwischen Vermerk und Datenstand. Es gibt keine qualifizierte Signatur, fachliche Projektfreigabe oder automatische Fertigungsfreigabe. Foto- und Videorekonstruktionen haben das allgemeine Genauigkeitsziel im [gesonderten Versuch](../AUF-08/Pruefbericht.md) bisher verfehlt.

[Zur Gegenprobe](Pruefbericht.md) · [Feldbuch](../AUF-01/Feldbuch.md) · [Herkunft am Bauteil](../AUF-12/Bauteilquellen.md)
