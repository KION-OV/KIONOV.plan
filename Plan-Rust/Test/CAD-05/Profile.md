# Freie Profile im Grundriss

Mit **Strg+K → Profile zeichnen** öffnest du die Zeichenfläche des aktuellen Geschosses. Zum Ausprobieren wähle **Beispielnische**, auf kleinen Bildschirmen **Nische**. Der Umriss besteht aus geraden Kanten, einem Rundbogen und einer Kurve mit zwei Griffen. Der Kreis innen zieht Fläche ab. Das Ergebnis beträgt rund **30,64347 m²**.

## Einen Umriss von Hand aufnehmen

1. Wähle **Neues Profil**. Mit **Linie** setzt du Anfang und Eckpunkte per Klick. Alternativ trägst du X und Y in Millimetern ein und bestätigst **Punkt setzen**. X wächst nach rechts und Y nach unten. Bei kleinem Fenster wechselst du zwischen **Zeichnung** und **Maße**.
2. Lass die letzte Ecke stehen und wechsle zu **Bogen**. Setze einen Punkt auf dem Bogen und anschließend den Endpunkt. Bei **Spline** setzt du zuerst beide Kontrollpunkte und dann das Ende. Das Werkzeug verbindet die Kanten mit dem vorherigen Knoten.
3. Schließe den Rand am Anfang oder mit **Schließen**. Für eine Aussparung drückst du **+ Öffnung**. Du kannst nun einen weiteren Rand zeichnen. Für einen Kreis genügen **Kreis**, Mittelpunkt und ein Punkt auf dem Rand.
4. Über **Auswahl** kannst du eine Kante anklicken und ihre Griffe verschieben. Gib bei Bedarf die genauen Koordinaten ein und drücke **Maße anwenden**. Willst du entlang einer Kurve einen Knoten einfügen, wähle **Kante teilen**. Die beiden Abschnitte behalten die bisherige Kurve bei.
5. Drücke **Änderung prüfen**. Prüfe Geschoss, Änderungen, Fläche, Randlänge und Abzüge. Mit **Korrigieren** geht es zurück. Erst **Profil übernehmen** ändert das Projekt. Offene Linienzüge haben keine Fläche und lassen sich getrennt als Linien übernehmen.

Im Werkzeug macht **Strg+Z** den letzten Zeichenschritt rückgängig. Im Grundriss nimmst du damit die komplette Übernahme zurück. Sobald das Profil im Projekt liegt, wählst du es über die Liste im Zeichenwerkzeug erneut aus. Es bleibt auch bei einer geänderten Reihenfolge der Geschosse mit seiner ursprünglichen Ebene verbunden.

### Genau arbeiten

- Mit dem Mausrad zoomst du um den Zeiger. Die mittlere Maustaste verschiebt die Ansicht. **Einpassen** zeigt den ganzen Umriss.
- Der Fang berücksichtigt Endpunkte, den Hintergrundplan und die tatsächliche Kurve. Mit **Alt** setzt du den Punkt frei. Prüfe den Fanggrund an der Markierung.
- Rot markierte Selbstschnitte oder Berührungen zwischen Öffnung und Rand brauchen eine Korrektur. Ein Schacht muss ganz innerhalb der Außenkontur liegen. Kontrolliere besonders den Radius und den Abstand zur Außenkante.
- Unter **SVG / DXF …** kannst du den Entwurf schon vor der Übernahme separat ausgeben. Das Ausgabeformat für den Grundriss enthält auch die übernommenen Profile des aktuellen Geschosses. DXF verwendet Meter und eine nach oben gerichtete Y-Achse.

## Maßauftrag und lokale KI

Wähle **Auftrag → Beispieltext → Maßauftrag lesen**. Dieser Satz funktioniert direkt offline.

> Rechteck 6000 x 5000 mm ab X 0 Y 0, Schacht 1300 mm bei X 2000 Y 2000

Für einen frei formulierten Text wählst du **Beispiel für freie Sprache → Mit lokaler KI planen**. Alternativ kannst du **Diktieren** und die Transkription vor dem Start berichtigen. Nur der Text wird dem lokalen Modell zur Zuordnung vorgelegt. Es gibt keinen automatischen Wechsel zu einem Kontodienst.

Prüfe, ob die Breite wirklich 6.000 und die Tiefe 5.000 mm betragen. Der Durchmesser von 1.300 mm ergibt einen Radius von 650 mm. Der Schachtmittelpunkt liegt 2.000 mm rechts und 2.000 mm unter dem Projektursprung. **Als Entwurf** öffnet die noch veränderbare Geometrie, **Verwerfen** lässt den bisherigen Stand erhalten. Auch beim KI-Weg folgen **Änderung prüfen** und die ausdrückliche Übernahme.

Für eine Korrektur nach dem Aufmaß verschiebst du das Ende der ersten Kante in X von 6.000 auf 6.100 mm. Nur diese Ecke bewegt sich. Der anschließende Rand verläuft jetzt schräg. Überprüfe in der Freigabe den Unterschied zum ursprünglichen Auftrag.

## Geltungsbereich

Ein Profil enthält ein zusammenhängendes äußeres Gebiet mit getrennten Löchern. Für mehrere Inseln zeichne getrennte Profile. Im Projekt bleiben die Kurvenparameter erhalten. Offene Baustellen sind insbesondere das Erzeugen von Bauteilen aus dem Profil und die Weitergabe als Bauobjekt in IFC. Ein gezeichnetes Profil erzeugt noch keine Bodenplatte und ändert weder Raumflächen noch das Leistungsverzeichnis.

[Aufgaben und Gegenrechnung](Pruefbericht.md)
