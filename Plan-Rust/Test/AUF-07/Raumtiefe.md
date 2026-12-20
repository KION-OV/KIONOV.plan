# Raumtiefe aus Bildfolgen

**Aufmaß → Bildfolge → Bildbeispiel laden → Raumtiefe → Geometrie berechnen**

Nach der Bildprüfung kannst du die Kameraorte und die erkannten Raumpunkte in einer gemeinsamen 3D-Ansicht untersuchen. Für eine eigene Serie wählst du zuerst unter **Optik** im Projekt das [passende Kameraprofil](../AUF-05/Kamera.md). Alle genutzten Aufnahmen brauchen dasselbe Profil, dieselbe Bildgröße und einen echten Standortwechsel. Bilder aus einer Drehung um einen festen Standort, eine praktisch flache Zuordnung und eine unterbrochene Folge liefern keinen verlässlichen räumlichen Anschluss. Das betroffene Bildpaar erscheint in der Meldung.

## Einen Punkt bis zum Foto verfolgen

1. Im 3D-Bild dreht Ziehen die Ansicht. Das Mausrad vergrößert am Mauszeiger. Umschalt und Ziehen verschiebt. **Von oben** und **Schräg** richten die Ansicht neu aus.
2. Wähle einen Punkt. Die Linien verbinden ihn mit den Aufnahmen, in denen er gefunden wurde. Die Nummern entsprechen den Eingangsaufnahmen, auch wenn Bilder fehlen. Die Pfeile am Foto wechseln die Sicht auf denselben Punkt. Die Markierung zeigt die Fundstelle im zugehörigen Bild.
3. **Zum Bildpaar** öffnet die konkrete Zuordnung. Prüfe, ob beide Bilder wirklich denselben Ort zeigen, etwa dieselbe Fensterecke. **Punkt verwerfen** oder **Punkt wieder aufnehmen** korrigiert die Arbeitskopie. Das erfordert eine neue Berechnung. Dasselbe gilt für eine geänderte Bildauswahl oder ein anderes Objektiv.
4. **Raumtiefe entfernen** löst die berechneten Punkte und Kameraorte aus der Arbeitskopie. Bilder, Optik und Bildpaare bleiben erhalten. Die Freigabe benennt den bisherigen und den geplanten Stand. **Zum Aufmaß** erlaubt das Verwerfen des Entwurfs.
5. Über **Auswahl prüfen → Bildfolge übernehmen** und anschließendes Speichern im KPLAN-Projekt werden Kameraorte, Bildbezüge und Messpunkte gemeinsam gesichert. Ein neues Projekt fordert zuerst zur Wahl eines Speicherorts auf. Die Originale verbleiben im zugehörigen Datenordner. Die Änderung ist gemeinsam rückgängig zu machen. **Gespeichert** öffnet eine ältere, andere Serie.

## Was bedeutet die Farbe?

Türkis markiert Punkte aus mindestens drei Bildern ohne erkannten Konflikt. Blau-grau kennzeichnet Punkte mit beschränkter geometrischer Stützung, überwiegend aus zwei Bildern. Ocker zeigt Tiefensprünge oder widersprüchliche Sichtlinien. Ein Ring hebt die Auswahl hervor. **Ohne Warnung** filtert die Anzeige. Eine geringe Bildabweichung allein belegt die Tiefe nicht. Das gilt besonders an Kanten, gleichförmigen Fenstern, Glas und bei kleinem Winkel zwischen den Sichtstrahlen.

Das erste Kamerazentrum ist der Ursprung. In der ersten Kamera läuft X nach rechts, Y nach unten und Z nach vorne. Der Abstand zur zweiten verwendeten Kamera ist eins. Solange die maßstäbliche Zuordnung fehlt, haben die Zahlen keine Einheit in Metern. Die Bildabweichung wird in Pixeln des Arbeitsbildes nach der rechnerischen Entzerrung angegeben.

## Bericht

**Bericht …** legt eine neue lokale Ausgabe an. Die [Dateien der Bildprüfung](../AUF-06/Bildfolge.md) bleiben erhalten. Zusätzlich enthalten `Kameras-relativ.csv` die Kameraorte und Bildfehler, `Punkte-relativ.csv` die räumlichen Punkte und Sichtqualität, `Beobachtungen.csv` die Bildkoordinaten pro Sicht und `Ausschluesse.csv` die abgelehnten Paarungen. `Raumtiefe.json` enthält die vollständige Lösung mit Quellkennung, Rotation und Bezug. Sehr große Wolken können in der Vorschau ausgedünnt erscheinen. Der Bericht enthält alle berechneten Punkte. Es erfolgt keine Übertragung an einen KI-Dienst.

[Versuch und Grenzen](Pruefbericht.md) · [Bildauswahl](../AUF-06/Bildfolge.md) · [Laserscans](../AUF-09/Laserscans.md)
