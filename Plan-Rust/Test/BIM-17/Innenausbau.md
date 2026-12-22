# BIM-17 · Innenausbau: Fußbodenaufbau, Wand- und Deckenbekleidung

Stand 20. Dezember 2026 · Paket BIM-17, erster Teil mit zweitem Durchgang · paralleler Lauf auf `main`

## Umfang

Fußbodenaufbauten sowie Wand- und Deckenbekleidungen sind jetzt eigene Bauteile mit Schichten. Sie gehören zu einem Raum oder zu einem festen Bereich und erscheinen in Grundriss, Gebäudeschnitt, 3D und Mengen. Möbelkonflikte, Laufwege, Herstellerdaten und die Maßküche mit Tischlerei bleiben offen (siehe unten).

| Bauteil | Lage | Grenze |
| --- | --- | --- |
| Fußbodenaufbau (FB) | auf OK Rohdecke (`z − Fußbodenzone der Geschossplatte`), Schichten nach oben | Rauminnenkante, bei Wandbekleidung deren Raumseite |
| Wandbekleidung (WB) | Band entlang der Rauminnenkante, Schichten von der Wand in den Raum | von OK Rohdecke bis UK Rohdecke darüber, Türen schneiden das Band aus |
| Deckenbekleidung (DB) | unter der Rohdecke des nächsten Geschosses, Schichten nach unten, Abhängung als Hohlraum | wie der Fußbodenaufbau |

Der Randbeton der Geschossplatte (BIM-04) bleibt unberührt. Der Fußbodenaufbau ersetzt im Raum nur die schematische Fußbodenzone der Platte. Ohne angelegtes Gebäude gilt die Standardzone von 110 mm unter FFB ±0.

Jedes Bauteil hat eine eigene Nummer (A-01, A-02 …) und trägt eine Kopie seines Typs (FB, WB, DB). Nummer und Typ sind so nicht zu verwechseln.

## Bürotypen

| Typ | Aufbau | Dicke |
| --- | --- | --- |
| FB-01 Parkett auf Zementestrich | Mineralwolle-Trittschall 35 · Zementestrich 60 · Eichenparkett 15 | 110 mm |
| FB-02 Fliesen auf Zementestrich | EPS-Trittschall 30 · Zementestrich 65 · Feinsteinzeug 15 | 110 mm |
| FB-03 Trockenestrich auf Schüttung | Schüttung 55 · Holzfaser-Trittschall 20 · Gipsfaser-Element 25 · Linoleum 10 | 110 mm |
| FB-04 Heizestrich mit Parkett | EPS 40 · Systemplatte 30 · Heizestrich 70 · Parkett 15 | 155 mm |
| WB-01 Innenputz | Kalkgipsputz 15 | 15 mm |
| WB-02 Vorsatzschale | CW 50 mit Mineralwolle · Gipskarton 2 × 12,5 | 75 mm |
| WB-03 Installationsvorwand | Installationsebene 125 (Hohlraum) · Feuchtraumplatte 2 × 12,5 | 150 mm |
| DB-01 Deckenputz | Kalkgipsputz 10 | 10 mm |
| DB-02 Abgehängte Gipskartondecke | Abhängung 200 (Hohlraum) · Gipskarton 12,5 | 212,5 mm |
| DB-03 Akustikdecke | Abhängung 260 · Mineralwolle 40 · Lochplatte 12,5 | 312,5 mm |

FB-01 bis FB-03 passen in die Standardzone der Geschossplatte von 110 mm. FB-04 ist bewusst höher. Dialog und Mengen melden dann „OK FF +45 mm“. Beim Anlegen wird der Typ in das Bauteil kopiert. Spätere Katalogänderungen ändern das Projekt nicht still.

## Bedienung am Einstieg

Rechtsklick in einen Raum im Grundriss, auch über einer Decke: **Innenausbau …** Das Fenster zeigt den Raum mit Innenfläche und lichter Höhe und je Bauteilart den Typ, die Schichten und die Grenzen:

- Typ wählen legt das Bauteil an, ein anderer Typ wechselt ihn, „ohne“ entfernt es.
- Wandbekleidung: Wände des Raums einzeln an- und abwählen.
- Fußbodenaufbau und Deckenbekleidung: **Als Bereich festhalten** friert die aktuelle Raumkontur ein. **Dem Raum folgen** bindet sie wieder an die Wände.
- Hinweise erscheinen am Bauteil: Höhenversatz zur Fußbodenzone, „Kein Raum mehr am Bezugspunkt. Zuordnung prüfen.“

Jede Wahl ist ein `ausbau::Auftrag` und damit ein Schritt im Verlauf (Strg+Z). Der Agent sendet denselben Auftrag als JSON, etwa

```json
{"auftrag":"anlegen","ebene":0,"typ":"FB-02","ort":{"raum":{"punkt":{"x":5.0,"y":1.6}}}}
```

Weitere Aufträge: `typ`, `ort` (Raum oder Bereich), `waende`, `entfernen`. Jeder Auftrag wird vor der Übernahme mit den Wänden der Ebene geprüft. Zwei gleichartige Bauteile dürfen sich nicht überlagern, ein Raum muss am Bezugspunkt liegen, eine gewählte Wand muss den Raum begrenzen. Sonst gilt „Keine Änderung“.

| Rechtsklick im Raum | Fenster „Innenausbau“ |
| --- | --- |
| ![Menü](Innenausbau-Menue.png) | ![Fenster](Innenausbau-Fenster.png) |

Wohnhaus mit Anbau, Erdgeschoss, Raum E.04 „Wohnen und Essen“ mit FB-02, WB-02 und DB-02, angelegt über den Auftrag. Fensterprobe 1440 px, Schritte 223 bis 225 (`--fensterprobe=1440 --pruefab=197`). Die Probe sucht für den Rechtsklick einen freien Punkt im Raum abseits von Bauteilen und Treppe.

## Schnitt

Die Schichten werden als Zellen nach BIM-21 abgelegt (`src/schnittbild/ausbau.rs`). Die Linien entstehen aus der Nachbarschaft: Schnittkante kräftig gegen Luft, Schichtgrenze dünn, gleicher Baustoff ohne Fuge. Neu sind die Zellarten Platte (Gipskarton, Trockenestrich) und Schüttung. Hohlräume bleiben Luft.

| Haus am Hof, Obergeschoss R 03 mit FB-04, WB-02, DB-02 | Detail Innenwand OG |
| --- | --- |
| ![Schnitt](Schnitt.png) | ![Detail](Schnitt-Detail.png) |

Im Detail steht die Vorsatzschale (Mineralwolle, Gipskarton) auf der Rohdecke. Der 155 mm hohe Heizestrich liegt auf der Rohdecke und endet an der Platte. Links der Wand bleibt der schematische 110-mm-Aufbau des Nachbarraums. Im Übersichtsbild hängt die Gipskartondecke 200 mm unter der Dachplatte.

| Schnitt im Programm (Querschnitt durch eine Wand von E.04) |
| --- |
| ![Schnitt im Fenster](Innenausbau-Schnitt.png) |

Im Programm ist der Gebäudeschnitt ganz eingepasst. Die 75-mm-Vorsatzschale ist in dieser Größe nur als Linie erkennbar, im Detail oben vollständig.

## Mengen

Neue Tabelle „Innenausbau“ im Mengenauszug, je Bauteil und Schicht eine Zeile:

- Fußboden- und Deckenschichten: Fläche aus dem Grundrissumriss nach Abzug der Bekleidungen, Volumen = Fläche × Dicke.
- Wandbekleidung: Abwicklung ohne Türbreiten × Höhe OK Rohdecke bis UK Rohdecke, abzüglich der Fensterflächen.
- Hohlräume ohne Volumen („–“).
- Kennwert: lichte Höhe des Raums aus Fußbodenaufbau und Deckenbekleidung, Höhenversatz, Abwicklung und Fensterabzug. Verwaiste Bauteile erscheinen mit „Zuordnung prüfen“.

## Tests

`cargo test --release ausbau` (zehn Tests, davon sieben neu für BIM-17):

| Test | Prüft |
| --- | --- |
| `ausbau::tests::typen_sind_gueltig` | Alle Bürotypen gültig, FB-01 bis FB-03 = Fußbodenzone, Dickengrenzen |
| `ausbau::tests::boden_wand_und_decke_im_raum` | Belag + Putzband = Rauminnenfläche ohne Überlagerung, Schichten von OK Rohdecke bis OK FFB, Putz von Rohdecke bis UK Rohdecke, zweiter Belag abgewiesen, lichte Höhe mit DB-02 −212,5 mm, FB-04 +45 mm. **Umbau:** Trennwand 9 um 40 cm verschoben. Belagsgrenze und Mengen folgen, Gewinn und Verlust unterscheiden sich genau um das Putzband (0,4 m × 2 × 15 mm). |
| `ausbau::tests::wandbekleidung_an_einzelner_wand` | Vorsatzschale nur an Wand 9, Abwicklung × Dicke = Bandfläche, Schichtfolge von der Wand in den Raum, fremde Wand abgewiesen |
| `ausbau::tests::zuordnung_pruefen_und_bereich` | Kein Raum am Punkt wird abgewiesen, Bereich bleibt beim Wandumbau fest, verwaiste Zuordnung bleibt und erscheint in den Mengen |
| `ausbau::tests::auftrag_json_verlauf_und_datei` | JSON-Auftrag = Dialogauftrag, Speichern und Laden, zwei Schritte Strg+Z |
| `ausbau::tests::darstellung_3d_und_tabelle` | 3D-Dreiecke zwischen OK Rohdecke und UK Rohdecke, Tabelle mit sechs Zeilen, Hohlraum ohne Volumen |
| `schnittbild::ausbau::tests::innenausbau_im_schnitt` | Keine überlappenden Zellen, Gipskarton 25 mm links und rechts, Fußbodenaufbau 155 mm von der Rohdecke bis an die Bekleidung, keine schematische Zone darunter, Abhängung 200 mm |

Mit `BIM17_BILDER=<Ordner>` schreibt der Schnitttest die Bilder dieses Berichts als SVG.

## Zweiter Durchgang

Fünf offene Punkte des ersten Durchgangs sind erledigt. Alle Änderungen laufen weiter über `ausbau::Auftrag`.

- **Freier Bereich als Zeichenwerkzeug.** Im Fenster „Innenausbau“ gibt es für Fußbodenaufbau und Deckenbekleidung „… als freien Bereich zeichnen“, auch ohne Raum am Klickpunkt. Das Polygon wird wie beim Deckenwerkzeug mit Klicks, Maßeingabe, Enter, Rücktaste, Doppelklick oder Rechtsklick gezeichnet (`src/ausbau/bereich.rs`). Der Abschluss ist `Auftrag::Anlegen` mit `Ort::Bereich`. Der Bereich endet an Wänden und Wandbekleidungen. Ein Bereich, der einen vorhandenen Belag überlagert, wird abgewiesen. Ein Werkzeugwechsel beendet das Zeichnen. Wandbekleidungen bleiben an Räume gebunden.
- **Vorspringende Wandecken ohne Kerbe.** Wo zwei bekleidete Kanten zusammentreffen, ergänzt das Band ein Eckstück bis zum Gehrungspunkt. Die Bekleidung läuft um die Ecke.
- **Fensterlaibungen.** Die Laibungstiefe ergibt sich aus Wanddicke, Rahmenlage und Rahmentiefe der BIM-14-Ausstattung (ohne Ausstattung die Standardtiefe). Die raumseitige Schicht des Typs bekleidet Seiten, Sturz und Brüstung. Das Wandband ist vor dem Fenster zwischen Brüstung und Sturz ausgespart. Mengen zeigen eine eigene Zeile „Laibung …“, der Schnitt zeigt Sturz und Brüstung, 3D zeigt alle Laibungskörper. Den Schnitt der Öffnung selbst zeichnet weiter BIM-14.
- **Kein doppelter Putz.** Hat der Wandtyp auf der Raumseite schon Innenputz und beginnt der Bekleidungstyp mit Putz, übernimmt die Bekleidung diese Schicht. Das Band wird um ihre Dicke schmaler, WB-01 entfällt dort ganz. Die Laibung behält dann nur die Brüstung, Seiten und Sturz verputzt das Wandmodell. Dialog und Mengen melden „Putz aus dem Wandtyp übernommen an Wand …, nicht doppelt gezählt.“
- **Schnitt eingeschossig.** Ein Haus mit nur einem Geschoss zeigt Belag, Estrich, Vorsatzschale und abgehängte Decke. Die lichte Höhe bis UK Gipskarton stimmt, über der Abhängung liegt die Rohdecke oder das Dach.

Neue Tests:

| Test | Prüft |
| --- | --- |
| `ausbau::tests::band_ohne_kerbe_an_vorspringender_ecke` | L-Raum mit WB-02 und FB-01: der Eckpunkt vor der vorspringenden Ecke liegt im Band |
| `ausbau::tests::putz_aus_dem_wandtyp_nicht_doppelt` | WB-01 auf 200-mm-Wänden mit Putz wird übernommen und gemeldet, an einer 100-mm-Wand ohne Putz bleibt das 15-mm-Band |
| `ausbau::tests::fensterlaibung_mit_abschluss` | Laibungstiefe aus Rahmenlage, vier Körper, Fläche, Aussparung im Band, Mengenzeile, mit übernommenem Putz nur Brüstung |
| `ausbau::tests::freier_bereich_gezeichnet` | Polygon über die Bedienung quer über eine Wand: Fläche ohne Wand, Überlagerung abgewiesen, Wandtyp abgewiesen, Werkzeugwechsel, Strg+Z |
| `schnittbild::ausbau::tests::innenausbau_im_schnitt_eingeschossig` | Ein Geschoss: keine Überlappung, Belag und Estrich, Vorsatzschale links und rechts, lichte Höhe, Rohdecke über der Abhängung |

Die bestehenden Tests prüfen jetzt zusätzlich die Laibungszeile in der Tabelle, die Putzübernahme beim Umbau der Trennwand und Sturz und Brüstung im Schnitt.

## Offene Punkte

- **Möbelkonflikte und Laufwege** nach Umbau, Herstellerdaten, Projektvarianten und Maßküche mit Tischlerei (zweiter Teil von BIM-17).
- **Die Geschossplatte reserviert weiterhin ihre Fußbodenzone.** Ein höherer Aufbau verschiebt OK FF nur im Raum. Türhöhen und Schwellen folgen nicht automatisch.
- **Putzübernahme nur am Wandtyp mit gültigem Schichtaufbau.** Wände ohne passenden Typ gelten als unverputzt. Andere Beschichtungen als Putz werden nicht verglichen.
- **Laibungen nur an Fenstern.** Türlaibungen und Fensterbänke sind nicht bekleidet. Ein Fensterbrett als Bauteil fehlt.
- **Freier Bereich:** Bearbeiten der Ecken danach nur über einen neuen Auftrag, noch nicht mit Griffen.
- **3D:** Der Fußbodenaufbau liegt 3 mm über der Geschossplatte, damit die gleich hohen Flächen nicht flackern.
- Praxistest am realen Projekt und Abgleich der Bürotypen mit der Bürovorlage.
