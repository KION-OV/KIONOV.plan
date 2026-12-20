# Gemeinsame Wandtypen und eigene Details

**Im Grundriss eine Wand wählen → Strg+K → Bauteiltypen → Gemeinsamer Wandaufbau**  
Die gleiche Funktion steht unter **Bibliothek → Bauteiltypen** zur Verfügung. Beim schmalen Fenster wechseln **Typ & Maße** und **Bauteile zuordnen** zwischen Eingabe und Zuordnung. Beide Bereiche lassen sich unabhängig scrollen.

## Erste Änderung am Wohnhaus

1. Im unveränderten Wohnhaus mit Anbau über **Strg+K** nach `#122` suchen und den Treffer wählen. Öffne **Bauteiltypen**. Für einen neuen Typ sind auch freie Wände mit gleichen Maßen vorausgewählt. Prüfe die Liste über alle Geschosse.
2. Benenne den Typ und aktiviere **Gemeinsamer Wandaufbau**. Die farbige Skizze läuft von außen nach innen. Die Dicke ergibt sich aus Außenputz, Dämmung, Tragschicht und Innenputz. Das System der Tragschicht und der Dämmstoff sind getrennt wählbar.
3. Scrolle zur Einbaulage der Fenster. Die Einrückung bezieht sich auf die fertige Außenseite. Eigene Fensterdetails behalten ihre Lage, Fuge und Überdämmung.
4. Eine Wand soll ihre eigene Konstruktion behalten. Klicke in ihrer Zeile auf die türkis gesetzte Dicke. **Eigener Aufbau** schützt den Stand vor der Typänderung. Für die Höhe funktioniert das getrennt. Löse den Haken **neben dem Maß**, um zum Typwert zurückzukehren. Der Haken am Bauteil links ordnet die ganze Wand zu oder löst sie.
5. Unten siehst du die Zahl der betroffenen Wände, Geschosse, Ausnahmen sowie die Änderungen von Nettofläche und Volumen. Bei einem Konflikt bleibt die Übernahme gesperrt. Mit **Stand neu laden** verwirfst du die Eingaben in dieser Vorschau.
6. **Typ übernehmen** ändert das Projekt. **Strg+Z** nimmt die komplette Änderung zurück. Speichere eine eigene KPLAN-Datei, wenn du den Versuch behalten möchtest.

## Ein Detail auf mehrere Wände übertragen

Wähle die Ausgangswand und öffne das Wanddetail. Ändere unter **Aufbau** den Dämmstoff und die Schichtstärken. Für den lokalen Agenten kannst du denselben Auftrag in eigenen Worten eingeben.

> Wähle Brettsperrholz als Tragschicht mit 185 mm und Holzfaser als Dämmung mit 195 mm. Der Putz beiderseits bleibt gleich. Die Gesamtstärke darf sich ändern.

Unter **Prüfung** führt **Als Wandtyp prüfen** vom Vorschlag in die gemeinsame Vorschau. Die Funktion erscheint für Änderungen am Wandaufbau. Änderungen an Boden oder Sockel werden separat bearbeitet. Eine geschützte Einzelwand bleibt vor einer Änderung des gesamten Typs geschützt. Verwende als Ausgangswand ein Bauteil ohne lokale Ausnahme am Aufbau.

In der Typvorschau siehst du Ausgangswand, bisherigen und neuen Baustoff sowie Gesamtstärke. **Auftrag und Änderungen** zeigt auch Änderungen gegenüber der KI. Wähle die betroffenen Wände, korrigiere die Werte und prüfe unten die Auswirkungen. **Zum Detail** bewahrt den bisherigen Einzelentwurf. Dort kannst du ihn verwerfen. Nach **Typ übernehmen** zeigt der Verlauf der Ausgangswand die Übernahme, abweichende Werte und die zugeordneten Wände.

Dieses Werkzeug nutzt den lokalen Detailagenten. Die persönliche ChatGPT-Anmeldung und die geprüften Kontoaufträge für den Grundriss haben einen eigenen Zugang über **KI und Konto**.

## Fertiges Prüfbeispiel

Öffne über **Datei** die Kopie des Hauses mit Wandtyp (`0.9.7/Wandtypen.kplan`, lokal). Sie enthält vier gespeicherte Stände. Das Beispiel zeigt genau die baulichen Ausnahmen, die bei einer pauschalen Änderung leicht verloren gehen.

| Objekt | Zustand nach dem Typwechsel |
|---|---|
| W-01, W-37 und W-73 | Gleicher Aufbau auf drei Ebenen mit 3.000, 2.750 und 2.550 mm Wandhöhe |
| W-121 | Eigener Aufbau aus Stahlbeton mit 360 mm Gesamtstärke |
| W-122 und W-123 | 15 mm Außenputz, 195 mm Holzfaser, 185 mm Brettsperrholz, 15 mm Innenputz |
| F-124 | Fensterlage der abweichenden Wand mit 115 mm Einrückung, 12 mm Fuge und 27 mm Überdämmung |
| F-125 | Eigenes Fensterdetail mit 94 mm Einrückung, 19 mm Fuge und 26 mm Überdämmung |

### Wirkung auf die Planung

Die Wandachse bleibt an ihrem Ort. Auf beiden Seiten verschiebt sich die fertige Fläche mit der halben Dickenänderung. Für die Beurteilung einer Raumgröße zählt die verbleibende lichte Fläche. Die Vorschau berechnet dagegen die Nettofläche entlang der Wandachse nach Abzug der Öffnungen. Materialmengen enthalten weitere Anschlüsse und können abweichen.

Die fünf Systeme heißen Mauerwerk, Stahlbeton, Brettsperrholz, Stahlständer und Holz-Beton-Verbund. Bei Ständern und Verbund beschreibt das angezeigte Kernvolumen die **Systemabmessung einschließlich Zwischenräumen**. Für die Bestellung von Profilen, Verbindungsmitteln oder Einzelmaterialien braucht es eine weitere Aufteilung. Eine Bauteilvorlage belegt weder Bestandsmaterial noch Tragfähigkeit.

Die mitgelieferten Schichten sind ein vierlagiger Arbeitsstand für gerade Wände. Freie Schichtenanzahl, geprüfte Materialkennwerte, gekrümmte Bauteile und Bemessung gehören zu weiteren Arbeitspaketen.
