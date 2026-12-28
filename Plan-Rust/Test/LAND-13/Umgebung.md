# LAND-13 · Umgebung im Lageplan und in 3D

28. Dezember 2026 · nur erfundene Daten · [Handrechnung](Handrechnung.md) · [OSM-Prüffall](Umgebung.osm) · [Körper](../../src/grundstueck/umgebung/koerper.rs) · [Luftbild](../../src/grundstueck/dialog/luftbild.rs) · [Szene](../../src/raum/umfeld.rs) · [Tests](../../src/grundstueck/umfeldtest.rs)

**Prüfstand:** Die Sollwerte standen vor der Umsetzung fest. **Anwendung und Tests sind noch nicht übersetzt, kein Test ist gelaufen.** Beides folgt im gemeinsamen Lauf der LAND-Pakete. Bis dahin ist keine Zahl aus dem Programm mit der Handrechnung verglichen und kein Prüfbild angesehen.

## Bedienung

| Aufgabe | Ablauf | Grenze |
| --- | --- | --- |
| Luftbild zeigen | **Kartenausschnitt …** wählen, Maßstab, Ecke, Nordrichtung und Quelle eintragen, **Zuordnen**. Dann im Reiter **Umgebung** auf **Auf Ebenen verteilen**. | PNG oder JPEG bis 8 MiB und 64 Megapixel, höchstens vier Bilder gleichzeitig |
| Luftbild nach dem Öffnen | Liegt das Bild im Ordner der Projektdatei, erscheint es von selbst. Sonst **Bild wählen …** | Prüfsumme und Pixelzahl müssen zur Zuordnung passen |
| Bäume aus OSM | OSM-Auszug einlesen, **Auf Ebenen verteilen** | Nur Punkte mit `natural=tree`, höchstens 5.000 |
| Umgebung in 3D | Sichtbare Ebenen erscheinen in der Gesamtansicht. Die Legende links unten nennt Quelle, Stand und angenommene Höhen. | Im Einzelgeschoss und in der Hausvorschau ohne Umgebung |
| Ebene aus- und einblenden | Im Reiter **Umgebung** oder in der Legende | Gilt für Lageplan und 3D, in 3D ein eigener Rücknahmeschritt |

Der KI-Agent schaltet Ebenen mit dem Vorgang `ebene_zeigen` im Fachauftrag **Flurstücke und Umgebung**.

## Aufbau

- Das Luftbild bleibt eine externe Datei auf dem Gerät. PLAN speichert Name, Prüfsumme und Lage, keinen Pfad. Einen Netzabruf gibt es nicht.
- Lesen, Prüfen und Verkleinern auf höchstens 4.096 Pixel laufen im Hintergrund, ein Bild nach dem anderen. Fertige Bilder bleiben im Speicher, bis die Ebene ausgeblendet wird.
- Die Umgebung hängt sich an die vorhandene 3D-Szene an. Bildausschnitt und Schnittkappen richten sich weiter nach dem eigenen Modell.
- Nachbargebäude reichen bis zum belegten obersten Punkt. Über der Traufe ist der Körper heller, weil die Dachform unbekannt ist. Am Hang reicht er bis zum tiefsten Geländepunkt an seinen Ecken.
- Fehlt eine Höhe, zeigt PLAN Gebäude 6 m und Bäume 8 m hoch in blassem Gelb. Der Lageplan schreibt „Höhe offen“. Die Annahme gelangt nicht ins Projekt.
- Fehlt die Geländehöhe, steht das Objekt auf dem aufgenommenen Gelände, außerhalb auf der Höhe des nächsten Geländerands und ganz ohne Gelände auf Projekt-Null.
- Übernimmt der Garten einen Baum und zeigt ihn selbst, lässt die Umgebung ihn in 3D weg. So steht er nur einmal da. Ohne Kronendurchmesser zeigt ihn weiter die Umgebung. Die Legende nennt die im Garten geführten Bäume.
- Straßen sind 4 m und Bäche 2 m breit gezeichnet. Das sind Zeichen, die Quellen nennen keine Breite.
- In 3D erscheint die Umgebung bis 500 m um den Projektursprung, das Nächste zuerst. Was fehlt, zählt die Legende.
- Das Projektformat ist unverändert. Ältere Projekte bleiben lesbar.

## Was die Tests vergleichen

| Fall | Sollwerte |
| --- | --- |
| Abnahme: Luftbild an zwei Punkten, Nordrichtung gedreht | Pixel 100 / 50 auf Ost 15, Nord 30 und Pixel 300 / 200 auf Ost 22, Nord 6, auch verkleinert |
| Abnahme: Nachbarhaus 200 | Fuß −0,10 m, Traufe 5,90 m, First 8,50 m, 768,0 m³ |
| Abnahme: Birke ohne Höhe | Fuß 1,50 m, Annahme bis 9,50 m, eigene Farbe, im Projekt leer |
| Abnahme: gleiche Stelle | höchstens 1 mm Abweichung zwischen Lageplan und 3D, auch bei 30° gedrehter Lage |
| Abnahme: ausgeblendete Ebene | fehlt im Lageplan und in 3D, kommt mit Rücknahme zurück |
| Falsches, fehlendes oder fremdes Bild | wird nicht gezeigt, der Grund steht dabei |
| OSM-Auszug | zwei Bäume auf eigener Ebene, Laterne nicht |
| Speichern, Rücknahme, Agent | gleiche Ebenen nach dem Öffnen, ein Verlaufsschritt, gleiche Wirkung von Hand und Agent |

## Offen

- Testlauf und Prüfbilder. Vorbereitet sind `Umgebung-3D` und `Umgebung-Luftbild`.
- Bäume mit Höhe in OSM: Die Angabe zählt ab Boden, PLAN speichert absolute Höhen. Die Höhe bleibt offen und wird gemeldet.
- Einzelne Punkte aus GeoJSON liest der Import weiterhin nicht.
- Das Höhensystem einer Ebene wird nicht mit dem des Geländes verglichen. Bei verschiedenen Systemen stehen Gebäude zu hoch oder zu tief.
- Verschattung und Sonnenstudie rechnen ohne die Umgebung. Dafür dürften angenommene Höhen nicht ungekennzeichnet einfließen.
- Renderings im Atelier und der Umbauvergleich zeigen die Umgebung nicht.
- Fachabnahme mit einem echten, freigegebenen Luftbild und zwei gemessenen Passpunkten.
