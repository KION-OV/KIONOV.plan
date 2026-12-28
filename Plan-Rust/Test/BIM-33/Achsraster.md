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

### Dach über dem Gebäude

Die Außenwände sind 0,30 m dick, der Dachumriss liegt in ihrer Außenflucht. Achse 5 rückt um 0,60 m.

| Größe | vorher | nachher | Rechnung |
|---|---|---|---|
| Umriss in x | −0,15 bis 22,65 m | −0,15 bis 23,25 m | 23,10 + 0,15 |
| Umriss in y | −0,15 bis 15,15 m | −0,15 bis 15,15 m | |
| Grundfläche ohne Überstand | 348,84 m² | 358,02 m² | 22,80 · 15,30 und 23,40 · 15,30 |

Ein Dachablauf bei (22,00 | 7,50) liegt 0,65 m vor der Außenflucht auf Achse 5 und rückt mit ihr auf (22,60 | 7,50). Ein Ablauf bei (10,00 | 7,50) bleibt stehen. Traufe, Giebel, Neigung und Überstand bleiben gleich.

### Achsraster aus einer IFC-Datei

Eine von Hand geschriebene Datei in Millimetern mit den Achsen 1, 2 und 3 bei x = 0, 6.000 und 10.500 mm und den Achsen A, B bei y = 0 und 5.000 mm. Das Raster steht bei (2.000 | 1.000) mm. In IFC zeigt y nach oben, im Plan nach unten.

- Feldweiten 6,00 und 4,50 m zwischen den Zahlen, 5,00 m zwischen den Buchstaben
- Achskreuz 1/A im Plan: (2,00 | −1,00), 3/B: (12,50 | −6,00)
- Achse B liegt im Plan oberhalb von A. Von oben nach unten folgen B und A.

Der eigene Export des Prüfgebäudes mit Teilraster muss beim Einlesen dieselben Lagen, Drehungen und Namen ergeben.

## Umsetzung

| Teil | Quelle |
|---|---|
| Raster, Achsen, Bezeichnungen, Prüfung gespeicherter Stände | [`achsen.rs`](../../src/achsen.rs) |
| Bindung an Achsen, Abgleich nach jeder Änderung | [`achsen/bindung.rs`](../../src/achsen/bindung.rs) |
| Mitgehende Bauteile, Maße, Platten und Hinweise | [`achsen/folgen.rs`](../../src/achsen/folgen.rs) |
| Dach über den Außenwänden folgt | [`dach/nachzug.rs`](../../src/baukoerper/dach/nachzug.rs) |
| Achsraster aus IFC-Referenzen | [`modell/achsen.rs`](../../src/referenzen/modell/achsen.rs), [`referenzen/achsen.rs`](../../src/referenzen/achsen.rs), [`achsen/uebernahme.rs`](../../src/achsen/uebernahme.rs) |
| Gemeinsame Fachoperation | [`achsen/auftrag.rs`](../../src/achsen/auftrag.rs) |
| Fachauftrag des KI-Agenten | [`achsen/fachauftrag.rs`](../../src/achsen/fachauftrag.rs) |
| Grundriss, Druck, Schnitt, Ansicht, 3D und Mengenauszug | [`achsen/ansicht.rs`](../../src/achsen/ansicht.rs) |
| Werkzeug, Fang, Fenster und Rechtsklickmenü | [`achsen/werkzeug.rs`](../../src/achsen/werkzeug.rs), [`bedienung.rs`](../../src/achsen/bedienung.rs), [`fenster.rs`](../../src/achsen/fenster.rs) |
| `IfcGrid`, `IfcGridAxis` | [`ifc/achsen.rs`](../../src/ifc/achsen.rs) |

- **Speicherung.** Achsen und Bindungen stehen im Projekt unter `achsen`. Ohne Achsraster fehlt das Feld, vorhandene Dateien bleiben unverändert.
- **Bindung.** Neue Bauteile, die genau auf einer Achse liegen, werden von selbst gebunden. Das lässt sich abschalten. Kopien übernehmen die Bindung. Ein von Hand verschobenes Bauteil bleibt bis zu 1 m Abstand gebunden und behält den neuen Abstand.
- **Wände.** Öffnungen, Maßlinien an den Wandenden, Räume, Teilgeschosse und automatisch gestellte Möbel folgen wie bei jeder anderen Wandänderung.
- **Hinweise.** Liegt ein Plattenrand nicht genau auf den Außenwänden, endet eine freie Wand an einer verschobenen Wand oder gibt es ein Dach, nennt die Meldung das Bauteil und was zu prüfen ist. Hält ein festgelegtes Maß eine Wand zurück, ändert sich nichts und die Meldung nennt den Grund.
- **IFC.** Jedes Raster ist ein `IfcGrid` am Gebäude. Achsen 1, 2, 3 stehen in `UAxes`, Achsen A, B, C in `VAxes`. Die Bindung der Bauteile kennt der Austausch nicht, der Begleitbericht nennt das.

## Bedienung

1. Werkzeug **Achsen** in der Palette oder Taste **I**. Ohne Raster beginnt es mit einem neuen Raster.
2. Rechts die Feldweiten eintragen, etwa `4 x 6,00` oder `6; 6; 4,5; 6`. Ein Klick im Grundriss setzt die Ecke 1/A.
3. Eine Achse an Linie oder Blase anfassen und ziehen. Oder anklicken, das Maß tippen und Enter drücken. Am Zeiger steht, welche Bauteile in wie vielen Geschossen mitrücken.
4. Im Fenster lassen sich Feldweiten und Namen direkt ändern, Zwischenachsen einfügen, Achsen löschen und Teilraster mit Drehung anlegen.
5. Alle Zeichenwerkzeuge fangen an Achsen und Achskreuzen. „Stützen auf Achskreuze“ besetzt alle freien Kreuze des gezeigten Geschosses.
6. Rechtsklick auf Wand, Stütze oder Träger bindet das Bauteil an die nächsten Achsen oder löst es. Liegt darunter ein freies Fundament, steht es im selben Menü. Beim Arbeiten an Achsen zeigt ein gestrichelter Umriss die Fundamente.
7. Ein Raster aus einer fremden IFC-Datei kommt über die IFC-Referenzen: Datei laden, verorten, Achsraster anhaken, übernehmen. Schiefwinklige und gebogene Achsen lehnt PLAN mit Begründung ab.

Strg+Z nimmt jede Änderung in einem Schritt zurück. Das Achsenwerkzeug bleibt dabei aktiv.

## Tests

Die Tests stehen in [`achsen/tests.rs`](../../src/achsen/tests.rs), [`interaktion/achsen.rs`](../../src/interaktion/achsen.rs), [`dach/nachzug.rs`](../../src/baukoerper/dach/nachzug.rs) und [`referenzen/achsen.rs`](../../src/referenzen/achsen.rs), das Prüfgebäude in [`fensterprobe/achsenbild.rs`](../../src/fensterprobe/achsenbild.rs).

| Test | Prüft |
|---|---|
| `raster_bindet_zwanzig_stuetzen_und_vier_waende_je_geschoss` | Ausgangslage, 60 Stützen und 12 Wände gebunden, freie Bauteile frei |
| `achse_5_rueckt_in_allen_geschossen` | Geometrie, Fenster, Platten, Träger, Fundament und freie Bauteile |
| `mengen_folgen_der_achse` | Wandfläche 675,00 → 685,80 m², Platte, Träger, Tabelle der Achsen |
| `ruecknahme_wiederholen_und_erneut_oeffnen` | Ein Rücknahmeschritt, Wiederholen, Speichern und Öffnen |
| `innere_achse_bewegt_nur_ihre_stuetzen` | Achse 3 |
| `folgende_achsen_behalten_ihre_felder` | Achse 4 mit allen folgenden |
| `gedrehtes_teilraster_nimmt_seine_stuetze_mit` | Achskreuze und Verschiebung unter 30° |
| `zwischenachsen_namen_und_abgelehnte_eingaben` | Zwischenachsen, Zählung, sieben abgelehnte Eingaben |
| `bindung_folgt_der_zeichnung` | Abstand nach Handverschiebung, Lösen, Löschen |
| `eingabe_der_feldweiten_und_fang` | Schreibweisen der Felder, Achskreuz und Achse |
| `darstellungen_zeigen_dieselben_achsmasse` | Grundriss, Schnitt, Ansicht und 3D |
| `ifc_enthaelt_die_achsen_beider_schemata` | Endpunkte der Achsen in IFC4 und IFC4.3, gleichbleibende Kennung |
| `projekte_ohne_achsen_bleiben_gleich` | Dateien und IFC ohne Raster |
| `fundament_unter_dem_zeiger_binden_und_loesen` | Fundament unter dem Zeiger, frei und mit Abstand gebunden |
| `flachdach_folgt_achse_5_mit_ablauf_am_rand` | Dachumriss, Grundfläche, Abläufe und Rücknahme |
| `satteldach_behaelt_rollen_und_neigung` | Traufen, Giebel, Neigung und Überstand |
| `unverformtes_dach_nimmt_alle_ablaeufe_mit` | Gedrehtes Raster |
| `freies_dach_bleibt_mit_hinweis` | Eigener Dachumriss |
| `eigener_export_liefert_dieselben_raster` | Einlesen der eigenen Datei mit Zwischenachse und Teilraster |
| `fremde_datei_in_millimetern_wird_ein_raster` | Handgeschriebene Datei, Achskreuze, doppelte Namen, Rücknahme |
| `schiefe_und_gebogene_achsen_nennen_den_grund` | Abgelehnte Raster |
| `hand_und_agent_liefern_denselben_stand` | Vorschau, Übernahme und Rücknahme des Fachauftrags |
| `raster_setzen_achse_ziehen_tippen_und_stuetze_am_achskreuz` | Echte Maus- und Tastatureingaben |
| `jedes_achsbild_laesst_sich_herstellen` | Sechs Ansichten der Fensterprobe |

Die Bruttowandfläche der Außenwände im Gebäude ergibt sich aus der Handrechnung: 3 · 225,00 = 675,00 m² und 3 · 228,60 = 685,80 m².

## Prüfstand

Stand 29. Dezember 2026: Im gemeinsamen Testlauf des Blocks (`f23d2bd`) übersetzt alles, und 23 der 24 Tests zu BIM-33 bestehen. Damit stimmen Geometrie, Mengen, Dach, IFC-Ausgabe und eingelesene Raster im Abnahmefall mit der Handrechnung überein.

Der Test mit echten Maus- und Tastatureingaben schlug fehl. Strg+Z beendete das Achsenwerkzeug, ein danach getipptes Maß blieb ohne Wirkung. Jetzt bleibt das Werkzeug nach Rücknahme und Wiederholen aktiv. Diese Korrektur ist noch nicht übersetzt und nicht erneut geprüft.

Bilder der Fensterprobe sind vorbereitet und noch nicht aufgenommen. Es lief kein Sprachmodell.

## Offen

- Den Test mit Maus- und Tastatureingaben erneut ausführen.
- Die sechs Bilder der Fensterprobe aufnehmen und ansehen: Grundriss, Verschieben, Teilraster, neues Raster, Schnitt und 3D.
- IFC-Datei mit Achsraster in einem zweiten Programm öffnen.
- Das Dach folgt, wenn sein Umriss genau auf den Außenwänden lag und sich gleich aufteilt. Sonst bleibt es mit einem Hinweis stehen. Dachfenster und Solarmodule behalten ihren Ort, die Meldung nennt Konflikte.
- Fundamente mit Wandbindung folgen ihrer Wand und hängen nicht selbst an Achsen.
- Aus fremden IFC-Dateien kommen nur gerade, rechtwinklige Raster mit zwei Richtungen. Dateien anderer Programme sind noch nicht erprobt.
