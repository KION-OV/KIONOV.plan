# BIM-21 · Wand und Decke im Schnitt

Stand 20. Dezember 2026 · Paket BIM-21 · Sitzung „Wand und Decke“ im parallelen Lauf auf `main`

## Anlass

Schnitt durch die Außenwand und die Geschossdecke von „Haus am Hof“ (Querschnitt durch das Fenster des Arbeitszimmers). Rückmeldung des Architekten: „Das passt hier noch gar nicht. Darstellungstechnisch und modellierungstechnisch.“

| Ausgang (Bild des Nutzers) | Vorher, nachgestellt | Nachher |
| --- | --- | --- |
| ![Ausgang](Ausgang-Wand-Decke.png) | ![Vorher](Vorher-Fenster.png) | ![Nachher](Nachher-Fenster.png) |

Vorher und Nachher zeigen denselben Blattausschnitt der Arbeitsansicht (Schnittlinie von −1,50/1,60 nach 2,50/1,60, Seite 420–480 × 130–270, achtfach).

## Ursachen

**Das Modell war im Kern richtig, die Zeichnung nicht.** BIM-04 legt Wand, Deckenrand und Wandfuß bereits schichtweise an:

- Die Platte endet an der Wandachse. Davor liegen Randbeton bis zur Dämmung, Randdämmung in Dicke und Lage der Wanddämmung und Randputz (`schichten::Wand::platte`).
- Unter OK FFB steht die Wand auf der Rohdecke. Der Bodenaufbau spart die Wandfüße aus, je Schicht mit Rang Kern, Dämmung, Bekleidung (`platte::boden::layout`, Quelle auch für 3D und Mengen).

Der Gebäudeschnitt hat diese Teile aber unabhängig voneinander gezeichnet:

| Befund im Bild | Ursache im Code (vorher) |
| --- | --- |
| Wand je Geschoss als rundum schwarz umrandeter Block | `masonry` zeichnete jeden Wandabschnitt mit eigenem Rechteckrahmen 1,6 |
| Dämmung bildet in Deckenhöhe einen eigenen Kasten | `plattenrand::draw` zeichnete die Randdämmung mit anderer Schraffur (Diagonalen statt Zickzack) und eigenem Rahmen |
| Zickzack je Block neu | Dämmsignatur je Rechteck ab dessen Oberkante berechnet |
| Kasten zwischen FFB und Rohdecke unter der Wand | `plate_section` zeichnete den Wandfuß als eigenes Rechteck mit Rahmen und Schraffur |
| Alle Linien gleich kräftig | Jeder Körper mit eigenem Umriss 1,15–1,6, auch an inneren Fugen |
| Punkte und Dreieck in der Decke | Zuschlagsymbol in `slab`, alle 15 Einheiten. Im Ausschnitt nur einmal sichtbar und damit wie ein Fremdzeichen |
| Graue Linie durch den Deckenrand | Ansichtskante der Laibung hinter dem Schnitt, sichtbar durch die Lücken zwischen den getrennten Körpern |

## Umsetzung

**Ein Zellenmodell für alle geschnittenen Schichten** (`src/schnittbild/zellen.rs`). Wand, Wandfuß, Deckenrand, Tragplatte und Fußbodenaufbau legen ihre Schichten als Zellen mit Baustoff ab. Gefüllt wird sofort, die Linien entstehen am Ende des Geschossstapels aus der Nachbarschaft:

- Grenze zu Luft: Schnittkante, kräftig (1,5)
- Grenze zu anderem Baustoff: Schichtgrenze, dünn (0,45)
- Gleicher Baustoff: keine Linie. Wanddämmung und Randdämmung, Außenputz und Randputz, Wandkern und Wandfuß laufen deshalb durch.

Die Quelle bleibt das Modell. Wandschichten aus dem Wandaufbau, Randkörper aus `schichten::randkoerper`, Wandfüße aus `platte::boden::layout`. Der Wandfuß übernimmt die Schicht der Wand darüber. Der Fußbodenaufbau endet damit an der Innenseite der Wand, die Wand steht auf der Rohdecke. Der Test vergleicht die gezeichnete Dämmbreite mit dem Wandmodell.

**Zeichenregeln** nach DIN 1356-1 und DIN ISO 128 sinngemäß:

- Linienhierarchie: Schnittkante kräftig, Schichtgrenzen dünn, Ansichtskanten weiter fein (unverändert).
- Schraffuren in gemeinsamer Blattphase. Sie laufen über Geschosse und Bauteilgrenzen ohne Versatz.
- Dämmsignatur als durchgehender Zickzack über die Schichtdicke, an festen Blatthöhen. Liegende Trittschalldämmung mit waagrechtem Zickzack, Holzfaser mit enger Schraffur.
- Stahlbeton (Platte und Stahlbetonwand) mit Kreuzschraffur, ohne Zuschlagsymbole. Mauerwerk mit einfacher Schraffur.
- Druck ohne Bedienzeichen: Das aktive Geschoss wird im Druck nicht mehr blau betont (FFB-Linie, Geschossband, Höhenkote, lichte Höhe). In der Arbeitsansicht bleibt die Betonung.

Geändert: `src/schnittbild.rs` (Wand-, Platten-, Wandfuß- und Bodenteile, Aufruf der Kanten), `src/schnittbild/plattenrand.rs` (Zeichnung), neu `src/schnittbild/zellen.rs` und `src/schnittbild/wanddecke.rs` (Abnahmetests). Treppe, Fenster (`window`, BIM-14), Stützen, Leitungen und die Decken aus BIM-12 sind unverändert.

## Abnahme

Geometrietests in `schnittbild::wanddecke`, jeweils in Arbeitsansicht und Druck:

| Fall | Prüfung | Ergebnis |
| --- | --- | --- |
| Außenwand mit WDVS über zwei Geschosse, Stahlbetondecke | Keine überlappenden Schichten. Dämmung von Wandkrone OG bis OK FFB EG ein durchgehender Streifen. Breite gleich Wanddämmung und Randdämmung im Modell. Estrich und Trittschall beginnen an der Wandinnenseite. Wandfuß OG reicht bis OK Rohdecke. Keine Kreise im Schnittbauteil. Zusätzlich der Fensterschnitt aus dem Ausgangsbild | bestanden |
| Holzrahmenwand (Holzfaser, Holzverbundkern) | wie oben mit Holzfaser. Keine Mineralwolle im Schnitt | bestanden |
| Innenwand unter Decke (Wand 9, 12 cm) | Wandkopf EG ohne Spalt an der Deckenunterseite. Wandfuß OG auf der Rohdecke. Estrich endet beidseits an den Wandflächen und läuft nicht unter der Wand durch | bestanden |

Bildausgabe für den Bericht mit `BIM21_BILDER=<Ordner>`. Die Tests schreiben sonst nichts.

| WDVS | Holzrahmenwand | Innenwand |
| --- | --- | --- |
| ![WDVS](Nachher-WDVS.png) | ![Holz](Nachher-Holzrahmen.png) | ![Innenwand](Nachher-Innenwand.png) |

Gesamter Schnitt im Druck: [Nachher-Druck.png](Nachher-Druck.png), vorher in der Arbeitsansicht: [Vorher-Schnitt.png](Vorher-Schnitt.png).

Gesamtlauf `cargo test --workspace --locked --offline --release --no-fail-fast`: 1351 bestanden, 68 ignoriert, 0 Fehler (Hauptprogramm), alle Nebenpakete grün. Die Bilder sind mit Edge ohne Kopfzeile aus den SVG-Ausgaben gerastert und angesehen. Keine Fensterprobe am laufenden Programm. Die Arbeitsansicht kommt aus derselben Zeichenfunktion (`working`) wie im Programm, die egui-Malschicht darüber ist nicht geprüft.

## Offene Punkte

1. **Randbeton bis OK FFB.** Das Modell führt den Randbeton zwischen Wandachse und Dämmung bis OK FFB. Unter dem äußeren Streifen des Wandkerns steht deshalb ein schmaler Betonsteg im Fußbodenaufbau (bei 36,5 cm Wand rund 1 cm breit), sichtbar als kleine Schichtgrenze. Richtig wäre: Randbeton bis OK Rohdecke, darüber Wandfuß. Das ändert Wandmodell, 3D und Mengen gemeinsam und braucht eine Regel zur Zuordnung dieses Wandfußes (Wand oder Platte). Nachzuziehen in BIM-04.
2. **Holzbalkendecke.** Die Geschossplatte kennt nur Stahlbeton (`Plate` ohne Bauart). Eine Holzbalkendecke als Geschossplatte ist nicht modellierbar. Die Decken aus BIM-12 liegen getrennt darüber. Der Holzfall prüft deshalb Holzrahmenwand mit Stahlbetondecke. Fehlende Regel, kein Schnittthema.
3. **Dachrand.** Die Dachplatte endet an der Wandachse. Über dem äußeren Wandstreifen fehlt ein Abschluss (Attika, Ringbalken oder Traufe). Im Schnitt endet die Wand oben offen gegen Luft. Regel gehört zu BIM-13 Dach.
4. **Fensterprofile und Fensterbank** (`window`, BIM-14). Rahmenprofile mit 0,9–0,95 dunklem Umriss wirken im Zoom als dunkle Klötzchen. Die Außenfensterbank mit Tropfkante wirkt wie eine Fahne. Beides ist fachlich vorhanden, die Linienstärke sollte der neuen Hierarchie folgen (Profilschnitt mittel, keine doppelte Zeichnung aus `window` und `oeffnung::ansicht::schnitt`). An BIM-14 gemeldet.
5. **Detailverweise in der Arbeitsansicht.** Eingeklappte Verweise erscheinen als kleiner Punkt neben der Kontur (`schnitt_ui.rs`). Im Druck sind sie vollständige Verweise mit Kreis und gehören dorthin. In der Arbeitsansicht wäre ein Punkt am Bauteil oder nur beim Überfahren klarer. Nicht geändert, Bedienentscheidung für UX.
6. **Abbruchkante.** Wo die Schnittlinie mitten in der Decke endet, zeigt die Platte eine kräftige Schnittkante statt einer Bruchlinie.
7. **Stahlbetonsignatur.** Kreuzschraffur für Stahlbeton als Bürokonvention gewählt. Bitte mit der Vorlage des Büros abgleichen. Die Zuordnung liegt zentral in `zellen.rs`.
8. **Praxistest** am laufenden Programm durch den Nutzer steht aus.
