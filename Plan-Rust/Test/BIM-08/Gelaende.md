# Erdarbeiten am Wohnhaus

**Strg+K → Abtrag und Auftrag** öffnet die aktuelle Geländebilanz. Die gleiche Funktion steht unter **Grundstück**. Bei wenig Platz wechselt die obere Zeile zwischen Karte und Eingabe. Wer zum ersten Mal probieren möchte, kann im leeren Projekt **Keil laden** wählen.

## Ein Planum festlegen

1. **Bestand öffnen …** liest eine lokale CSV mit den aufgenommenen Höhen. Vorhandene Punkte kann man direkt weiterverwenden. Vor einer Übernahme zeigt die Prüfung einen Austausch des Bestands ausdrücklich an.
2. Unter **Planung** einen Bezugspunkt X/Y, die gewünschte Höhe dort und beide Neigungen angeben. Horizontal und vertikal wird in Metern gerechnet, Neigungen in Prozent. Ein positives X steigt nach rechts, ein positives Y nach unten auf dem Plan. Die Höhe steigt nach oben.
3. Über **Höhenlinien** den Verlauf prüfen. Mit dem Mausrad zoomen. Mit einem Klick auf die Karte kann man eine Stelle festhalten und Bestands- und Zielhöhe vergleichen. Ein Rechtsklick löst den Punkt.
4. **Projekt ±0,00** ordnet die Geländehöhen dem Projekt zu. Mit **In 3D** und **Ziel in 3D** erscheint der geplante Stand nach Übernahme im Gebäude. Das Ändern der Bezugshöhe verschiebt keine Bauteile.
5. **Bilanz prüfen** zeigt die tatsächlichen Änderungen. **Korrigieren** führt in den Entwurf zurück. **Gelände übernehmen** schreibt einen gemeinsamen Schritt für Gelände, Entwurf und Darstellung. **Strg+Z** nimmt ihn zurück. Mit **Bilanz löschen …** lässt sich eine gespeicherte Planung wieder entfernen, während die Bestandsaufnahme erhalten bleibt.

### Beispiel mit gleich großen Erdmengen

Im 12 × 8 m großen Keil mit Bezugspunkt 0/0 die Funktion **Auftrag eingeben** öffnen und den Beispieltext einsetzen oder diktieren.

> Plane Gelände mit gleicher Erdmenge, X 2 Prozent, Y -1 Prozent

**Auftrag prüfen** berechnet die passende Ausgangshöhe. Auf der Karte zwischen **Bisher** und **Vorschlag** wechseln. **Als Planum** überträgt die Maße in den Entwurf. Die vorgeschlagenen 128,92 m lassen sich auf 129,045 m erhöhen. Aus dem Ausgleich wird ein Fehlbedarf von 12 m³. Vor der Übernahme ist eine weitere Prüfung nötig. **Verwerfen** verwirft den Vorschlag. Das ursprüngliche Ziel bleibt nach einer manuellen Maßkorrektur als Auftragsquelle am übernommenen Planum lesbar.

Dieselbe Bilanz entsteht durch die direkte Eingabe von 0 m, 0 m, 128,92 m, 2 % und −1 %. Der örtliche Rechner kann den Ausgleich sowie eine bezifferte Zielhöhe auf Deutsch und Italienisch ermitteln. Die Auswertung arbeitet mit festen Maßregeln im Programm. Sie braucht weder ein Sprachmodell noch eine Kontoanmeldung.

### Zwei verschiedene Geländemodelle

**Zweites Gelände …** liest statt einer Ebene ein weiteres Punktnetz. Die Grenzen und die Dreiecke beider Bestände dürfen verschieden sein. Für den Übungskeil ist **Teilfläche ausprobieren** eingebaut. In Grau markierte Flächen außerhalb der gemeinsamen Grenze tragen keine Mengen bei. Bei Teilüberdeckung müssen die fehlenden Flächen ausdrücklich geprüft werden. **Zum Planum** kehrt zur Eingabe einer Ebene zurück.

## Datenformat

Jede Zeile enthält einen Punkt mit seiner lokalen Kennung (`P`), eine optionale Bruchlinie zwischen zwei Punkten (`B`) oder die umlaufende Grenze (`G`). In diesem Beispiel gibt es nur vier Geländepunkte.

```csv
P;A;0;0;127,5
P;B;12;0;130,5
P;C;12;8;130,5
P;D;0;8;127,5
B;A;C
G;A;B;C;D
```

Der Editor verarbeitet bis zu 128 Punkte je Gelände. Vor dem Vergleich beide Aufnahmen in denselben lokalen Lage- und Höhenbezug bringen. Für die Koordinatenzuordnung dient **Grundstück → Vermessung**. Bruchlinien markieren beispielsweise Böschungskanten. Ein Widerspruch im Netz verhindert die Übernahme.

**Ausgabe …** schreibt nach Wahl eine SVG-Karte, JSON mit Eingaben und Teilflächen oder eine CSV für die Nachrechnung. Die CSV wiederholt die Kennung einer Teilfläche für jeden Eckpunkt. Fläche und Volumen stehen nur in der ersten Zeile dieser Gruppe. Jede Teilfläche verweist auf das Bestandsdreieck und das Zieldreieck. Eine vorhandene Datei wird geschützt.

Die Bilanz beschreibt rein geometrische Volumina zwischen zwei Oberflächen. Auflockerung, Verdichtung, Bodenklassen, Oberboden, Fels, Böschungsstabilität, Verbau und Transporte benötigen weitere Angaben und eine eigene Beurteilung. Die Farben unterscheiden Abtrag und Auftrag. Die Erdmengen ersetzen keine örtliche Prüfung.

[Messfälle und unabhängige Nachrechnung](Pruefbericht.md)
