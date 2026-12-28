# BIM-33 · Achsraster für Gebäude

Stand 28. Dezember 2026

## Plan

### Umfang

- Ein Raster mit nummerierten Achsen (1, 2, 3) und Achsen mit Buchstaben (A, B, C), gleichen und freien Feldweiten, Zwischenachsen und gedrehten Teilrastern.
- Wände, Stützen, Träger und Fundamente fangen an Achsen und Achskreuzen und bleiben daran gebunden.
- Eine verschobene Achse nimmt ihre gebundenen Bauteile in allen Geschossen mit. Das ist ein Schritt im Verlauf. Freie Bauteile bleiben stehen.
- Grundriss, Schnitt, Ansicht und 3D zeigen Achsen mit Achsblasen. Grundriss, Schnitt und Ansicht zeigen auch die Achsmaße.
- Mengenauszug mit den Achsen und Feldweiten, IFC mit `IfcGrid` und `IfcGridAxis`.
- Dieselbe Fachoperation für Maus, Zahleneingabe und KI-Agent.

### Regeln

| Regel | Festlegung |
|---|---|
| Lage | Jede Achse hat eine Lage in Metern ab dem Ursprung ihres Rasters. |
| Drehung | Grad im Uhrzeigersinn im Plan, wie bei Stützen und Stützenrastern. |
| Namen | Im ganzen Projekt eindeutig, Groß- und Kleinschreibung zählt nicht. Automatische Buchstaben lassen I und O aus, weil sie sich mit 1 und 0 verwechseln lassen. |
| Zwischenachse | Heißt nach der Achse davor, etwa 2.1 oder B.1, und liegt zwischen zwei Achsen. |
| Bindung | Ein Bauteilpunkt hängt an höchstens einer Achse je Richtung und behält seinen Abstand dazu. |
| Öffnungen | Fenster und Türen behalten den Abstand vom Wandanfang. |
| Platten | Geschoss-, Dach- und mehrschichtige Decken folgen nur, wenn ihr Rand vorher genau auf den Außenwänden lag. |

### Abnahme

1. Raster 5 × 4 mit einem abweichenden Feld, 20 Stützen und vier Außenwände je Geschoss gebunden, drei Geschosse. Achse 5 um 0,60 m verschieben. Geometrie, Maße, Mengen und IFC gegen die Handrechnung.
2. Rücknahme stellt den Stand vorher vollständig her, Wiederholen den Stand danach. Speichern und Öffnen erhält Achsen und Bindungen.
3. Innere Achse 3 um 0,60 m verschieben. Es folgen nur Stützen. Die Gesamtlänge bleibt.
4. Gedrehtes Teilraster mit gebundener Stütze.
5. Hand und KI-Agent liefern denselben Stand.

## Handrechnung

Vor dem ersten Vergleich mit dem Programm festgelegt. Alle Maße sind frei gewählte Prüfwerte. x zeigt nach rechts, y im Plan nach unten. In IFC zeigt y nach oben, daher das umgekehrte Vorzeichen.

### Ausgangslage

Achsen 1 bis 5 mit den Feldern 6,00 · 6,00 · **4,50** · 6,00 m, Achsen A bis D mit 3 × 5,00 m. Ursprung im Achskreuz 1/A bei (0 | 0).

- Lage der Achsen 1 bis 5: 0 · 6,00 · 12,00 · 16,50 · 22,50 m
- Lage der Achsen A bis D: 0 · 5,00 · 10,00 · 15,00 m
- Achskreuze: 5 · 4 = 20 Stützen je Geschoss, 60 im Gebäude
- Stütze 0,30 × 0,30 m, lichte Höhe 3,00 m: 0,09 · 3,00 = 0,27 m³
- Außenwände auf den Achsen A, 5, D und 1, 0,30 m dick, 3,00 m hoch
- Je Geschoss ein Fenster 1,20 × 1,40 m in Wand 5 und eines in Wand D
- Frei: eine Stütze bei (3,00 | 2,50) und eine Innenwand (9,00 | 2,00) bis (9,00 | 8,00) im Erdgeschoss

### Achse 5 um 0,60 m nach rechts

| Größe | vorher | nachher | Rechnung |
|---|---|---|---|
| Lage Achse 5 | 22,50 m | 23,10 m | 22,50 + 0,60 |
| Feld 4–5 | 6,00 m | 6,60 m | 23,10 − 16,50 |
| Gesamtmaß 1–5 | 22,50 m | 23,10 m | |
| Wände A und D | 22,50 m | 23,10 m | |
| Wände 1 und 5 | 15,00 m | 15,00 m | |
| Achslänge der Außenwände je Geschoss | 75,00 m | 76,20 m | 2 · 23,10 + 2 · 15,00 |
| Achslänge im Gebäude | 225,00 m | 228,60 m | 3 · 76,20 |
| Bruttowandfläche je Geschoss | 225,00 m² | 228,60 m² | 76,20 · 3,00 |
| Plattenfläche je Geschoss | 337,50 m² | 346,50 m² | 23,10 · 15,00 |
| Verschobene Stützen | | 4 je Geschoss, 12 im Gebäude | Achse 5 mit A bis D |
| Volumen der gebundenen Stützen | 16,20 m³ | 16,20 m³ | 60 · 0,27 |

Das Fenster in Wand D beginnt 2,00 m nach dem Wandanfang und bleibt dort. Das Fenster in Wand 5 behält y und liegt auf x = 23,10 m. Die freie Stütze und die freie Innenwand bleiben unverändert.

### Achse 3 um 0,60 m nach rechts

Feld 2–3: 6,00 + 0,60 = 6,60 m. Feld 3–4: 4,50 − 0,60 = 3,90 m. Gesamtmaß 22,50 m. Es folgen 4 Stützen je Geschoss, 12 im Gebäude. Alle Wandlängen und die Plattenfläche bleiben gleich.

### Achse 4 um 0,60 m mit allen folgenden Achsen

Feld 3–4: 5,10 m. Feld 4–5 bleibt 6,00 m. Achse 5 liegt bei 23,10 m.

### Träger und Fundament

Träger 4/B bis 5/B, 0,30 × 0,50 m: Länge 6,00 → 6,60 m, Volumen 0,90 → 0,15 · 6,60 = 0,99 m³. Einzelfundament unter 5/B: Mitte (22,50 | 5,00) → (23,10 | 5,00).

### IFC

Die Achslinien stehen 2,00 m über das Raster hinaus.

| Achse | vorher | nachher |
|---|---|---|
| 5 | (22,50 \| 2,00) bis (22,50 \| −17,00) | (23,10 \| 2,00) bis (23,10 \| −17,00) |
| D | (−2,00 \| −15,00) bis (24,50 \| −15,00) | (−2,00 \| −15,00) bis (25,10 \| −15,00) |

### Gedrehtes Teilraster

Ursprung (30 | 0), Drehung 30°, zwei Achsen 6 und 7 im Abstand 5,00 m, zwei Achsen E und F im Abstand 4,00 m. sin 30° = 0,5 und cos 30° = 0,866 025.

- 7/E: (30 + 5 · 0,866 025 | 5 · 0,5) = (34,330 127 | 2,500 000)
- 6/F: (30 − 4 · 0,5 | 4 · 0,866 025) = (28,000 000 | 3,464 102)
- 7/F: (32,330 127 | 5,964 102)
- Achse 7 um 0,60 m: 7/F rückt um (0,519 615 | 0,300 000) auf (32,849 742 | 6,264 102)
