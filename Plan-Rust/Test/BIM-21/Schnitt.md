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

## Zweiter Durchgang: Dachrand, Dach und Bruchlinie

Stand 20. Dezember 2026. Auftrag der Koordination: Dachrand mit Abschluss, Anschluss der Wand- und Dämmschichten an das Dach, Bruchlinie am Schnittende, wenn passend die Detailverweise der Arbeitsansicht. Den Randbeton-Steg aus Punkt 1 des ersten Durchgangs hat BIM-04 beseitigt (8669d99).

### Befund

| Befund im Bild | Ursache |
| --- | --- |
| Die Dachplatte liegt wie ein Deckel auf der Wand, außen endet die Wand oben offen | Die Dachplatte endet wie jede Geschossplatte an der Wandachse. Für sie legte niemand Randkörper an. `schichten::Wand::platte` kennt nur die Platte des eigenen Geschosses. |
| BIM-13-Dach als einfarbiger, dünn umrandeter Block | `body_spans` zeichnete jeden Körperschnitt als Viereck ohne den Schichtaufbau des Dachtyps. |
| Wände unter einem BIM-13-Dach enden an der Geschosshöhe, das Dach schwebt darüber | Der Schnitt kannte den Wandkopf aus BIM-10 (`Profile.head`) nicht. |
| An der Traufe durchdringen sich Dach, Wandkrone, Dachplatte und Dachrand | BIM-13 misst die Traufhöhe an der Dachhaut in der Wandflucht. Die ganze Dachdicke liegt darunter. |
| Die Schnittlinie endet mitten in der Decke mit kräftiger Kante | Jede Zelle gegen Luft wurde als Schnittkante gezeichnet. |

### Umsetzung

- **Dachrand im Modell** (`schichten.rs`): Wände des obersten Geschosses bekommen vor der Dachplatte Plattenrand, Randdämmung und Putz bis OK Dachplatte (`Wand::dachrand`). Die Fassade schließt bündig mit der Dachoberkante ab.
  - Dieselbe Quelle dient dem Schnitt (`dachrandkoerper`), 3D (Randkörper des Wandmodells) und den Mengen.
  - Die Mengen haben eigene Zeilen „Dachrand“, „Dachrand · Mineralwolle“ oder „· Holzfaser“ und „Dachrandputz“, getrennt von Sockel und Deckenrand.
  - Wände, die BIM-10 bis ans Dach führt, laufen selbst weiter und bekommen keinen Dachrand.
- **Dach aus BIM-13 in Schichten** (neu `schnittbild/dachschnitt.rs`): Jede geschnittene Dachfläche wird nach dem Dachtyp in geneigte Zellen zerlegt. Die Zellen haben senkrechte Seiten und geneigte Ober- und Unterkanten. Traufe und Ortgang enden damit lotrecht wie im Modell. Die Baustoffklasse folgt aus dem Schichtnamen: Deckung, belüftete Ebene, Holzfaser, Dämmung, Abdichtung und Dampfsperre, Stahlbeton, Brettsperrholz, Schalung, Gipskarton.
- **Gemeinsames Kantensystem** (`zellen.rs`): Geneigte Zellen nehmen an der Nachbarschaftsprüfung teil.
  - Es gelten dieselben Regeln wie bei Wand und Decke: kräftige Kante gegen Luft, dünne Schichtgrenze gegen andere Baustoffe, gleiche Dämmung ohne Fuge.
  - Die Schraffur bleibt in Blattphase und wird an die Neigung gekappt. Die Dämmsignatur läuft entlang der Neigung, im Wandkopf senkrecht.
- **Vorrang des Dachs:** Das Dach schneidet die darunterliegenden Schichten von Wand, Dachrand und Dachplatte ab (`Zellen::ausschneiden`). Die Wandschichten enden damit ohne Luft an der Dachunterseite.
- **Wandköpfe nach BIM-10:** Zum Dach geführte Wände laufen mit allen Schichten bis an die Dachunterseite, abzüglich der Fuge. Über der Dachplatte beginnt die Verlängerung auf OK Dachplatte, außerhalb davon direkt auf der Wandkrone.
- **Bruchlinie** nach DIN ISO 128-2: Wo die Schnittlinie in einem Bauteil endet, steht statt der Schnittkante eine schmale Linie (0,35) mit Knick. Sie ragt etwas über die Bauteilkanten hinaus, je Platte eine Bruchlinie.
- **Ecken der Schnittkante** sind geschlossen. Kräftige Kanten stehen eine halbe Strichbreite über.
- **Detailverweise in der Arbeitsansicht** (`schnitt_ui.rs`): Auch im Ruhezustand erscheint ein kleiner Kreis mit Nummer (D01 usw.) an einer feinen Hinweislinie statt eines Punkts. Beim Überfahren, bei Auswahl und im Detailmodus bleibt der große Kreis.
  - Begründung: Ein Punkt neben der Kontur liest sich wie ein Zeichenfehler oder Fangpunkt. Er sagt nicht, dass dort ein Detail hinterlegt ist.
  - DIN 1356-1 kennt den Detailhinweis als Kreis mit Nummer.
  - Kleiner, dünner und ohne Füllfarbe tritt er hinter die Bauteile zurück. Klickfläche und Verhalten sind unverändert.

### Abnahme

| Fall | Prüfung | Ergebnis |
| --- | --- | --- |
| Außenwand WDVS über zwei Geschosse, Hausdachplatte | Dämmstreifen von OK Dachplatte bis OK FFB EG durchgehend. Randputz bis OK Dachplatte. Mengenzeilen „Dachrand…“ im OG mit Volumen, im EG keine. Am Schnittende rechts keine kräftige Kante, mindestens drei Bruchlinien | bestanden |
| Satteldach 35° aus BIM-13, Ziegel auf Sparren, Traufe 3,20 m über OG, Überstand 0,50 m | Kein einfarbiger Dachblock. Je Dachfläche sechs Schichten: Deckung, zwei belüftete Ebenen, Holzfaser, Dämmung, Gipskarton. Wände über BIM-10 geführt, jeder Wandkopf schließt ohne Luft an die unterste Dachschicht an. Keine Überlappung, auch nicht an der Traufe | bestanden |
| Flachdach aus BIM-13, Beton Warmdach | Deckung, Abdichtung, Dämmung und Stahlbeton als Schichten | bestanden |
| Bisherige Fälle WDVS, Holzrahmen, Innenwand | unverändert | bestanden |

| Vorher (Stand nach dem ersten Durchgang) | Nachher |
| --- | --- |
| ![Vorher Dachrand](Vorher-Dachrand.png) | ![Nachher Dachrand](Nachher-Dachrand.png) |

Satteldach im Gesamtschnitt:

![Satteldach](Nachher-Satteldach.png)

| Traufe links (Wand über dem Fenster, nicht geführt) | Wandkopf rechts (geführt) | Flachdach |
| --- | --- | --- |
| ![Traufe](Nachher-Traufe.png) | ![Wandkopf](Nachher-Wandkopf.png) | ![Flachdach](Nachher-Flachdach.png) |

Vorher zeigte der Gesamtschnitt das Satteldach als hellbraunen Block über der Dachplatte. Die Wände endeten an der Geschosshöhe. Ein Vorher-Bild dieses Falls liegt nicht bei, weil der Fall erst in diesem Durchgang als Test entstanden ist. Das Vorher-Bild zum Dachrand ist ein Ausschnitt aus dem Druckbild des ersten Durchgangs.

Gesamtlauf `cargo test --workspace --locked --offline --release --no-fail-fast` am gemeinsamen Arbeitsbaum: 1406 bestanden, 68 ignoriert, 7 Fehler im Hauptprogramm, alle Nebenpakete grün. Zwei der Fehler kamen vom neuen Dachrand: `raum::randfuss` und `schnittbild::randfuss` zählten im obersten Geschoss einen zweiten Randbetonkörper. Beide Prüfungen klammern den Dachrand über der Wand jetzt aus. Im Nachlauf sind `randfuss` und `wanddecke` grün. Die übrigen fünf Fehler gehören zu laufender, nicht committeter Arbeit anderer Pakete: vier im Innenausbau (BIM-17, `ausbau::tests`, `schnittbild::ausbau`) und einer im Detailauftrag (`anschlussserie`, DET-01). Beide Pakete sind informiert. Die Bilder sind mit Edge aus den SVG-Ausgaben gerastert und angesehen. Den Detailverweis der Arbeitsansicht zeichnet egui direkt, ohne Probebild.

## Offene Punkte

Stand nach dem zweiten Durchgang. Erledigt sind Randbeton bis OK FFB (BIM-04), Dachrand, Abbruchkante und Detailverweise der Arbeitsansicht.

**Randbeton unter dem Wandfuß, nachgesehen am 28. Dezember.** Der Punkt ist im Modell erledigt. Der Randbeton endet an der Oberkante der Rohdecke, darüber steht der Wandfuß im Baustoff des Wandkerns. Das prüfen `schnittbild::randfuss` für Modell, Mengen, Arbeitsansicht und Druck sowie `raum::randfuss` für 3D, beschrieben im [Bericht BIM-04](../BIM-04/Deckenrand.md). Geändert wurde hier nichts. Im IFC fehlen Randbeton, Wandfuß, Randdämmung und Randputz noch: Die Geschossplatte endet dort an der Wandachse, die Wand beginnt an OK FFB.

1. **Holzbalkendecke.** BIM-04 baut sie gerade auf Grundlage der Schichtzellen. Der Holzfall dieses Pakets prüft weiter eine Holzrahmenwand mit Stahlbetondecke.
2. **Fensterprofile und Fensterbank** (BIM-14). BIM-14 hat sie in 4611919 und 28d7582 nachgezogen. Hier ist das nicht erneut geprüft.
3. **Hausdachplatte unter einem BIM-13-Dach.** Unter einem geneigten Dach gilt die Dachplatte als oberste Geschossdecke, das Dach liegt seit dem 26. Dezember auf ihr auf. Für Flachdächer gibt es den Dachtyp „Warmdach auf Dachplatte“ ohne eigenen Beton. Bestehende Flachdächer mit „Beton, Warmdach“ über einer Dachplatte zeigen den Beton weiter doppelt, bis der Typ getauscht wird.
4. **Traufe.** Auflagerhöhe und Attika sind am 26. Dezember in [BIM-13](../BIM-13/Dach.md#wandanschluss-auflager-und-attika) ergänzt. Rinne, [Fußpfette und Traufbrett](../BIM-13/Dach.md#fußpfette-und-traufbrett) sind am 28. Dezember dazugekommen und erscheinen im Schnitt. Offen bleibt der Dämmanschluss an die Sparrendämmung.
5. **Dachdicke.** Korrigiert am 26. Dezember: Der Hinweis, die Schichten seien bei 35° rund 18 % zu dünn, war falsch. Der Dachkörper rechnet die Dachtypdicke senkrecht zur Fläche. Das prüft jetzt ein Test (415 mm senkrecht, 507 mm lotrecht).
6. **Sparren und Dämmung in einer Schicht.** „Sparren mit Mineralwolle“ ist als Dämmung gezeichnet. Quer geschnittene Sparren wären eigene Holzquerschnitte. Es fehlt eine Regel zum Sparrenabstand.
7. **Giebelwände unter dem First.** Erledigt am 26. Dezember. Das Dach führt die Außenwände selbst über First, Grat und Kehle bis an seine Unterseite, im Schnitt mit allen Schichten.
8. **Wandform im Schnitt.** Übernommen wird nur der Wandkopf aus BIM-10. Bogen, Neigung und Laibungsaufweitung der Wandform erscheinen im Gebäudeschnitt nicht.
9. **Stahlbetonsignatur.** Die Kreuzschraffur bleibt, bis die Bürovorlage da ist. Die Zuordnung liegt zentral in `zellen.rs`.
10. **Praxistest** am laufenden Programm durch den Nutzer steht aus. Auch die Detailverweise der Arbeitsansicht sind nur im Code und an der Zeichenfunktion geprüft, nicht im Fenster.
