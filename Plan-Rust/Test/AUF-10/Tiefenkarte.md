# Aufmaß mit mehreren Blickrichtungen

Eine Eingangstür soll in einer vorhandenen Fassade verortet werden. Am Foto ist ihre Lage gut erkennbar. Für das Aufmaß braucht es zusätzlich verschiedene Kamerastandorte, einen Maßstab und eine getrennte Kontrolle. CAD zeigt hier, an welchen Bildstellen mehrere Sichtstrahlen dieselbe Fläche stützen. Die Beurteilung einer Fensterlaibung oder eines verdeckten Aufbaus bleibt offen.

## Tiefenkarte am Beispiel selbst prüfen

1. Im Wohnhaus **Aufmaß → Bildfolge → Bildbeispiel laden** wählen. Falls eine gespeicherte Serie geöffnet ist, führt **Neu** zu den Eingängen.
2. Unter **Raumtiefe → Geometrie berechnen** die Kameras und Punkte prüfen. Über **Ausgleich & Maße** zuerst **Spuren verfeinern**, danach **Jetzt ausgleichen**. Über **Testmaße laden** kommt ein Passmaß mit zwei getrennten Kontrollen hinzu. Die Beispielwerte gehören ausschließlich zur unveränderten synthetischen Serie.
3. Über **Zur Raumtiefe → Flächen** die mittlere Kamera wählen. In der Fotoreihe ist das **Bild 5**. Das genutzte Arbeitsbild hat 800 × 540 Pixel. Im Raster mit 4 Pixeln Abstand prüft CAD 27.000 Stellen. **Tiefen berechnen** starten. Mit **Stoppen** bleibt der vorangegangene Entwurf erhalten.
4. Eine belegte Stelle im Bild anklicken. Die angezeigte Tiefe ist der Abstand entlang der optischen Achse der gewählten Kamera. Ohne Passmaß entspricht eine Einheit der Strecke zwischen den ersten beiden Kameras. Ein Maß in Metern setzt einen Maßstab voraus. Die Maßkontrolle bleibt separat.
5. Mit **Gegenprobe** zwei weitere Tiefenkarten berechnen. Rechts die beiden Abweichungen prüfen. Ein Klick auf eine Bildnummer zeigt die Projektion in der anderen Aufnahme. Der türkise Kreis ist die erwartete Lage. Der gelbe Kreis markiert die zugeordnete Rasterstelle. Die Differenz ist für diese Kamera berechnet. Dieselbe Kamerabahn kann in sämtlichen Karten einen gemeinsamen Fehler enthalten.
6. **Zum Ausgangsbild** wählen. Mit dem Mausrad vergrößern und durch Ziehen verschieben. Ein Doppelklick zeigt die Übersicht. **Lücken** anklicken und auf eine unbelegte Stelle zeigen. Ein Klick nennt die Ursache und eine geeignete Ergänzung der Aufnahme.
7. Mit **Bericht …** eine lokale Kopie erzeugen. Unter **Auswahl prüfen → Bildfolge übernehmen** werden die neue Kamerabahn, die verwendeten Punktpaare, die Maßbelege, das Raster und die Prüfsumme gemeinsam vorgemerkt. Danach das Projekt speichern. Bei erneutem Öffnen über **Raumtiefe → Flächen → Nachrechnen** werden die Originale eingelesen und das Ergebnis mit dem gesicherten Stand verglichen.

Bei Änderungen der Bildauswahl, der Optik, der Punktpaare, der Spuren oder des Ausgleichs entfällt die bisherige Karte im Entwurf. Ein geändertes Passmaß ändert nur die Umrechnung in Meter. Mit **Lösen** lässt sich die Karte separat entfernen. Die Originalbelege bleiben erhalten. Die nächste neue Karte einer Bildserie ersetzt bei Übernahme die vorherige. Bei mehreren Ansichten für einen Bericht zuerst jede gewünschte Karte separat ausgeben.

## Was die Farben bedeuten

| Schalter | Aussage |
|---|---|
| Original oder Foto | Das für die Berechnung verwendete Arbeitsbild |
| Tiefe | Alle Treffer aus mindestens zwei weiteren Stützansichten. Warme Töne liegen näher, blaue weiter weg. |
| Gegenprobe oder Probe | In mindestens einer der beiden weiteren Karten liegen zwei passende Rasterstellen in der Umgebung. |
| Innen | Zusätzlich stützen Punkte rundum die Fläche. Ein unmittelbarer Farbwechsel sperrt die Stelle. |
| Lücken | Orange zeigt Kanten und mögliche Verdeckungen. Lila bezeichnet Probleme mit dem Blickwinkel, dem Umfeld oder den anderen Ansichten. Blau steht für Rand, Struktur oder fehlende Treffer. |

Ein engeres Raster reicht tiefer in strukturierte Bereiche, kostet Rechenzeit und kann zusätzliche falsche Treffer liefern. Glatte Putzflächen, Glanz, Fensterscheiben und bewegte Objekte erfordern weitere Aufnahmen oder separate Messungen. Im Arbeitsbild bleiben verdeckte Bereiche leer.

## Ergebnisse auf der Festplatte

- **Tiefenkarte.png** hat einen Bildpunkt pro Rasterstelle und einen transparenten Hintergrund. Farbwerte sind eine Lesehilfe. Für Zahlen die Messliste verwenden.
- **Tiefenpunkte.csv** enthält die Bildnummer, die Stelle im Arbeitsbild, den Punkt im ersten Kamerasystem, die Tiefe in der Bezugskamera, die Stützansichten und das Ergebnis der Gegenprobe. Bild und Zelle sind ab 1 nummeriert, Pixelmitten ab 0,5. **Luecken.csv** ergänzt die ausgelassenen Zellen.
- **Tiefenkarte.json** und **Gegenprobe.json** enthalten das Kameramodell, die lokale Tiefe, die Bildmaske, die Differenzen und den Bezug zur gesicherten Serie. Die technischen Indizes in den JSON-Listen beginnen bei 0.
- **Flaechenpunkte.ply** erscheint erst bei bekanntem Maßstab und ausreichend gestützten Punkten im Flächeninneren. Ursprung ist die erste Kamera. X zeigt nach rechts, Y nach unten und Z nach vorne. Die Datei enthält ausschließlich ausgewählte Punkte. Ihre Lage im Gebäude wird über [Übergänge](Uebergaenge.md) bestimmt.

Der ausgegebene Stand dient der überprüfbaren Rekonstruktion. Die Genauigkeit für ein vollständiges Aufmaß ist noch offen. Für Anschluss- und Fertigungsmaße sind eigene Aufnahmen und örtliche Kontrollen erforderlich.
