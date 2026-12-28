# BIM-27 · Grundlagen für große Referenzgebäude

Stand 28. Dezember 2026. **Alle Teile sind umgesetzt, und die Tests dieses Pakets bestehen. Die Prüfbilder sind noch nicht angesehen.**

Hotel, Bürohaus und Mehrfamilienhaus brauchen zwei Treppenhäuser, benannte Räume und einige Hundert Öffnungen. Dieses Paket schafft dafür die Grundlagen. Alle Angaben in diesem Bericht sind synthetisch.

## 1 · Mehrere Treppen je Geschosspaar

### Ausgangslage

`House::check_stairs` weist einen zweiten Lauf ab. `House::stair(lower)` liefert die einzige Treppe ab einem Geschoss. Die Liste `House::stairs` selbst kann mehrere Treppen aufnehmen.

### Betroffene Stellen

Rund 70 Stellen im Programm lesen genau eine Treppe oder genau eine Öffnung je Platte. Dazu kommen Tests, die bei einer Treppe bleiben.

| Bereich | Dateien | Bisherige Annahme |
|---|---|---|
| Kern | `treppe.rs`, `treppe/auftrag.rs`, `treppe/oeffnung.rs`, `treppe/werkzeug.rs`, `treppe/ausstattung.rs` | Geschoss ist die Kennung |
| Grundriss | `flaeche.rs`, `flaeche/teilung/lauf.rs`, `ebenen.rs`, `kontext.rs`, `planblatt.rs`, `geschossende.rs` | ein Treffer, ein Kontextziel, eine Zeile |
| Schnitt | `schnittbild.rs`, `schnittbild/geschosse.rs`, `schnitt_ui.rs`, `querschnitt/bezug.rs` | eine Lücke je Platte, eine Schnittführung |
| 3D | `raum.rs`, `raum/luftraum.rs`, `raum/gpu/mesh.rs`, `raum/erstbild.rs`, `raum/navigation.rs` | ein Loch je Decke |
| Mengen | `mengen.rs`, `detail.rs`, `treppen_ui.rs` | Abzug einer Öffnung |
| IFC und Kennung | `ifc.rs`, `ifc/erschliessung.rs`, `identitaet.rs`, `bcf/bezug.rs`, `phasen/konturen.rs`, `netze/koordination.rs` | Schlüssel `stair/{geschoss}` |
| Räume und Wege | `raeume.rs`, `raumdaten.rs`, `wegsuche.rs`, `erschliessung/befund.rs`, `erschliessung/fachauftrag.rs`, `brandschutz/grenze.rs` | ein Übergang je Geschosspaar |
| Teilgeschosse | `teilgeschoss.rs` mit `ansicht.rs`, `auftrag.rs`, `bedienung.rs`, `platte.rs` | Podest gehört zur einzigen Treppe |
| Decke und Gründung | `platte/balken.rs`, `platte/boden.rs` mit `auflage` und `versatz`, `baukoerper/gruendung.rs` mit `blatt` und `koerper`, `baukoerper/mehrlauf.rs` | ein Rechteck je Platte |
| Hülle und Standort | `analyse/anschluesse.rs`, `analyse/huelle.rs`, `analyse/raumhuelle.rs`, `atelier/standort.rs` | ein Abzug |
| Möbel und Agent | `moebel/planung.rs` mit `wege` und `freiraum`, `begleitung/gespraech/fach.rs` | eine Sperrfläche |
| Bearbeitung | `stufen.rs`, `treppen_ui.rs`, `app.rs`, `kontrolle.rs`, `schichten.rs` | Auswahl nach Geschosspaar |

### Gewählter Weg

- `Stair` erhält das Feld `nr`. 0 ist die erste Treppe eines Geschosspaars und wird nicht gespeichert. Projekte mit einer Treppe bleiben dadurch Zeichen für Zeichen gleich.
- Die Kennung ist `Kennung { lower, nr }`. Eine neue Treppe erhält die kleinste freie Nummer. Beim Löschen behalten die übrigen Treppen ihre Nummer.
- Der dauerhafte Schlüssel bleibt für Nummer 0 `stair/{geschoss}`. Weitere Treppen heißen `stair/{geschoss}/{nr}`. IFC-Kennungen vorhandener Projekte ändern sich nicht.
- `House::loecher(ix)` liefert alle Treppenöffnungen einer Platte. Flächen und Schnitte rechnen mit dieser Liste. Null oder ein Loch laufen über den bisherigen Rechenweg.
- `House::stair(lower)` gibt es nur noch in Tests. So meldet der Übersetzer jede vergessene Stelle.
- Fachaufträge für Treppen erhalten ein optionales Feld `nr`. Aufträge ohne `nr` gelten wie bisher für die erste Treppe.
- Ein Teilgeschoss merkt sich zum Podest zusätzlich die Nummer der Treppe. 0 wird nicht gespeichert.

### Prüfregeln

- Höchstens acht Treppen je Geschosspaar. Jede Kennung nur einmal.
- Läufe desselben Geschosspaars dürfen sich im Grundriss nicht überlagern.
- Öffnungen derselben Platte brauchen Abstand. Sie dürfen sich weder schneiden noch berühren.
- Jeder Lauf wird gegen alle Öffnungen der Platte darunter geprüft, nicht nur gegen die erste.

### Sollwerte von Hand

Beispielhaus, zwei gleiche Geschosse, Plattenkontur auf den Wandachsen.

| Größe | Rechnung | Soll |
|---|---|---|
| Plattenfläche | 12,00 × 8,00 − 4,00 × 2,00 | 88,0000 m² |
| Lauf A, Achse x = 10,65 m | 17 Auftritte auf 4,08 m | 0,24 m Auftritt |
| Öffnung A | (1,04 + 2 × 0,04) × (4,08 − 4 × 0,24) = 1,12 × 3,12 | 3,4944 m² |
| Lauf B, Achse x = 8,75 m, Breite 1,00 m | gleiche Länge und Steigung | 0,24 m Auftritt |
| Öffnung B | (1,00 + 2 × 0,04) × 3,12 = 1,08 × 3,12 | 3,3696 m² |
| Summe der Öffnungen | 3,4944 + 3,3696 | 6,8640 m² |
| Nettofläche der Platte | 88,0000 − 6,8640 | 81,1360 m² |
| Rohdecke, 0,22 m | 81,1360 × 0,22 | 17,84992 m³ |
| Abstand der Öffnungen | (10,65 − 0,56) − (8,75 + 0,54) | 0,80 m |
| Schnitt quer bei y = 5,00 m | Platte 12,00 m, Lücken 1,08 m und 1,12 m | drei Strecken: 8,21 · 0,80 · 0,79 m |
| IFC | je Treppe ein `IfcStair`, ein Lauf und eine Öffnung | 2 · 2 · 2 |

Probe zum Schnitt: 8,21 + 0,80 + 0,79 = 9,80 m und 12,00 − 1,08 − 1,12 = 9,80 m.

## 2 · Raumnamen als Fachoperation

`src/raumdaten/auftrag.rs` nimmt mehrere Räume in einem Auftrag auf. Ein Raum wird über einen Punkt im Raum, seine Nummer oder seinen Schlüssel gefunden, auch in einem nicht aktiven Geschoss. Nicht genannte Angaben bleiben stehen. Der Dialog „Raumbuch“ und der KI-Agent verwenden dieselbe Operation. Ein fehlerhafter Raum verwirft den ganzen Auftrag.

**Sollwert.** Derselbe Name, dieselbe Nummer und dieselbe Nutzung von Hand und über den Fachauftrag ergeben denselben gespeicherten Projektstand. Beides ist ein Schritt im Verlauf.

## 3 · Öffnungsreihe und Verlauf

Der Verlauf behält 100 Schritte. Jede einzelne Öffnung war bisher ein Schritt. `src/oeffnung/reihe.rs` setzt gleichartige Öffnungen an mehreren Plätzen, auch in mehreren Wänden, als einen geprüften Schritt. Passt eine Öffnung nicht, entsteht keine.

Der Verlauf wird nicht verlängert. Eine Verlängerung kostet Speicher bei jedem Projekt und löst das Problem nur bis zur nächsten Größe.

**Sollwert.** Halle mit vier Wänden von je 80 m. 30 Fenster mit 1,20 m Breite je Wand im Abstand von 2,50 m, zusammen 120 Fenster. Erstes Fenster mit Mitte bei 3,00 m, letztes bei 3,00 + 29 × 2,50 = 75,50 m. Der Verlauf wächst um einen Schritt für die ganze Reihe. Vom leeren Blatt sind es höchstens fünf Schritte, und fünf Rücknahmen führen dorthin zurück.

## 4 · Auswahl am Einstieg

Der Einstieg zeigt den Eintrag „Referenzgebäude“. Er öffnet eine eigene Auswahl mit einer Zeile je Gebäude. „Zurück zum Start“ und Esc führen zur Startseite. Die Reihenfolge steht in `src/referenzgebaeude.rs`: Wohnhaus, Umbau, Hotel, Büro, Mehrfamilienhaus. Tests prüfen die Auswahl mit fünf Einträgen bei 1024 × 620, 1280 × 720 und 1440 × 900.

## 5 · Innenwände aus Stahlbeton und Brettsperrholz

Eine Innenwand ohne Dämmung ließ sich bisher nur aus Mauerwerk anlegen. Mit einem Kern aus Stahlbeton erschien „Dämmung liegt außerhalb des Zeichenbereichs 40 bis 260“. Der Grund war eine Abfrage mit zwei Bedeutungen. `Spec::partition()` stand für „beidseitig verputzt, ohne Dämmung“ und zugleich für „Mauerwerk“.

Beides ist jetzt getrennt:

- `partition()` beschreibt die Innenwand: gleicher Putz auf beiden Seiten, keine Dämmung, Kern aus Mauerwerk, Stahlbeton oder Brettsperrholz.
- `gemauerte_innenwand()` verlangt zusätzlich einen Kern aus Mauerwerk.
- Stahlständer und Holz-Beton-Verbund brauchen weiter eine Dämmschicht. Ihr Schlüssel beschreibt nur den Systemraum.

| Stelle | Gemeint ist |
|---|---|
| Schichten, Schnitt, IFC, Mengen, Raumhülle, Dachanschluss, Wandfuß, Schwelle, Öffnungsdetail, Fenster und Türen in Küchenwänden | Innenwand mit beliebigem Kern |
| Sturzbereich, der bei einer Tür in einer tragenden Wand von selbst entsteht | nur Mauerwerk |
| Auftrag „Ziegel“ an den KI-Agenten | nur Mauerwerk. Eine Betoninnenwand wechselt dabei den Kern |
| Auftrag „Innenwand“ an den KI-Agenten | Außenwände werden wie bisher zu 115 mm Mauerwerk. Vorhandene Innenwände behalten ihren Kern |
| Baustoff aus der Bibliothek | muss zum Kern passen. Beim Wechsel des Kerns bleibt der Putz zugeordnet |

In den Eigenschaften und im Typeditor lässt sich der Kern einer Innenwand jetzt wählen. Die Datei braucht kein neues Feld. Beton steht wie bei Außenwänden im Merker `concrete`.

**Sollwerte.** Wand 4,00 × 2,50 m, 24 cm dick, 220 mm Stahlbeton mit 2 × 10 mm Putz.

| Größe | Rechnung | Soll |
|---|---|---|
| Kern | 0,22 × 4,00 × 2,50 | 2,2000 m³ |
| Putz beidseitig | 2 × 0,01 × 10,00 | 0,2000 m³ |
| Wand | 0,24 × 10,00 | 2,4000 m³ |
| Summe d/λ | 0,02 / 0,7 + 0,22 / 2,2 | 0,128571 m²K/W |
| IFC | Putz, Stahlbeton, Putz | drei Lagen: 0,01 · 0,22 · 0,01 m |

## 6 · Stand der Umsetzung

| Teil | Quelltext | Tests |
|---|---|---|
| Mehrere Treppen je Geschosspaar | fertig | bestanden |
| Raumnamen als Fachoperation | fertig | bestanden |
| Öffnungsreihe in einem Schritt | fertig | bestanden |
| Auswahl am Einstieg | fertig | bestanden |
| Innenwände aus Stahlbeton und Brettsperrholz | fertig | bestanden |
| Prüfbilder | herstellbar | noch nicht angesehen |

Geprüft am 28. Dezember 2026 unter Linux mit dem Commit `6b2eb51`, zusammen mit den Referenzgebäuden aus BIM-20 und BIM-28 bis BIM-31. Von 2.627 ausgeführten Tests bestanden 2.616. 17 weitere sind im Quelltext als ausgelassen markiert.

Die elf übrigen Tests gehören nicht zu diesem Paket:

- Neun betreffen den Referenzumbau. Er brach an diesem Stand mit einer Meldung zu den Flügeln der Tür T-33 ab.
- `referenzmehrfamilienhaus::tests::baustoffe_folgen_den_wandtypen` greift auf eine Wand ohne Wandaufbau zu.
- `bildserie::tests::bildspuren_bleiben_korrigierbar_und_gebunden` scheiterte schon im vorigen gemeinsamen Lauf.

Der erste gemeinsame Lauf zeigte fünf Fehler, die behoben sind:

| Fehler | Ursache | Lösung |
|---|---|---|
| Innenwand mit Betonkern abgelehnt | `partition()` mit zwei Bedeutungen | Abschnitt 5 |
| Sechs Räume mit Treppenabzug statt einem | leere Summe ergab −0 | Summe beginnt bei 0 |
| KI-Agent und Öffnungsreihe | der Test verglich auch eine fremde Wand | Vergleich der Öffnungen und ihrer Ausstattung |
| „Mehr“ bei 1024 × 720 abgeschnitten | Eingaben zur Reihe in den Eigenschaften | Menü „Reihe …“ neben der Bauart |
| „Breite“ unter dem Fensterrand | ebenso | ebenso |

### Neue Tests

| Datei | Inhalt |
|---|---|
| `src/treppe/mehrfachtest.rs` | Kennung, Öffnung, Prüfregeln, Speichern, Mengen, Planblatt, IFC |
| `src/treppe/schnitttest.rs`, `src/treppe/raumtest.rs` | Schnitt quer und längs, Decke und Läufe in 3D |
| `src/treppe/bedientest.rs` | Rechtsklick auf jede der beiden Treppen |
| `src/wegsuche/tests.rs`, `src/teilgeschoss/tests.rs` | Weg über die nähere Treppe, Podest der zweiten Treppe |
| `src/raumdaten/auftragstest.rs` | Raumbuch und KI-Agent mit gleichem Stand, mehrere Räume, Ablehnung |
| `src/einstieg.rs` | Auswahl der Referenzgebäude, Rückweg, Navigation |
| `src/detail/innenwandtest.rs` | Beton und Brettsperrholz als Innenwand: Mengen, Schnitt, IFC, Dach, Speichern |
| `src/typen/stoffe/tests.rs`, `src/begleitung/gespraech.rs` | Wärmewiderstand der Betoninnenwand, Aufträge an den KI-Agenten |
| `src/oeffnung/reihentest.rs`, `src/oeffnung/bedientest.rs` | 120 Fenster bis zum leeren Blatt, Gleichstand mit einzeln gesetzten Fenstern, Reihe aus den Eigenschaften |

### Aufrufe für weitere Gebäude

- Zweite Treppe: `treppe::auftrag::Auftrag::Setzen` mit `nr: house.freie_nr(lower)`.
- Raumnamen: `raumdaten::auftrag::Auftrag::Benennen` mit einer `Angabe` je Raum. Ein Punkt im Raum genügt als Bezug, auch in anderen Geschossen.
- Öffnungen: `oeffnung::reihe::Reihe` mit `bauart` oder `wie` und einem `Abschnitt` je Wand. Höchstens 1.000 Öffnungen je Auftrag, nur im aktiven Geschoss.

### Bekannte Grenzen

- Die Fotodarstellung hält im Bildboden auf Geländehöhe nur eine Treppenöffnung frei. Bei zwei Kellertreppen ist es die erste. Das 3D-Modell zeigt alle Öffnungen.
- Das Planblatt listet Treppen, solange über dem Schriftfeld Platz ist. Die Mengentabelle „Treppen“ enthält immer alle.
- Eine Reihe ist nur eine Eingabe. Danach ist jede Öffnung ein eigenes Bauteil.
