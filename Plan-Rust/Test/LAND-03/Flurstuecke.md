# LAND-03 · Flurstücke und Umgebung

28. Dezember 2026 · nur erfundene Daten · [Handrechnung](Handrechnung.md) · [Prüffall](Flurstuecke.geojson) · [Flurstücke](../../src/grundstueck/flurstuecke.rs) · [Umgebung](../../src/grundstueck/umgebung.rs) · [Austausch](../../src/grundstueck/austausch.rs) · [Tests](../../src/grundstueck/landtest.rs)

**Prüfstand:** Die Sollwerte standen vor der Umsetzung fest. Anwendung und Testprogramm sind übersetzt. **Die Tests sind noch nicht gelaufen**, sie folgen im gemeinsamen Lauf der LAND-Pakete. Bis dahin ist keine Zahl aus dem Programm mit der Handrechnung verglichen.

## Bedienung

Unter **Standort → Kataster und OSM** gibt es die Reiter **Kataster und Kontext**, **Flurstücke**, **Umgebung** und **Baufenster**. **Übernehmen** schreibt alle Änderungen als einen Schritt, Strg+Z nimmt ihn zurück.

| Aufgabe | Ablauf | Grenze |
| --- | --- | --- |
| Verbinden | Flurstücke wählen, Kennung eingeben, **Gewählte Flurstücke verbinden** | Nötig ist eine gemeinsame Grenze. Ein gemeinsamer Punkt genügt nicht. |
| Trennen | Beim Entwurfsschritt auf **Trennen** | Spätere Schritte, die darauf aufbauen, zuerst aufheben. |
| Teilen | Ein Flurstück wählen, Teilungslinie zeichnen, beide Teile benennen | Die Linie muss genau zwei Teile ergeben. |
| Grenzpunkt versetzen | Punkt anklicken, neue Lage eingeben | Gilt für alle Flurstücke an diesem Punkt. Neue Überlappungen werden abgelehnt. |
| Fläche vergleichen | Fläche mit Quelle und Toleranz eintragen | Ohne belegte Toleranz gibt es kein Urteil. |
| Umgebung | Ebene mit Quelle und Stand anlegen, Objekte zeichnen oder einen OSM-Auszug verteilen | Ein unbekannter Stand bleibt leer und wird gemeldet. |
| Weitergeben | **Datei schreiben …** und **Austausch einlesen …** | GeoJSON, seit [LAND-15](../LAND-15/Austauschformate.md) auch DXF und GML, ohne Auflagen, Freigaben und Kontextdateien |

Der KI-Agent nutzt den Fachauftrag **Flurstücke und Umgebung** mit denselben Fachoperationen. Er sieht lokale Meter und keine Gitterkoordinaten.

## Aufbau

- Das Kataster bleibt so, wie es eingelesen wurde. Gespeichert werden nur die Entwurfsschritte, der aktuelle Stand entsteht daraus neu. Nach dem Trennen gelten deshalb wieder genau die amtlichen Punkte.
- Entwürfe tragen eigene Kennungen, eine andere Farbe und den Hinweis, dass erst Vermessung und Eintrag im Kataster sie wirksam machen. Als amtliches Kataster lässt sich eine von PLAN geschriebene Datei nicht einlesen.
- Beim Einlesen rechnet PLAN jede genannte Fläche aus Grenze und Entwurfsschritten nach. Weicht sie um mehr als 0,01 m² ab, wird die Datei abgewiesen.
- Projekte ohne diese Angaben speichern wie bisher. Ältere Projekte bleiben lesbar.

## Was die Tests vergleichen

| Fall | Sollwerte |
| --- | --- |
| Abnahme: verbinden, schreiben, einlesen, trennen | 1.596 m², Innenring 36 m², 6 Grenzpunkte, 168,597 m. Danach ist alles gleich dem Ausgang, auch Quelle mit Prüfsumme und Nachbarhöhen. |
| Teilung | 854,4 und 741,6 m² |
| Grenzpunkt versetzen | 684, 939 und 1.581 m² |
| Grenzpunkte prüfen | ein fehlender Punkt bei 203, eine Klaffung von 3,0 cm |
| Buchfläche | 672 m² passt, bei 675 m² fehlen 3,00 m² |
| Speichern, Rücknahme, Agent | ein Verlaufsschritt, gleiche Wirkung von Hand und Agent |

## Offen

- Testlauf und Prüfbilder. Vorbereitet sind `Flurstuecke-Kataster`, `Flurstuecke-Verbunden`, `Flurstuecke-Geteilt` und `Umgebung-Ebenen`.
- Echte Katasterdaten, amtliche Toleranzen und die Fachabnahme.
- Austausch als DXF und GML. Umgesetzt in [LAND-15](../LAND-15/Austauschformate.md), Testlauf steht aus.
- Ein Luftbild erscheint nur mit seinem Rahmen. Das Bild selbst wird noch nicht gezeichnet.
- Einzelne Bäume aus OSM liest der vorhandene Import nicht. Sie lassen sich von Hand eintragen.
- Die Umgebung erscheint im Lageplan und im Grenzschnitt, noch nicht im 3D-Modell.
- Die Suchweite von 10 cm für klaffende Grenzen ist eine Einstellung des Programms und keine amtliche Toleranz.
