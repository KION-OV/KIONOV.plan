# BIM-13 Dach und Gaube

Stand 2026-12-18 · Paket BIM-13 · Arbeitsweise laut Koordination direkt auf `main`, nicht gepusht.

## Was neu ist

Das Dach ist jetzt ein eigenes Bauteil mit eigenem Werkzeug im Grundriss. Das Modul liegt unter [`src/baukoerper/dach.rs`](../../src/baukoerper/dach.rs) mit [Flächen und Linien](../../src/baukoerper/dach/flaechen.rs), [Umriss und Zerlegung](../../src/baukoerper/dach/umriss.rs), [Gauben](../../src/baukoerper/dach/gaube.rs), [Fachoperation](../../src/baukoerper/dach/vorgang.rs), [Werkzeug](../../src/baukoerper/dach/werkzeug.rs), [Abnahmetests](../../src/baukoerper/dach/tests.rs) und [Bedientests](../../src/baukoerper/dach/bedientest.rs).

- **Werkzeug.** Palette „Dach“ oder Taste U. Ein Klick ins Gebäude übernimmt den Umriss der Außenwände, außen bündig mit der halben Wanddicke. Alternativ wird der Umriss als Polygon gezeichnet, ein Klick auf den ersten Punkt, Enter oder Rechtsklick schließt ihn. Am Zeiger getippte Zahlen gelten für Neigung, Traufhöhe oder Überstand, Tab wechselt das Feld. Enter ändert das eben angelegte Dach, sonst die Vorgabe für das nächste. Die Infoleiste zeigt Form, Neigung, Traufhöhe, Überstand und Dachtyp.
- **Formen.** Flach (2 % Gefälle), Pult, Sattel, Walm und kombiniert. Jedes Dach besteht aus konvexen Dachteilen, jede Kante eines Teils hat eine Rolle: Traufe, Giebel, Pultfirst oder Anschluss. Jede Traufe spannt eine Ebene auf. Im Teil gilt die tiefste, zwischen Teilen die höchste Ebene. Daraus ergeben sich Grat, Kehle, First, Ortgang und Versatz ohne eigene Eingabe. Ein rechtwinkliger Umriss wie das L-Haus wird in Haupthaus und Flügel zerlegt, die Flügel laufen bis zur Mitte des Haupthauses.
- **Gauben.** Schlepp- oder Satteldachgaube auf einer Traufkante mit Breite, Höhe, Abstand und eigener Neigung. Sie schneidet eine Öffnung in die Dachfläche und liefert eigene 3D-Flächen, Schnittlinien und Mengen.
- **Abläufe.** Punkte mit Namen. Geneigte Teilflächen gehen ganz an den Ablauf, der ihrer Traufmitte am nächsten liegt. Flachdächer werden nach dem nächsten Ablauf aufgeteilt.
- **Wandanschluss.** „Wände ans Dach führen“ setzt für jede Wand unter einer Dachfläche die BIM-10-Operation `wandform_setzen` mit dem Dachkörper als Kopf. Alle Wände zusammen sind ein Verlaufsschritt.
- **Darstellung und Mengen.** Jede Dachfläche wird als Körper (Kind::Roof) mit Schräge im Bauwerksbuch abgelegt. Dadurch zeigen 3D, Schnitt, Mengen und IFC das Dach ohne eigene Pfade. Die Dachaufsicht im Grundriss zeichnet Flächen mit Gefällepfeil, Linienarten und Abläufe. Der Bericht nennt Flächen je Teil, Linienlängen, Schichtmengen des Dachtyps, Gauben und Einzugsflächen.
- **Dachtypen.** Vier Aufbauten (Ziegel auf Sparren, Blech auf Sparren, Flachdach Beton warm, extensives Gründach) in der Typwahl mit Schichtvorschau.
- **Eine Fachoperation.** `Aenderung` deckt Neu, Neigung, Form, Kantenrolle, Traufhöhe, Überstand, Typ, Gaube, Ablauf und Löschen ab. `anwenden` prüft den vollständigen Endstand. `Plan::dach_setzen` übernimmt ihn als einen Verlaufsschritt, Strg+Z nimmt ihn zurück. Kontextmenü, Infoleiste und Werkzeug nutzen nur diese Operation, ein Agent kann sie genauso aufrufen.

## Abnahmefall L-Haus mit Rücksprung

Haupthaus 8 × 8 m, Anbau 4 × 6 m östlich, um 2 m hinter die Hausfront gesetzt: Umriss (0|0), (8|0), (8|2), (12|2), (12|8), (0|8). Traufhöhe 3,0 m, Neigung 35°, Überstand 0,5 m. Haupthaus als Walm, Anbau als Sattel mit Giebel nach Osten. Die Sollwerte sind von Hand gerechnet.

| Prüfung | Ergebnis |
|---|---|
| Zerlegung | Haupthaus (0…8)², Anbau (4…12) × (2…8), Anbaukante zum Haupthaus als Anschluss |
| Grundfläche | 81 + 28 = 109 m² |
| Teilflächen | Haupthaus Süd 20,25, Ost 8,0 (bis auf den Rücksprung verdeckt), West 20,25, Nord 20,25 m²; Anbau Süd 20,125, Nord 20,125 m² |
| Rücksprung in der Aufsicht | Bei (10\|1) kein Dach, bei (10\|1,6) Dach |
| Kehle | (8,5\|1,5) bis (5\|5) |
| First Anbau | (5\|5) bis (12,5\|5) auf T + 3·tan 35° |
| Grate | Zwei durchlaufende Linien, projiziert zusammen 14,5·√2 m |
| Ortgang | 7 m am Anbaugiebel bei x = 12,5 |
| Traufen | 9 + 9 + 9 + 2 + 4 + 4 = 37 m |

### Zwei Schnitte

| Schnitt | Ergebnis |
|---|---|
| A–A bei y = 1 durch den Rücksprung | Dach nur von x = 1,5 bis 10,5. Höhe T − 0,5·tan 35° an beiden Traufen, T + tan 35° an den Graten bei x = 1 und 7 sowie auf der Südfläche dazwischen. Kein Dach vor dem Anbau. |
| B–B bei x = 10 durch den Anbau | Dach von y = 2,5 bis 9,5, First bei y = 5 auf T + 3·tan 35° |

### Abläufe und Teilflächen

| Ablauf | Zugeordnete Teilflächen | Grundfläche |
|---|---|---|
| Fallrohr Südost bei (12,5\|1,5) | Haupthaus Süd und Ost, Anbau Süd und Nord | 68,5 m² |
| Fallrohr Nordwest bei (−0,5\|8,5) | Haupthaus West und Nord | 40,5 m² |

Die Summe ergibt wieder 109 m². Die Dachfläche ist die Grundfläche geteilt durch cos 35°. Beim Flachdach ohne Überstand mit Abläufen bei (2\|4) und (10\|4) liegt die Grenze bei x = 6: 48 und 40 m².

## Tests

`cargo test -p kionov-plan -- baukoerper::dach`: 13 Tests bestanden.

- Abnahme ([tests.rs](../../src/baukoerper/dach/tests.rs)): Zerlegung, Aufsicht mit Rücksprung und Linien, zwei Schnitte, Abläufe am L-Haus, Flachdach-Einzug, alle Formen auf dem Rechteck, Dachkörper je Ebene, rücknehmbare Operation, Gauben mit Mengen, Wandanschluss über BIM-10, Bericht.
- Bedienung mit echter Eingabe ([bedientest.rs](../../src/baukoerper/dach/bedientest.rs)):
  - U, Klick ins L-Haus, 4 2 Enter für 42°, Tab, 3,4 Enter für die Traufhöhe, dreimal Strg+Z bis zum leeren Bauwerksbuch, Esc.
  - Carport als Polygon mit vier Klicks und Schließen am ersten Punkt, Rechtsklick auf den Überstand öffnet das Dachmenü, „Ablauf hier setzen“, der Ablauf erhält die ganzen 30 m², Strg+Z.

Beim Bedientest fiel auf, dass egui bei Tab ohne Fokus dem ersten Bedienelement den Fokus gibt. Das Werkzeug gibt diesen frisch per Tab erhaltenen Fokus wieder ab und wechselt stattdessen das Feld am Zeiger, wie die Maßeingabe der Wand.

## Offen

- Giebelwände, die über den First laufen, werden nicht angeschlossen. BIM-10 braucht dafür eine geteilte Wand. Wände unter Grat oder Kehle werden ebenfalls übersprungen und im Bericht genannt.
- Gauben nur auf achsparallelen Traufen.
- Die Dachfläche der Satteldachgaube wird in den Körpern nicht von der Nettofläche abgezogen, nur in den Mengen.
- Mehrteilige Dächer brauchen einen rechtwinkligen oder konvexen Umriss. Schräge Grundrisse gehen als Flach- oder Pultdach.
- Der alte Hausausbau (H1) erwartet weiterhin genau einen Dachkörper.
- Fensterprobe mit Bildschirmfoto steht noch aus. HEAD kompiliert zurzeit nicht, weil CAD-13 und BIM-16 auf noch nicht eingecheckte Teile von BIM-12 und CAD-13 verweisen. Im Arbeitsbaum laufen alle 13 Dachtests.

## Berührungspunkte

- `Body.check` erlaubt `ridge` bis 1,0 statt 0,5, damit eine Dachfläche als einseitig geneigter Körper abgelegt werden kann.
- `Fit.daecher` im Hausausbau, `Rahmen.dach` für den Werkzeugzustand, `Ziel::Dach` im Kontextmenü.
- Einhängepunkte in `flaeche.rs`, `palette.rs`, `infoleiste.rs` und `kontext.rs` sind je eine Zeile oder ein Zweig und mit „BIM-13“ markiert.
