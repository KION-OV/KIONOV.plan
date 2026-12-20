# Aus Scanpunkten einen bearbeitbaren Raum zeichnen

**Aufmaß → Laserscans → Wohnung mit Nische → Punktwolke → Flächen → Flächen suchen → Raum ableiten**

Bei einem bereits gesicherten Scan öffnet die App den letzten Stand. Für die Übung zuerst eine neue, leere Zeichnung oder das unveränderte Beispiel **Wohnhaus mit Anbau** wählen. Das Wohnhaus zeigt auch, wie sich zwei weitere Räume auf einem beplanten Geschoss anordnen lassen. Die Übung enthält ausschließlich synthetische Messungen.

## Ein eigenes Aufmaß

1. **Laserscans** öffnen und als Bezug A eine lokale Datei wählen. E57, LAS, LAZ, PLY und XYZ verwenden den gleichen Bearbeitungsweg. Die Einheit vor dem Laden festlegen. Ein zweiter Standort B ist optional. Bei zwei Standorten zuerst die Zuordnung von B nach A berechnen. Die Raumableitung verwendet die Punkte von A. Wer die andere Aufnahme einzeln auswerten will, öffnet sie als A.
2. Unter **Lage** den Bezug zur Zeichnung klären. Ohne festen Bezug erscheint der Vorschlag neben der Zeichnung. Das ist eine frei gewählte Anordnung. Bei großem Rechtswert erst den Vermessungsbezug prüfen. Die Darstellung in der Punktwolke bleibt im Raum des Scans.
3. In der Punktwolke die Flächen suchen. Die Voreinstellung von 8 mm ist eine Suchdistanz. Sie ist keine Genauigkeitsaussage. Bei einem großen Scan vorher heranzoomen, den Detailaufbau abwarten und über **Ausschnitt** die tatsächlich geladenen Punkte im Bildbereich verwenden. Die Auswahl kann auch Punkte hinter anderen Oberflächen enthalten.
4. Über die Liste störende Flächen auswählen und **Verwerfen** drücken. **Einbeziehen** nimmt sie wieder auf. **Raum ableiten** benötigt wenigstens zwei zusammenhängende Wandflächen. Unpassende Messfelder bleiben im Scan. Die Einzelpunktmethode **Drei Punkte** liefert nur eine einzelne Ebene und erzeugt keinen geschlossenen Raum.

## Den Vorschlag anpassen

**Grundriss** zeigt die gemessene Innenseite und die daraus abgeleitete Modellachse. Eine Wand oder ihre Nummer auswählen. Für die Vorschläge sind zunächst 240 mm Wandstärke eingestellt. Eine einzelne Messfläche gibt die Dicke und den Baustoff nicht her. Die Achsen treffen sich auch bei unterschiedlichen Wandstärken im Schnitt der versetzten Geraden. **Anfang ΔX** und **Anfang ΔY** verschieben die gemeinsame Innenecke. Die angrenzende Wand passt sich an. Ein offener Wandzug erhält keine fiktiven Nachbarwände.

**Wandansicht** zeigt die Originalpunkte der ausgewählten Fläche. Die Zeigerposition am Punkt liefert die Quellnummer. **Fenster** oder **Tür** erzeugt ein bearbeitbares Objekt mit Wandbezug. Bei **Verdeckt** und **Ungeklärt** bleibt die Wand geschlossen und die Stelle im Beleg erhalten. Für eine eigene Lücke **Zwei Ecken setzen** wählen und in der Wandansicht zwei gegenüberliegende Ecken anklicken. Die Klasse anschließend selbst wählen. Die Eingaben für Abstand, Breite, Brüstung und Höhe bleiben änderbar. Rot markierte Punkte liegen rechnerisch in der Öffnung oder über der angenommenen Wandhöhe. Ein Punkt im Ausschnitt kann unter anderem auf eine unpassende Öffnung oder einen verdeckten Rand hinweisen. Vor Ort prüfen.

**Lage** zeigt die Bereiche zusammen mit der aktuellen Zeichnung. Im schmalen Fenster wechseln **Bild** und **Maße**. Die Auswahl **Aufnehmen** gilt pro Bereich. Drehung und Verschiebung betreffen alle Bereiche derselben Ableitung. Die Z-Höhe muss zum gewählten Geschoss passen. Andernfalls den betreffenden Raum zurückstellen, die Geschosshöhe prüfen oder bewusst eine eigene Zuordnung einstellen. Die Ausgangswerte des Scans bleiben erhalten. Bei geschlossener Kontur sind separate Boden- und Deckenplatten möglich. Die Dicke wird angenommen. Die Unterseite der oberen Platte folgt der eingestellten lichten Höhe. Raumabschluss und Höhen am Anschluss zu anderen Bauteilen separat prüfen.

## Am Beispiel nachvollziehen

Die Übung enthält ein achtseitiges Atelier mit einer Nische und einen viereckigen Flur. Die lichten Höhen sind 2,85 und 2,55 m. An der langen Wand im Atelier liegt ein Fenster. Die aus dem groben Raster abgeleitete Öffnung hat rund 2.113 mm Breite und 1.203 mm Höhe. Die separat vorgegebenen Übungswerte sind 2.100 mm Breite, 1.250 mm Höhe und 850 mm Brüstung. Die niedrig begrenzte Lücke an der Seitenwand ist absichtlich verdeckt. Das bodengleiche Feld ist eine Tür. Im Flur liegt ein zweites Fenster. An echten Daten gibt es diese Vorgaben nur nach einer geeigneten zusätzlichen Messung.

**Änderungen prüfen** zeigt alle gewählten Bauteile, die Maßänderungen, Annahmen und die Anpassung an die verwendeten Punkte. **Korrigieren** führt zum selben Entwurf zurück. Das Projekt bei Bedarf zuerst als `.kplan` sichern. Erst nach Prüfung von Innenseite, Lage und Annahmen **Bestand übernehmen** wählen. Der Vorgang liest die verwendeten Punkte nochmals aus der Originaldatei. Original und Kachel müssen übereinstimmen. Anschließend die Zeichnung speichern. Der Medienordner gehört zur Projektdatei.

## Nach einer manuellen Änderung

Die Wand oder das Fenster wählen. In **Quellen am Bauteil → Mit Scan prüfen** gelangt man zurück zu den Messpunkten. Ein zweiter Weg führt über **Aufmaß → Laserscans → Gespeichert → Scanvergleich**. Der Vergleich prüft das Original einschließlich SHA-256, zeigt den früheren Einbau, das heutige Modell und die von einer Maßänderung betroffenen Kanten. **Bericht …** erzeugt eine CSV-Liste und einen maschinenlesbaren Beleg mit Quellnummern. Diese Dateien können sensible Koordinaten und Ortsangaben enthalten. Sie bleiben im selbst gewählten Ordner.

**Strg+Z** nimmt die Übernahme als Ganzes zurück. Bereits gespeicherte Originale werden dabei nicht gelöscht. Ein veränderter oder fehlender Medienbestand verhindert einen bestätigten Vergleich. Die Genauigkeit muss mit separaten Messungen in der [Maßkontrolle](../AUF-16/Masskontrolle.md) geprüft werden.

## Aktueller Geltungsbereich

Die Ableitung arbeitet mit bis zu 98.304 ausgewählten Punkten und 24 Ebenen. Sie erwartet aufrechte, überwiegend ebene Wände in einem System mit Z nach oben. Ein einziger Scan muss die zu modellierenden Flächen hinreichend erfassen. Wände sind lotrechte Vereinfachungen der gemessenen Fläche am Fußpunkt. Die Schiefstellung bleibt im Beleg sichtbar. Bei offenen Ketten muss die angenommene Innenseite besonders sorgfältig geprüft werden. Der Automatik fehlen eine verlässliche Unterscheidung von Lücken und Verdeckungen sowie die gemeinsame Modellierung derselben Trennwand aus Innen- und Außenscans. Überlappungen mit bestehenden Bauteilen, Geschossplatten und Nachbarräumen fachlich prüfen. Die Übung legt keine neuen Material- oder Tragwerksnachweise an.

[Technische Gegenprobe](Pruefbericht.md) · [Messflächen](../AUF-11/Flaechen.md) · [Kontrollmessungen](../AUF-16/Masskontrolle.md)
