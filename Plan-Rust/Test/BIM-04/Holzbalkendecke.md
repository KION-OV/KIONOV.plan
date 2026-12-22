# BIM-04 · Nachgang: Holzbalkendecke als Geschossplatte

Stand 20. Dezember 2026 · Paket BIM-04 (Nachgang aus BIM-21) · paralleler Lauf auf `main`

## Anlass

Der BIM-21-Schnitt ([Bericht](../BIM-21/Schnitt.md)) nannte als offenen Punkt, dass sich eine Holzbalkendecke nicht als Geschossplatte anlegen ließ. Jede Geschossdecke war eine Stahlbetonplatte. Dieser Nachgang ergänzt die Balkenlage als Option der Platte. Schnitt, 3D, Mengen und Deckenrand leiten sich daraus ab.

| Schnitt quer zu den Balken | Schnitt längs zu den Balken |
| --- | --- |
| ![Quer](Holzbalkendecke-quer.png) | ![Längs](Holzbalkendecke-laengs.png) |

Beide Bilder zeigen den Druck des Gebäudeschnitts am Beispielhaus. Die Decke über dem Erdgeschoss ist mit der Standard-Balkenlage belegt, links steht die Außenwand mit WDVS. Quer liegen die geschnittenen Balken im Achsabstand von 62,5 cm, dazwischen der Einschub, darüber der Hohlraum. Längs ist das Gefach geschnitten, der nächste Balken steht dahinter in Ansicht. Am Rand liegt die Randbohle auf dem Wandkern des Erdgeschosses auf.

## Modell

- **Balkenlage** (`src/platte/balken.rs`): Breite, Höhe, Achsabstand, Richtung, Einschub (Dämmung), Beplankung und Untersicht. Die Standardwerte sind 10/20 cm, e = 62,5 cm, 10 cm Einschub, 22 mm Beplankung und 25 mm Untersicht. `pruefe` begrenzt die Werte auf übliche Bereiche. Die Balken liegen ab der Plattenkante im Achsabstand und werden an der Plattenkontur geschnitten.
- **Platte** (`gebaeude::Plate::holz`): optional. Mit Balkenlage gilt Rohdecke = Untersicht + Balkenhöhe + Beplankung. Fußbodenaufbau und Höhenlogik bleiben unverändert. Ein Dach kann keine Balkenlage tragen. Die Prüfung meldet eine Rohdeckendicke, die nicht zur Balkenlage passt.
- **Bedienung** (Deckenaufbau im Inspektor, `flaeche/teilung/decke.rs`): Schalter „Holzbalkendecke“ mit den Werten der Balkenlage. Die Rohplatte ist dann gesperrt und folgt der Balkenlage. Die Änderung läuft über `ebenen::revise_layers` wie jede andere Aufbauänderung.

## Deckenrand und Auflager

Der Rand folgt der Logik des Randbetons ([Deckenrand](Deckenrand.md)):

- Vor der Plattenkante reicht der Wandkern als `Lage::Randfuss` von UK Platte bis UK Balken. Das ist das Auflager.
- Darüber liegt die **Randbohle** (`Lage::Randholz`) bis OK Rohdecke.
- Von dort bis OK FFB steht wie bisher der Wandfuß.
- Im Schnitt reicht über einer Wand des Geschosses darunter deren Schicht bis UK Balken, darüber liegt der Randbalken aus Holz.

## Wechsel an Treppenloch und Luftraum

Nachgang vom 20. Dezember 2026. Vorher liefen die Balken in 3D und in den Laufmetern durch Treppenloch, Luftraum und Rücksprung hindurch. Jetzt gilt:

- Die Aussparungen sind das Treppenloch der Treppe darunter sowie die Konturen von Lufträumen und Rücksprüngen (`platte::balken::im_geschoss`). Maßgebend ist das Rechteck der Aussparung in Balkenrichtung.
- Ein Balken, dessen Querschnitt die Aussparung berührt, endet an der Außenseite des Wechsels, also eine Balkenbreite vor der Lochkante.
- Der **Wechsel** liegt quer zu den Balken außen an beiden Lochkanten. Er spannt zwischen den Seiten der beiden Nachbarbalken, die das Loch seitlich begrenzen. Fehlt ein Nachbarbalken, reicht er bis zur Plattenkante. Liegt eine Lochkante an der Plattenkante, entfällt der Wechsel dort.
- Ein Loch, das zwischen zwei Balken Platz hat, braucht keinen Wechsel.
- **3D**, **Schnitt**, **Mengen** und **Inspektor** verwenden dieselbe Verlegung (`Balkenlage::verlegen`). Im Schnitt werden Balken und Wechsel als Rechtecke geschnitten. Damit erscheint der Wechsel im Längsschnitt geschnitten an der Lochkante. Die Mengenzeile „Holzbalken“ nennt die Laufmeter mit dem Anteil der Wechsel.

![Wechsel](Holzbalkendecke-Wechsel.png)

Längsschnitt durch das Treppenloch des Beispielhauses. Links und rechts der Öffnung ist je ein Wechsel geschnitten. Im Gefach steht der nächste Balken in Ansicht.

## Schnitt, 3D und Mengen

- **Schnitt** (`src/schnittbild/holzdecke.rs`): Die Zellen kommen aus dem BIM-21-Zellenmodell. Dieses ist nur um die Baustoffe `Holz` (Kreuzschraffur) und `Holzwerkstoff` erweitert. Ab etwa 10° Abweichung von der Balkenrichtung gilt der Schnitt als Querschnitt.
- **3D** (`src/raum/holzdecke.rs`): Jedes Balkenstück ist ein Körper zwischen UK Balken und UK Beplankung. Die Plattenstirn zeigt Untersicht, Balkenlage und Beplankung in eigenen Farben.
- **Mengen** (`mengen.rs`): Die P-Zeile heißt „Holzbalkendecke“. Darunter stehen Untersicht, „Holzbalken b/h“ mit Laufmetern und Achsabstand, Einschub und Beplankung. Die Randbohle erscheint als eigene Randposition der Wand.

## Abnahme

| Fall | Prüfung | Ergebnis |
| --- | --- | --- |
| Balkenlage (`platte::balken::tests`) | 5 × 4 m: 6 Balken, 30 lfm in Richtung 0°, 7 Balken, 28 lfm bei 90°. Holzvolumen, Einschub und Beplankung aus den Laufmetern. Die Schichten schließen lückenlos an OK Rohdecke an | bestanden |
| Schnitt quer (`schnittbild::holzdecke::tests::quer_…`) | Arbeitsansicht und Druck: 4 geschnittene Balken mit Breite, Höhe und Achsabstand der Balkenlage, Einschub auf UK Balken, Beplankung über den Balken, Untersicht darunter, Wand des Erdgeschosses bis UK Balken mit Randbalken darüber, kein Beton in der Balkenlage | bestanden |
| Schnitt längs (`schnittbild::holzdecke::tests::laengs_…`) | Kein geschnittener Balken im Gefach, Einschub über die ganze Gefachlänge | bestanden |
| Wechsel (`platte::balken::tests::wechsel_…`) | 5 × 4 m mit Loch 1,0 × 1,3 m: zwei getroffene Balken enden bei x = 1,9 und 3,1 m, zwei Wechsel von 1,775 m zwischen den Nachbarbalken, Laufmeter und Gefachfläche mit Wechseln. Loch an der Plattenkante mit einem Wechsel, schmales Loch zwischen zwei Balken ohne Wechsel | bestanden |
| Schnitt durch das Treppenloch (`schnittbild::holzdecke::tests::laengs_durch_das_treppenloch_…`) | Arbeitsansicht und Druck: genau zwei Wechsel in voller Balkenhöhe, Achsabstand = Lochbreite + Balkenbreite, kein Holz und kein Einschub in der Öffnung | bestanden |
| 3D (`raum::holzdecke::tests`) | Mit Treppe: ein Körper je Balken- und Wechselstück zwischen UK Balken und UK Beplankung, Volumensumme = Holzvolumen der Verlegung, Balken am Treppenloch kürzer, Randbohlen von UK Balken bis OK Rohdecke, Stirnbänder der Platte, Erdgeschossplatte ohne Holz | bestanden |
| Bestehende Schnitte (`schnittbild::wanddecke`, `schnittbild::randfuss`, `raum::randfuss`) | Unverändert grün | bestanden |

## Stand

Gesamttest im Release-Profil (`cargo test --workspace --locked --offline --release`): 1494 bestanden, 0 fehlgeschlagen, 68 ignoriert. Davon entfallen 1378 auf das Hauptprogramm, 46, 18 und 50 auf die Kerne und je 1 auf die zwei Testbinärdateien. Geprüft wurde eine Kopie von `HEAD` (`20a193d`) mit ausschließlich den Änderungen dieses Nachgangs. Im gemeinsamen Arbeitsordner schlagen vier Tests in `ausbau`, `schnittbild::ausbau` und `anschlussserie` fehl. Sie gehören zu uncommitteten Änderungen anderer Pakete und setzen keine Balkenlage.

Geändert: `src/gebaeude.rs`, `src/ebenen.rs` (Balkenlage an der Platte), `src/schichten.rs` (Randbohle und Auflager), `src/schnittbild.rs`, `src/schnittbild/zellen.rs` und `src/schnittbild/plattenrand.rs` (Schnitt), `src/raum.rs` mit `raum/gpu/sicht.rs` und `raum/navigation.rs` (3D), `src/mengen.rs` (Mengen), `src/flaeche/teilung/decke.rs` (Inspektor), `src/platte.rs`, `src/planbild.rs`, `src/schichten/wandform.rs`, `src/typen/stoffe/mengen.rs`, `src/greifen/ansicht/schnitt.rs` (neue Lage). Neu: `src/platte/balken.rs`, `src/schnittbild/holzdecke.rs`, `src/raum/holzdecke.rs`.

Nachgang Wechsel: Gesamttest im Release-Profil auf einer Kopie von `6e2d32a` mit ausschließlich diesen Änderungen: 1496 bestanden, 0 fehlgeschlagen, 68 ignoriert (Hauptprogramm 1380, Kerne 46, 18 und 50, Testbinärdateien je 1). Gebaut in einem eigenen Build-Verzeichnis, weil das gemeinsame `target` durch parallele Läufe belegt war. Geändert: `src/platte/balken.rs`, `src/mengen.rs`, `src/flaeche/teilung/decke.rs`, `src/raum.rs`, `src/raum/holzdecke.rs`, `src/schnittbild.rs` (Übergabe der Aussparungen an den Plattenschnitt), `src/schnittbild/holzdecke.rs`.

## Offene Punkte

1. **Innere Auflager im Schichtmodell.** Über Innenwänden entsteht das Auflager nur im Schnitt. Das Schichtmodell führt dort keinen eigenen Körper. 3D und Mengen zeigen an dieser Stelle die Balkenlage über der Wand.
2. **Aussparungen mit freier Kontur.** Wechsel folgen dem Rechteck der Aussparung in Balkenrichtung. Bei schrägen oder L-förmigen Lufträumen reichen die Balken daher nicht bis an jede Kante. Verstärkte Wechselträger (doppelte Nachbarbalken) und Auflagerdetails der Wechsel sind nicht modelliert.
3. **Einzelwanddetail.** Das Detail einer Wand (`floors()` mit `Spec`) zeichnet die Decke weiterhin als Betonplatte.
4. **Hohlraum im Schnitt.** Der Hohlraum über dem Einschub hat die kräftige Schnittkante gegen Luft. Das folgt der BIM-21-Regel, kann aber gegenüber der Bürovorlage zu schwer wirken.
5. **Praxistest** am laufenden Programm durch den Nutzer steht aus.
