# Aufnahmen am Fenster prüfen

Für diese Übung benötigst du das eingebaute **Wohnhaus mit Anbau** und die beiden kleinen synthetischen Sicherungen [Kontrollraum](../AUF-02/Referenz/Raum.kaufnahme) und [Musterfotos](../AUF-02/Referenz/Chromium-Probe.kaufnahme). Das gemeinsame **Beispielkennwort** lautet `Nur für die lokale Probe · 3941`. Verwende es ausschließlich für diese Beispiele.

## Vom Kontrollmaß zum Modell

1. Im Wohnhaus **Strg+Umschalt+S** drücken. Einen neuen Namen wie `Haus-Probe.kplan` und einen beschreibbaren, geschützten lokalen Ordner wählen.
2. **Strg+K** drücken, **#124** suchen und das Fenster wählen. Unter **Aufmaß → Aufnahmen … → Sicherung öffnen …** die Datei `Raum.kaufnahme` wählen. Das Beispielkennwort eingeben. **Vorschau öffnen** liest zunächst die Inhaltsliste.
3. **Orte** und **Maße** prüfen. Es gibt vier Strecken. Mit **Verwerfen** lässt sich die Vorschau ohne Modelländerung verlassen. Für den Rundgang **Belege übernehmen** wählen. Nach der Prüfung ist die Punktdatei als Original abrufbar.
4. Im Reiter **Maße** die Strecke **Li – Re** wählen. Die Bauteil-ID ist **124**. Vergleiche Fensterbreite, Kontrollmaß und Unsicherheit. Im unveränderten Beispiel stimmen 1.750 mm überein. Das Maß hat eine Unsicherheit von ±2 mm. Vor der Bestätigung sicherstellen, dass im Plan und vor Ort dieselben beiden Punkte gemeint sind.
5. Mit **Dem Bauteil zuordnen** wird eine Beobachtung im Feldbuch ergänzt. Die Fenstergeometrie ändert sich erst bei einer eigenen Planänderung. **Zum Feldbuch** zeigt die Messung. **Schließen** und **Strg+Z** nehmen nur diese Zuordnung zurück. Mit **Strg+Y** wiederholen und das Projekt speichern.
6. Über **Aufnahmen …** die Musterfotos genauso übernehmen. Unter **Dateien** das Bild **Ansicht Ost.png** auswählen und **Bild anzeigen** anklicken. Spätestens jetzt den Modellstand mit **Strg+S** speichern.

**NW – NO** dient zur Skalierung. Diese Strecke ist für die unabhängige Prüfung gesperrt. Die 910 mm zwischen **P1** und **P2** sind als Fertigungsmaß erfasst. Eine Zuordnung ersetzt keine Kontrolle vor Ort. Der erzeugte Raum mit 13.824 Punkten ist ein separates Prüfobjekt. Die Bezugslänge ist absichtlich passend zum Fenster gewählt. Die Beispielbilder zeigen ein gezeichnetes Haus.

## Wiederöffnen und sichern

Die Projektdatei und der gleichnamige Ordner mit der zusätzlichen Endung `.Daten` gehören zusammen. Darin liegen die Originale lesbar und nach ihrem SHA-256-Prüfwert benannt. Für eine vollständige Kopie im Programm **Strg+Umschalt+S** verwenden. Bei einer manuellen Sicherung beide Teile zusammen kopieren. Eine einzelne JSON-Datei reicht für Originalbelege nicht aus.

Beim Wiederöffnen prüft **Aufmaß → Aufnahmen …** die Originaldateien im Hintergrund. Bei einer fehlenden Datei bleibt der Plan bearbeitbar. Nur eine unveränderte, eigene Sicherung erneut öffnen und **Originale prüfen** wählen, um fehlende Dateien zu ergänzen. Ein vorhandener Beleg mit abweichendem Inhalt wird nicht überschrieben. In diesem Fall den fraglichen Stand samt Belegen separat sichern und eine intakte Projektkopie verwenden.

Die [mobile Erfassung](../../Mobil/Lesen.md) kann weitere Aufnahmeprojekte lokal erzeugen. Das Öffnen und Betrachten von Belegen ist noch kein Nachweis einer maßhaltigen Rekonstruktion aus Fotos oder Video.
