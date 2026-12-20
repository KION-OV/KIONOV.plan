# Bestand aus Messflächen ablesen

**Aufmaß → Laserscans → Schräger Eckraum → Punktwolke → Flächen → Flächen suchen**

Die Beispielwolke enthält einen Boden und zwei Wände mit einer unregelmäßigen Ecke. Eine Wand neigt sich nach innen. Im Bereich der Öffnung fehlen Messwerte. Für eigene Messungen öffnest du den [Laserscan](../AUF-09/Laserscans.md) und wechselst zur [Punktwolke](../GPU-06/Punktwolke.md).

## Zwei Wege zur selben Ebene

- **Automatisch** sucht getrennte, zusammenhängende Flächen. In der Ergebnisliste oder mit einem Klick auf einen zugehörigen Messpunkt wählst du die Fläche aus.
- **Drei Punkte** legt die Ausgangsebene über drei direkt gewählte Messpunkte fest. Auf derselben Fläche möglichst weit auseinanderliegende Punkte wählen. Eine Markierung durch erneutes Anklicken lösen. **Ebene bestimmen** verfeinert die Lage mit den umliegenden Punkten. Punkte auf einer Geraden oder ohne ausreichende Nachbarschaft reichen nicht aus.

Der Abstand in Millimetern ist die größte zulässige Entfernung von der Ebene. Zu enge Grenzen verwerfen raue Bereiche. Zu große Grenzen können nahe Flächen zusammenfassen. Die Beispielsuche nutzt 8 mm. Der Wert ist kein Genauigkeitsversprechen.

Ohne **Ausschnitt** dient die Übersicht des gesamten Scans zur Prüfung. Mit **Ausschnitt** geht die zum Start sichtbare Projektion mit den bereits verfügbaren Kacheln in den Rechenlauf ein, auch hinter vorderen Punkten. Höchstens 98.304 Messungen und zehn Flächen werden pro Suche verarbeitet. Zoome vor der Suche an den Anschluss heran und warte auf die Verfeinerung. Mit der neuen Kameraansicht kannst du denselben Befund aus anderer Richtung überprüfen. Eine neue Suche setzt den Ausschnitt neu.

## Den Befund lesen

Das farbige Raster markiert gestützte Bereiche. Leere Bereiche bleiben unbekannt. Die Kanten begrenzen das gemeinsam gestützte Feld. Beim Winkel zählt die Lage der tatsächlich belegten Wandseiten. Das Modell erzwingt keinen rechten Winkel. Die zweite Winkelangabe ist die Neigung der gewählten Ebene gegen die Horizontale.

**Messfeld** bezeichnet die Ausdehnung in den beiden Ebenenachsen. Öffnungen können darin enthalten sein. Eine senkrechte Raumhöhe braucht eigene Bezugspunkte oben und unten. Wenn drei Flächen einen Eckpunkt mit nahen Stützpunkten ergeben, kennzeichnet CAD den geometrisch abgeleiteten Übergang. Der Abstand zur nächsten gestützten Höhe bleibt getrennt. Ungeklärte Abmessungen vor Ort kontrollieren.

**Verwerfen** schließt eine Fläche und alle zugehörigen Kanten und Eckpunkte aus der Ausgabe aus. **Einbeziehen** nimmt sie wieder auf. **Befund speichern …** schreibt Messwerte mit ursprünglicher Punktnummer und Prüfsumme, Lage der Messflächen, Schnittkanten, abgeleitete Eckpunkte und ihre nächsten Stützpunkte als CSV und JSON. **Zur Messung** führt zur unabhängigen Einzelmessung. Es entsteht keine automatische Änderung am Gebäudemodell.

[Prüfung und Grenzen](Pruefbericht.md) · [Punkte messen](../GPU-06/Punktwolke.md)
