# Zweiflügelige Fenster planen

**Einstieg**  Beim Wohnhaus mit Fensterfamilie (`../../KIONOV-Fenster.cmd`, lokal) unter **Strg+K → Fensterfamilien** starten. Im bereits offenen Haus kannst du auch ein Fenster markieren und **Fensterfamilien** in den Eigenschaften wählen.

## Ein Fenster von Hand einstellen

1. Im Erdgeschoss über **Strg+K → #125** das breite Fenster rechts am Anbau wählen. Der Dialog zeigt die Öffnung mit Bezug zur Wandachse von A nach B. **A** ist die Seite am Wandanfang. Prüfe deshalb die Blickrichtung vor der Festlegung des Gehflügels.
2. Unter **Profil** die sichtbare Breite des äußeren Rahmens, den Stulp und den linken Glasanteil einstellen. Der farbige Griff verschiebt den Stulp direkt im Bild. Ein Doppelklick stellt gleich breite Glasfelder her. Gehflügel und Standflügel sind im Bild beschriftet.
3. **Fenster** zeigt, an welchen Öffnungen die Familie verwendet wird. Vorhandene Rohmaße können bei gleichem Profil verschieden sein. Unter **Grenzmaße** legst du die zulässigen Größen und die kleinste freie Glasfläche in Breite und Höhe fest. Die wirksame Montagefuge stammt aus dem jeweiligen Anschlussdetail.
4. Über **Änderungen prüfen** die Betroffenen, ihre bisherigen und neuen Öffnungsmaße, die Teilung und das verbleibende Glas kontrollieren. Zum Vergleich zwischen **Bisher** und **Vorschau** wechseln. Auf schmalen Bildschirmen wechselst du mit **Ansicht** und **Einstellen** zwischen Bild und Eingaben.
5. Mit **Bearbeiten** anpassen oder in der Vorschau **Ins Haus übernehmen**. **Strg+Z** nimmt den Vorgang im Projekt gemeinsam zurück.

| Maßbezug | Wirkung |
| --- | --- |
| Eigene Maße | Breite, Höhe und Brüstung bleiben am einzelnen Fenster. Rahmen und Teilung folgen der Familie. |
| Typ mit Ausnahmen | Bestehende individuelle Abweichungen bleiben erhalten. Die übrigen Maße folgen der Vorlage. |
| Alle Typmaße | Die drei Maße kommen aus der Vorlage. Die bisherige Größenabweichung entfällt. |

Wenn die Vorgabe im Profil von der Breite im Bild abweicht, kontrolliere zuerst den Maßbezug des angezeigten Fensters. In der Übung folgt **#124** dem Typmaß. **#125** behält seine eigenen 2.800 mm.

## Mit einem Auftrag beginnen

Unter **KI-Auftrag** einen Satz eingeben oder diktieren und das Transkript prüfen. Zum Beispiel

> Für die beiden Fenster soll der linke Flügel aktiv sein. Die sichtbare Breite in der Mitte soll 10 cm betragen, der äußere Rand jeweils 7,5 cm. Links möchte ich 55 Prozent der freien Glasbreite.

- **Lokale KI beauftragen** übergibt den Text und die erkannten Maßangaben an das eingerichtete lokale Sprachmodell. Es ordnet die Nummern den Feldern zu. Die Umrechnung und die Berechnung der Glaslichten führt der Rust-Kern aus.
- **ChatGPT-Freigabe prüfen** öffnet die gesonderte Prüfung des Textes und der Modellanweisungen. Eine persönliche Anmeldung und die ausdrückliche Freigabe im Konto sind erforderlich. Vertrauliche Projektdaten im Auftragstext vermeiden.
- **Direkt zuordnen** liest eine kurze beschriftete Maßangabe ohne KI, etwa „Stulp 100 mm, Rahmen 75 mm, Teilung links 55 %, Gehflügel links“.

Prüfe die Zuordnung und wähle **Verwerfen** oder **In den Entwurf**. Im Entwurf lassen sich alle Maße weiter verändern. Ein geänderter Stulp steht in der Projektprüfung neben dem ursprünglichen Vorschlag. Das Modell wird erst bei **Ins Haus übernehmen** verändert.

## Eine Familie in einem zweiten Haus einsetzen

**Büro → Im Büro sichern** legt nach Prüfung einen eigenständigen Stand als `.kfenster` im angezeigten lokalen Ordner ab. Im zweiten Haus über **Büro → Vorlagen anzeigen** denselben Stand auswählen oder eine eigene **Datei öffnen …**. Erst die Auswahl der betroffenen Fenster und die Projektprüfung machen daraus eine Modelländerung.

Jedes Haus speichert seine verwendete Version mit den Werten. Änderungen der Büroablage oder eine unterbrochene Verbindung zu diesem Ordner aktualisieren kein Haus von selbst. **Als neue Variante** beginnt eine eigene Folge. Ein widersprüchlicher Stand derselben Folge wird zurückgewiesen. Die Prüfsumme dient der Erkennung von Änderungen. Eine Hersteller- oder Bürofreigabe erfordert einen eigenen Nachweis.

## Welches Maß im Plan steht

Die lichte Gesamtbreite ist die Rohbaubreite abzüglich zweier Montagefugen, zweier sichtbarer Rahmenbreiten und des Stulps. Der linke Anteil bezieht sich auf diese lichte Gesamtbreite. Die Fensterliste weist die beiden Glasbreiten, Glashöhe und Fläche gesondert aus. Der Wandabzug bleibt die Rohbauöffnung. Der Aufbau der Wand bestimmt die Lage des Rahmens. Eine Drehung der Zeichenrichtung des Fensters vertauscht die A- und B-Seite der Wand nicht.

Die Maße sind Entwurfsmaße. Flügelprofile, Beschläge, Befestigung, Abdichtung, Wärme- und Schallschutz sind für eine konkrete Bestellung separat zu belegen. Die aktuelle Familie deckt zweiflügelige Fenster mit vertikaler Teilung ab.
