# Arbeitsschritte prüfen und zurücknehmen

Öffne das Beispielwohnhaus. Springe mit **Strg+K → #125** zum Fenster des Anbaus. Verschiebe das Fenster längs der Wand um 125 mm und öffne **Datei → Änderungsverlauf**. Auch die Suche nach **Verlauf** führt dorthin.

## Fenster über zwei Geschosse versetzen

Öffne das unveränderte Wohnhaus mit Anbau. **Strg+K → Öffnungen versetzen** öffnet die Tabelle. Der Befehl steht auch im **Änderungsverlauf**. Eine vorher gewählte Tür oder ein Fenster steht bereits in der ersten Zeile.

1. Wähle **#125** im Erdgeschoss. Gib im Feld **Versatz mm** den Wert **125** ein. Mit **Weitere Öffnung** eine Zeile für **#57** im Obergeschoss ergänzen. Dort **175** eintragen. Du kannst die Bauteilnummer in der Spalte **Nummer** eingeben oder den Eintrag aus der Liste wählen. Leere die Nummer, um die Filterung der Liste aufzuheben.
2. Prüfe die Achsmaße. Ein positives Maß folgt der Wand vom Anfang zum Ende. Die zweite Wand ist anders herum gezeichnet. Dadurch fällt beim zweiten Fenster die X-Koordinate, obwohl sein Achsmaß zunimmt.
3. **Versatz prüfen** berechnet den gemeinsamen Stand. Bei einer Kollision oder einem fehlenden Wandbezug bleibt die Zeichnung unverändert. **Korrigieren** führt zu deiner Liste zurück. Nimm das Häkchen vor einer Zeile weg, wenn dieses Fenster bleiben soll. Prüfe die verbleibenden Änderungen erneut.
4. **Gemeinsam übernehmen** verschiebt alle ausgewählten Bauteile in einem Schritt. **Abbrechen** verwirft den Entwurf.

![Achslage je Geschoss](../Fenster/0.9.9/1280/Versatz.png)

Statt die Zeilen einzeln auszufüllen, kannst du unter **Auftrag eingeben** die Anweisung tippen oder diktieren. Kontrolliere die Transkription und wähle **Zeilen einsetzen**. **Beispieltext** setzt die Anweisung für das Wohnhaus ein.

> Versetze Fenster 125 um 125 mm zum Wandende und Fenster 57 um 175 mm zum Wandende.

Für jede Öffnung sind Nummer, Maß, Einheit und Richtung nötig. Auch „Fenster 125 um 12,5 cm zum Wandanfang“ und „Sposta la finestra 57 di 175 mm verso fine parete“ funktionieren. Die App wertet diese klar formulierten Anweisungen lokal nach festen Regeln aus. Wenn du bereits Werte eingetragen hast, fragt sie vor dem Ersetzen nach. Maximal 80 Zeilen je Auftrag. Ein negativer Versatz führt zum Wandanfang. Prüfe bei knappen Leibungen das Detail zusätzlich.

![Vorschau der gemeinsamen Änderung](../Fenster/0.9.9/1280/Versatzpruefung.png)

## Was im Verlauf steht

![Zwei Fenster im selben Arbeitsschritt](../Fenster/0.9.9/1280/Verlauf.png)

In der Liste steht die neueste Änderung oben. Bei schmalem Fenster wechselst du mit **Schritte** und **Änderungen** zwischen der Übersicht und dem einzelnen Auftrag. Bei einer verschobenen Öffnung zeigen die Linien den Weg vom ursprünglichen zum neuen Ort. Die Werte darunter beziehen sich auf die tatsächlichen Endpunkte des Bauteils. Auch ein Fenster unveränderter Breite kann eine andere Lage haben. Einzelne geänderte Schichten, Fensteranschlüsse, Preise, Baukörper und Geschosshöhen haben eigene Zeilen. Längere Werte lassen sich mit der Maus vollständig einblenden. Bei weiteren Fachbereichen nennt die Leiste den geänderten Bereich.

- **Schritt zurücknehmen** führt alle Änderungen des Schritts zusammen zurück. Bei einem gemeinsamen Auftrag über zwei Geschosse betrifft das beide Fenster. Der Wechsel zwischen Geschossen ist selbst kein neuer Schritt.
- **Schritt wiederholen** stellt den zurückgenommenen Stand wieder her. Sobald du an der Stelle eine andere Änderung ausführst, entfällt die bisherige Wiederholung. Der neue Stand bekommt eine eigene Nummer.
- **Zum Plan** schließt den Verlauf. Du kannst weiterhin **Strg+Z** und **Strg+Y** im Plan verwenden.

Ein älterer Eintrag lässt sich ansehen. Um ihn zurückzunehmen, gehe Schritt für Schritt bis zu diesem Eintrag zurück. Ein offener Modellvorschlag oder ein zwischenzeitlich geänderter betroffener Wert kann die Übernahme sperren.

Der Verlauf behält höchstens 100 Schritte der geöffneten Sitzung. Der Revisionsstand der gespeicherten Projektdatei wird separat geführt. Nach dem Öffnen einer Datei beginnt eine neue Sitzung. Mitgelieferte Beispiele immer an einer Arbeitskopie ausprobieren.
