# BIM-04 · Nachgang Deckenrand: Randbeton bis OK Rohdecke

Stand 20. Dezember 2026 · Paket BIM-04 (Nachgang aus BIM-21) · paralleler Lauf auf `main`

## Anlass

Im Gebäudeschnitt durch Außenwand und Geschossdecke blieb unter dem Wandkern ein etwa 1 cm breiter Betonsteg zwischen OK Rohdecke und OK Fertigfußboden stehen (BIM-21, [Schnitt](../BIM-21/Schnitt.md), offener Punkt 1). Der Schnitt zeichnete richtig, was das Modell lieferte. Der Fehler lag im Schichtmodell aus BIM-04.

| Vorher (BIM-21) | Nachher |
| --- | --- |
| ![Vorher](../BIM-21/Nachher-WDVS.png) | ![Nachher](Nachher-Randfuss.png) |

Ausschnitt: Haus am Hof mit kopiertem Obergeschoss, WDVS an allen Außenwänden, Schnittlinie von −1,50/0,30 nach 2,50/0,30, Blatt 395–485 × 150–270, achtfach (Druck). Das Bild entsteht im Test mit `BIM04_BILDER=<Ordner>` als SVG.

Vergrößert am Wandfuß des Obergeschosses, links vorher, rechts nachher:

![Vergleich](Vergleich-Steg.png)

## Ursache

`schichten::Wand::platte` legt vor der Plattenkante (Wandachse) drei Randkörper an: Randbeton von der Achse bis zur Außenseite des Wandkerns, Randdämmung und Randputz. Alle drei reichten von UK Platte bis OK FFB. Hinter der Achse steht die Wand dagegen auf der Rohdecke, der Bodenaufbau spart ihren Fuß aus (`platte::boden::layout`). Bei einer 36,5er Wand mit WDVS liegt die Achse rund 1 cm vor der Außenseite des Kerns. Dieser Streifen war zwischen Rohdecke und FFB Beton statt Wandkern.

## Korrektur im Schichtmodell

- **Randbeton** endet an OK Rohdecke (`−finish` unter OK FFB). Menge „Plattenrand“ damit nur in Rohdeckendicke.
- **Neuer Randkörper `Lage::Randfuss`** im selben Grundriss wie der Randbeton, von OK Rohdecke bis OK FFB, mit dem Baustoff des Wandkerns. Er gehört zur Wand (eigene Mengenposition mit Randkennung), nicht zur Platte, weil er außerhalb der Plattenkontur liegt.
- **Randdämmung und Randputz** laufen unverändert bis OK FFB durch.
- **3D** (`raum.rs`): Randfuß in der Farbe des Wandkerns. **Schnitt** (`schnittbild.rs`, `plattenrand::fuesse`): Der Randfuß wird zusammen mit dem übrigen Wandfuß gezeichnet und übernimmt die Schicht der Wand darüber. Damit läuft der Kern im Schnitt ohne Fuge bis auf die Rohdecke. **Plan**, Wandform und Katalogmengen behandeln ihn wie die übrigen Randkörper.

Die Wand steht damit auf ganzer Kernbreite auf der Rohdecke. Der Fußbodenaufbau endet wie bisher an der Wandinnenseite.

## Abnahme

| Fall | Prüfung | Ergebnis |
| --- | --- | --- |
| Modell und Mengen (`schnittbild::randfuss::randbeton_endet_an_ok_rohdecke_und_wandfuss_steht_davor`) | Randbeton von UK Platte bis OK Rohdecke, Randfuß von OK Rohdecke bis OK FFB in gleichem Grundriss. Dämmung und Putz bis OK FFB. Plattenrand = Fläche × Rohdeckendicke, Randfuß = Fläche × Aufbauhöhe, Summe unverändert. Wandkernmenge über OK FFB unverändert | bestanden |
| Gebäudeschnitt, Arbeitsansicht und Druck (`schnittbild::randfuss::schnitt_ohne_betonsteg_unter_dem_wandkern`) | Keine Betonzelle über OK Rohdecke im Bereich von Wandkern und Innenputz. Wandfuß deckt Kern und Innenputz lückenlos bis zur Rohdecke. Randbeton beginnt an OK Rohdecke unter der Kernaußenkante | bestanden |
| 3D-Körper (`raum::randfuss::randbeton_im_3d_bis_ok_rohdecke`) | Randbetonkörper von UK Platte bis OK Rohdecke, darüber genau ein Wandfuß in Kernfarbe bis OK FFB im gleichen Grundriss | bestanden |
| BIM-21-Abnahme (`schnittbild::wanddecke`) | Unverändert grün, keine überlappenden Zellen | bestanden |

Gesamttest: siehe Abschnitt Stand.

## Stand

Gesamttest im Release-Profil (`cargo test --workspace --locked --offline --release`): 1472 bestanden, 0 fehlgeschlagen, 68 ignoriert (Hauptprogramm 1356, Kerne 46, 18 und 50, Testbinärdateien 1 und 1). Geprüft auf einer Kopie von `300ae44` mit ausschließlich den Änderungen dieses Nachgangs, weil der gemeinsame Arbeitsordner zu diesem Zeitpunkt unfertige Änderungen anderer Pakete enthielt, die nicht kompilierten.

Geändert: `src/schichten.rs` (Randkörper), `src/raum.rs` (3D-Farbe), `src/schnittbild.rs` und `src/schnittbild/plattenrand.rs` (Wandfuß vor der Plattenkante), `src/planbild.rs`, `src/schichten/wandform.rs`, `src/typen/stoffe/mengen.rs`, `src/greifen/ansicht/schnitt.rs` (neue Lage wie übrige Randkörper). Neu: `src/schnittbild/randfuss.rs`, `src/raum/randfuss.rs`.

## Offene Punkte

1. **Wand auf Estrich.** Steht die Wand nach Wahl „Estrich“ auf dem Estrich (`Foot::Estrich`), liegt innerhalb der Platte nur der Belag unter ihr. Der Randfuß vor der Plattenkante reicht weiterhin bis zur Rohdecke. Für diesen seltenen Fall an der Außenwand fehlt eine Regel.
2. **Zuordnung in der Mengenliste.** Der Wandfuß hinter der Achse erscheint als P-Position der Platte („Wandfuß · Baustoff“, Annahme), der Randfuß vor der Achse als W-Position der Wand mit Randkennung. Fachlich ist beides Wandbaustoff unter OK FFB. Eine gemeinsame Darstellung wäre klarer, ändert aber die Mengenliste aus MEN-01.
3. **Praxistest** am laufenden Programm durch den Nutzer steht aus.
