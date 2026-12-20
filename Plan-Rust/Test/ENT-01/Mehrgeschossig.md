# H1 · Den Grundriss zum Wohnhaus ausbauen

1. Einen [Erdgeschossentwurf](Entwurf.md) mit unveränderter Entwurfsplatte öffnen. Alternativ einen neuen Entwurf aus der H1-Skizze und dem Raumprogramm übernehmen.
2. In der Architekturansicht neben der Geschossanzeige **Haus aufbauen** wählen. Die Vorschau zeigt Höhen und Objektzahlen. Abbrechen durch Klicken außerhalb des Menüs.
3. Die lichten Höhen für Keller und Obergeschoss in Metern, die Dachneigung in Grad und den Überstand in Metern einstellen. Bei Bedarf die Firstrichtung um 90° drehen.
4. **Haus als einen Schritt übernehmen** erzeugt die neuen Geschosse und das Dach. Mit der Geschossauswahl in den jeweiligen Grundriss wechseln. Eine Änderung am Obergeschoss verändert die entsprechenden EG-Fenster nicht.
5. Über **Datei → Speichern unter** ein eigenes Projekt anlegen. Direkt nach dem Aufbau nimmt Strg+Z den gesamten Aufbau wieder zurück.

## Höhen am Beispiel

| Bezug | Relativ zum EG | Höhe im lokalen System H1 |
|---|---:|---:|
| Fertigfußboden Keller | −2,88 m | 637,12 m |
| Fertigfußboden EG | 0,00 m | 640,00 m |
| Fertigfußboden OG | +3,13 m | 643,13 m |
| Oberkante Dachplatte | +6,03 m | 646,03 m |

Das Beispiel setzt im Keller 2,55 m, im EG 2,80 m und im OG 2,70 m lichte Höhe an. Die Zwischendecken haben 22 cm Rohplatte und 11 cm Fußbodenaufbau. Die Dachplatte ist 20 cm dick. Der Keller übernimmt die Dicke der ursprünglichen Entwurfsplatte. Das Satteldach hat im Beispiel 30° Neigung, 24 cm Dicke senkrecht zur Fläche und 60 cm Überstand ab dem umschließenden Achsrechteck. Seine Unterseite beginnt an der Traufe 2 cm über der Oberkante der Dachplatte. Alle Werte sind Modellannahmen.

## Was die Übernahme verändert

Das Erdgeschoss bleibt das Bezugsgeschoss. Das Werkzeug erhält seine Bauteilkennungen, Raumzuordnungen und manuellen Eingaben. Die neu angelegten Geschosse haben eigene Bauteile. Der Keller übernimmt die Wände und Innentüren. Das Obergeschoss erhält zusätzlich die Fenster mit den eingestellten Brüstungs- und Öffnungshöhen. Die Außentüren bleiben im EG. Neue Räume müssen eine eigene Nutzung erhalten.

Ein geänderter Umriss muss mit der Entwurfsplatte übereinstimmen. Das Werkzeug prüft gleich starke, deckenhohe Außenwände und die Abdeckung durch das Dach. Bei vorliegender Grundstückskontur muss auch der Dachumriss innerhalb der Grenze liegen. Der Überstand ist bei geknickten Fassaden entlang der einzelnen Wandstücke unterschiedlich.

Bei einer Höhenänderung im Geschosseditor wandern die darüberliegenden Ebenen mit. Die angeschlossene Giebelwand folgt der Dachunterseite. Die Änderung der obersten lichten Höhe oder der Dicke der Dachplatte verschiebt Traufe und First um denselben Betrag. Die Prüfung umfasst die Geometrie des Abschlusses und die Zuordnung der Öffnungen.

## Offene Arbeit

Der Aufbau erzeugt einen Vorentwurf ohne vertikale Erschließung. Treppen, Durchbrüche, Belichtung des Kellers, Baugrube, Gründung und Abdichtung sind separat zu planen. Das Bestandsgelände bleibt unverändert. Das Gebäude schneidet dieses Gelände. Eine automatisch angepasste Geländeoberfläche, durchgehende Schichten, Nachweise für einzelne Anschlüsse und eine baurechtliche Prüfung sind in diesem Schritt nicht enthalten.
