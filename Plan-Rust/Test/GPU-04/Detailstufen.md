# Große Modelle stufenlos betrachten

**3D** öffnet das Gebäudemodell. Mit der Maus drehen, mit Umschalt und Ziehen verschieben und mit dem Rad zum Bauteil zoomen. Ist ein Bauteil markiert, bleibt sein fachlicher Bezug beim Wechsel in den Grundriss erhalten.

Bei einem großen GPU-Modell mit geeigneten Bauteilgruppen steht rechts oben neben **GPU / CPU** die Wahl **Details · Auto** oder **Alle Details**. Bei einer schmaleren Zeichenfläche als 548 logischen Pixeln wird dieser zusätzliche Schalter ausgeblendet. Wenn kleine Quader wieder deutlich sichtbar werden, stellt das Programm sie aus dem vorhandenen Grafikspeicher dar. Die Auswahl erfolgt weiterhin an der vollständigen Geometrie.

## Aus der Übersicht zum Anschluss

1. Im großen Modell eine Fensteröffnung im obersten Geschoss suchen. Bei Bedarf das Dach ausblenden.
2. Mit **Details · Auto** aus der Übersicht auf den Anschluss zoomen. Beim Drehen sollen Öffnung, Verglasung und die Auswahl am richtigen Ort bleiben.
3. In der Nähe **Alle Details** einschalten. Anschluss, Lage und gemessene Breite prüfen. Die Darstellung enthält hier bereits die feinste Stufe.
4. Zum Vergleich wieder in die Übersicht wechseln und beide Stufen betrachten. Die Wahl betrifft die Ansicht. Weder der Modellstand noch die abgeleiteten Mengen werden geändert.

## Was wird vereinfacht?

Die Kamera verwendet eine Parallelprojektion. Im selben Blick sind gleich ausgerichtete, gleich große Fenster im Vordergrund und Hintergrund gleich groß. Der entscheidende Wert ist die Ausdehnung auf dem Bildschirm. Der Zoom verändert die Pixel pro Meter. Bei einer gedrehten Kamera kann sich auch die sichtbare Breite eines vormals schmalen Profils ändern.

Jede wiederkehrende Bauteilgruppe verwendet die breiteste Projektion ihrer geprüften Ausrichtungen. Einzelne Quader werden nach Größenklassen behandelt. Erreicht eine Gruppe die Grenze der Auswertung, bleibt sie vollständig sichtbar. Die Schwellen für das Ausblenden und das Wiedereinblenden sind verschieden. Das vermindert das Flackern bei kleinen Mausbewegungen. Ab 38 physikalischen Pixeln je Meter verwendet der Renderer sämtliche feinen Elemente. Durchbrüche, Glas, Treppengeometrie und die gesondert hervorgehobene Auswahl bleiben erhalten.

Die CPU-Ansicht und die gekachelten Punktwolken verwenden eigene Darstellungsverfahren. Für CAD-Operationen und geometrische Berechnungen gelten die exakten Bauteilmaße. Die [lokale Prüfung](Pruefbericht.md) nennt die Testfälle und die Grenzen der Messung.
