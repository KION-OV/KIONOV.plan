# In der Punktwolke messen

**Aufmaß → Laserscans → Beispiel laden → Punktwolke** öffnet den synthetischen Raum. Für eigene Daten wählst du zuerst den Scan und die Einheit. Die Beispiele benötigen kein Konto und laufen offline.

1. Wähle **Scan A** oder **Scan B**. Die beiden Anzeigen beziehen sich auf die jeweiligen lokalen Messkoordinaten. Für den Vergleich zweier Standorte zurück zum Scanvergleich gehen und die Stationen einpassen.
2. Drehe die Wolke mit der linken Maustaste. Mit Umschalt und Ziehen verschiebst du die Ansicht. Zum Vergrößern das Mausrad über der gewünschten Stelle drehen. **Vorne**, **Oben** und **Übersicht** setzen die Ansicht zurück.
3. Sobald die Bewegung endet, lädt die Anwendung zusätzliche Punkte rund um den Ausschnitt. Bei langen Scans zeigt eine kleine Anzeige, wie viele Kacheln für die Ansicht bereits eingetroffen sind. Für ein Detail näher herangehen, bis sich die gewünschten Messpunkte einzeln treffen lassen.
4. Klicke auf den ersten und den zweiten Messpunkt. Die beiden Marken **A** und **B** bleiben beim Drehen am gewählten Punkt. In der Zeile darunter stehen das räumliche Maß, die horizontale Entfernung im Grundriss und die vorzeichenbehaftete Höhendifferenz entlang der lokalen Z-Achse. Bewege die Maus über die Quellnummer, um alle Koordinaten und die Station zu sehen.
5. **CSV …** speichert die beiden Originalpunkte, das Maß, die Höhendifferenz und die Prüfsumme des Scans in einem eigenen Ordner. **Maß löschen** entfernt die Auswahl. Ein dritter Messpunkt beginnt ein neues Maß. **Zum Scanvergleich** beendet diese Ansicht.

Die Punktnummer bezieht sich auf den Datensatz in der Aufnahme. Das Messen verwendet die eingelesenen Koordinaten in doppelter Genauigkeit. Ein freier Bereich zwischen zwei Messpunkten erzeugt keinen erfundenen Punkt. Die Zahl der Nachkommastellen ist keine Aussage über die Genauigkeit des Aufnahmegeräts. Kritische Maße vor Ort kontrollieren.

## Was lokal gespeichert wird

Beim ersten Öffnen bereitet die Anwendung die Messdaten im Hintergrund räumlich auf. Ein Abbruch lässt vorherige Daten intakt. Im Unterordner `Scans` der lokalen Arbeitsstände liegt anschließend die Datei `.kpc`. Sie enthält Messpunkte und kann sensible Gebäudedaten enthalten. Halte den Ordner auf dem geschützten Arbeitsplatz. Das Projekt verwendet weiterhin die Quelldatei mit ihrer Prüfsumme. Die Darstellung lässt sich daraus neu aufbauen.

Bei einem beschädigten Verzeichnis oder einer fehlerhaften Kachel **Neu aufbauen** wählen. Hat sich das Original verändert, den Scan neu laden und den neuen Stand prüfen. Auf einem Rechner ohne aktiven GPU-Pfad wird eine kleinere Auswahl angezeigt. Das 100-Millionen-Punkte-Ziel wurde am Windows-GPU-Pfad geprüft.
