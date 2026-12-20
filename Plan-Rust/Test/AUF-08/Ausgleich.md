# Bildspuren und Kontrollmaße

**Aufmaß → Bildfolge → Bildbeispiel laden → Raumtiefe → Geometrie berechnen → Ausgleich & Maße**

Über **Testmaße laden** erhältst du im unveränderten Fotobeispiel eine Maßstabsstrecke und zwei unabhängige Kontrollen. Alle drei stammen aus der synthetischen Testszene. Wähle **Spuren verfeinern** und danach **Jetzt ausgleichen**. Die beiden Schritte lassen sich einzeln lösen. Ein eigener Abgleich ist möglich, auch wenn du die Kameraorte festhalten möchtest.

## So liest du den Vergleich

| Anzeige | Bedeutung |
|---|---|
| Ausgangslage | Die Bildpaare bestimmen die erste Kamerabahn und die Raumpunkte. |
| Bildspuren | Ab dem dritten Bild eines Punkts vergleicht die Anwendung den Bildort mit der ersten Beobachtung. Die Kameraorte bleiben zunächst gleich. |
| Ausgleich | Kameras und Punkte werden gemeinsam neu berechnet. Die Linsenparameter bleiben fest. |
| RMS px | Mittlerer quadratischer Bildfehler als Wurzel aus dem Mittel der quadrierten Abstände, in Pixeln. Kleinere Bildfehler garantieren keine besseren Gebäudemaße. |
| Im Ziel | Anzahl brauchbarer Kontrollen im jeweiligen Zielbereich. Endpunkte mit Sichtwarnung zählen weiter zur Gesamtzahl und bleiben offen. |
| P95 mm | Die absoluten Fehler der Kontrollstrecken werden aufsteigend sortiert. Bei 60 Strecken steht hier der 57. Wert, bei zwei Kontrollen der größere Fehler. Die Anzeige umfasst auch auffällige Strecken. |

Prüfe zuerst die Strecken. Wenn sich der letzte Schritt auf die Maße ungünstig auswirkt, gehe über **Ausgleich lösen** oder **Spuren lösen** zum vorherigen Stand zurück. Ein roter Wert in einer Kamerazeile kennzeichnet einen gestiegenen Bildfehler. In der Kontrolltabelle sind offene Zielwerte rot markiert. Untersuche einen auffälligen Endpunkt direkt in den Aufnahmen.

## Eigene Maße dokumentieren

1. Prüfe unter **Optik** das [Kameraprofil](../AUF-05/Kamera.md). Berechne die [Raumtiefe](../AUF-07/Raumtiefe.md). Das Ergebnis ist zunächst relativ zur ersten Kamerabasis.
2. Suche in der 3D-Ansicht einen eindeutig erkennbaren Punkt und verwende **A setzen**. Wiederhole die Auswahl für **B setzen**. Das Werkzeug lässt neue Endpunkte ab drei Beobachtungen ohne Sichtwarnung zu.
3. Wähle **Skalierung**, Laser oder Bandmaß. Trage Länge und Unsicherheit in Millimetern und einen eindeutigen Beleg ein. Mit **Strecke prüfen** ordnest du die Messung der Bildfolge zu. Für mehrere Passmaße werden die Fehler mit der inversen Varianz gewichtet. Die angezeigte Basis ist die Entfernung der ersten beiden Kameras.
4. Erfasse zusätzliche, getrennt erhobene Strecken als **Kontrolle Gebäude** oder für ein gesondert aufgenommenes Anschlussdetail. Die Zielwerte liegen bei 20 bzw. 5 mm. Ein Vertauschen von A und B erzeugt keine zweite unabhängige Messung. Die Zuordnung kannst du über **Ändern** korrigieren oder mit **Lösen** aufheben.
5. Prüfe die Warnungen. Ergibt eine neue Berechnung einen Tiefensprung an einem Endpunkt, bleibt die betroffene Kontrolle mit **Sicht prüfen** sichtbar. Wiederhole die Messung vor Ort. Eine ungeeignete Skalierungsstrecke blockiert den Schritt, bis du sie korrigierst oder löst.
6. Über **Auswahl prüfen → Bildfolge übernehmen** legst du die Bildfolge, die Zuordnungen und das aktualisierte Feldbuch gemeinsam im Projekt ab. Speichere das Projekt. Mit **Strg+Z** kannst du die Übernahme einschließlich der Feldbucheinträge zurücknehmen.

**Bericht …** schreibt Messwerte, Kameraabweichungen, Bildortänderungen und den Stufenvergleich lokal in separate Dateien. Die Datei `Punkte-Meter.csv` gibt es erst mit Maßstab. Die Koordinaten liegen im ersten Kamerasystem mit X nach rechts, Y nach unten und Z nach vorne. Zur Überlagerung mit dem Gebäude braucht es zusätzlich einen räumlichen Bezug.

Die Kontrolle ist eine Hilfe für das Aufmaß. Kritische Maße für die Fertigung bleiben einzeln vor Ort zu bestätigen. Eine lückenhafte Serie, verdeckte Oberflächen und unbekannte Wandaufbauten lassen sich aus einem kleinen Bildfehler allein nicht beurteilen.
