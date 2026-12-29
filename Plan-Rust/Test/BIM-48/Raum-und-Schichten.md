# BIM-48 · Wandformen in Mengen, Räumen und Stößen

Stand 29. Dezember 2026. Alle Prüfmodelle sind synthetisch. Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und wurden vor dem ersten Lauf festgelegt.

## Was neu ist

- **Schichtmengen.** Jede Schichtzeile zählt das Volumen ihres wirklichen Körpers. Raumbuch, Mengenauszug, mitlaufende Kosten und IFC lesen dieselbe Ableitung. Die Herleitung nennt bei solchen Wänden „nach der Wandform“.
- **Räume.** Fläche und Umfang gelten am Wandfuß entlang der wirklichen Wandseite. Der Inhalt folgt der Fläche in jeder Höhe, die Wandfläche wird in der Neigung gemessen. Türen und Fenster zählen auf der Wandseite des Raums. Nummern, Reihenfolge und Stempel der Räume bleiben.
- **Offene Werte.** Schließen sich die Wandkanten eines Raums nicht, gilt am Boden die Fläche bis zu den Wandachsen. Inhalt und Wandfläche stehen als offen, wenn sie sich in der Höhe nicht bestimmen lassen.
- **Plattenkante.** Beim Übernehmen eines Bogens folgen Geschossplatte und Dachplatte im selben Schritt. Strg+Z nimmt beides zurück. Randbeton, Randdämmung und Randputz laufen am Bogen mit. Hülle und Brutto-Grundfläche folgen der Außenseite.
- **Stöße.** Wände, die im Winkel an eine geneigte Wand anschließen, enden an ihrer Seite, in Mengen, 3D und Schnitt. An einem Bogen gilt der Schnittpunkt der wirklichen Wandseiten.
- **Schnitt.** Räume reichen von Wandseite zu Wandseite. Blech und Fensterbank stehen auch an gebogenen und geneigten Wänden.
- **Griffe und Ausblenden.** Die Griffe einer Öffnung liegen auf dem Bogen. Beim Ausblenden verschwinden auch die freien Flächen einer geneigten Wand und ihrer Fenster.
- **IFC.** Räume neben geneigten Wänden stehen als geschlossener Körper mit dem gerechneten Inhalt in der Datei. In Projekten mit Wandformen trägt jede geschichtete Wand die Volumen von Außenputz, Dämmung, Tragschicht und Innenputz.

Bedienung und KI-Agent nutzen weiter dieselbe Fachoperation. Das Dateiformat hat sich nicht geändert. Ein älteres Projekt behält seine gerade Plattenkante am Bogen. Der Arbeitsbereich „Wandformen“ weist darauf hin, erneutes Übernehmen zieht die Kante nach.

## Abnahme gegen die Handrechnung

Raum 6 × 5 m auf den Wandachsen, eine Wand mit 1 m Stich, eine mit 10 cm Neigung je Meter, zwei Türen.

| Größe | Sollwert | Verglichen in | Test |
|---|---:|---|---|
| Raumfläche | 30,804284 m² | Raumermittlung, Raumbuch, Einheiten, IFC | `raum_mit_bogen_und_neigung_wie_von_hand`, `raum_und_schichtmengen_wie_im_raumbuch` |
| Umfang | 21,341382 m | Raumermittlung, Raumbuch | wie oben |
| Inhalt | 75,229459 m³ | Raumermittlung, Raumbuch, IFC-Angabe und IFC-Körper | wie oben |
| Wandseiten netto | 48,652053 m² | Raumbuch | `raum_mit_bogen_und_neigung_wie_von_hand` |
| Außenputz | 0,806962 m³ | Mengen, Kosten, IFC | `jede_schicht_wie_von_hand`, `kosten_rechnen_mit_denselben_schichtmengen` |
| Dämmung | 5,277482 m³ | Mengen, Kosten, IFC | wie oben |
| Tragschicht | 8,563298 m³ | Mengen, Kosten, IFC | wie oben |
| Innenputz | 0,730876 m³ | Mengen, Kosten, IFC | wie oben |
| Platte und Dachplatte | 34,087528 m² | Geschossplatte | `huelle_und_platte_wie_von_hand` |
| Brutto-Grundfläche | 37,534731 m² | Einheiten und Flächen | wie oben |
| Raum im Schnitt | 2,15 bis 7,85 m | Schnitt | `raum_im_schnitt_folgt_den_wandseiten` |
| Alle vier Wände in 3D | 15,378618 m³ | Szene | `stoesse_im_abnahmeraum_schliessen` |

### Gerade Wände

- `gerader_raum_wie_von_hand` rechnet denselben Raum ohne Formen: 26,79 m², 66,975 m³ und die vier Schichten.
- `gerade_waende_behalten_exakt_ihre_werte` vergleicht Schichten, Räume, Raumbuch und mitlaufende Mengen mit und ohne Wandform an einer entfernten Wand. Die Werte müssen in jeder Stelle gleich sein.
- `gerader_raum_bleibt_ein_einfacher_koerper` prüft die IFC-Datei.
- Eine gerade Wand, die an eine geneigte oder gebogene stößt, ändert sich am Stoß. Das ist gewollt.

## Prüfstand

Programm und Tests lassen sich übersetzen. Die Tests sind geschrieben und noch nicht ausgeführt, die Werte in der Tabelle sind also Sollwerte und noch keine Ergebnisse. Sie laufen gemeinsam mit den anderen Paketen.

```sh
cargo test --locked --release -p kionov-plan wandform
cargo test --locked --release -p kionov-plan raum
cargo test --locked --release -p kionov-plan kview
```

Für den Schutz gerader Wände zählen im gemeinsamen Lauf auch alle vorhandenen Tests zu Schichten, Räumen, Listen, Einheiten, Schnitt und IFC.

### Prüfbilder

Vorbereitet, noch nicht aufgenommen: `Wandformen-Raum-Grundriss`, `Wandformen-Raum-Schnitt`, `Wandformen-Raum-3D`, `Wandformen-Fensterbank`.

## Grenzen

- **Fluchtende Stöße.** Wände in einer Flucht mit verschiedener Neigung werden nicht verschnitten. Der Arbeitsbereich nennt diese Stöße.
- **Volumen am Bogenstoß.** Die Stirnfläche einer Bogenwand weicht höchstens 0,7 mm von der Geraden ab. Im Abnahmeraum sind das in der Tragschicht bis zu 0,0005 m³.
- **Volumen der ganzen Wand.** Die Angabe je Wand im Arbeitsbereich und `NetVolume` in IFC zählen weiter Achslänge mal Dicke mal Höhe, ohne Stoß. Die Schichtvolumen berücksichtigen den Stoß. Wandkörper in IFC und die Ansicht im Planbuch haben keine Gehrung.
- **Innenausbau.** Bekleidungen und Böden aus dem Innenausbau rechnen mit geraden Wänden. Dasselbe gilt für die Vorschau im Eingabefenster der Raumtypen.
- **Balkone** schneiden den Plattenrand an der geraden Wandachse aus.
- **Decken und Dächer.** Schichtdecken mit eigener Kontur, Dachflächen und die Platte über dem Geschoss folgen einem Bogen nicht von selbst. Die Dachplatte über dem obersten Geschoss folgt.
- **Plattenkante neben der Wandachse.** Liegt die Kante mehr als 2 mm neben der Achse, bleibt sie stehen.
- **Griffe.** Die Griffe der Bogenwand selbst liegen an ihren Enden. Ein Griff im Scheitel für den Stich fehlt.
- **Ausblenden.** Eine geneigte Wand verschwindet ganz, auch bei der blassen Darstellung.
- **Schnitt.** Die Verweise auf Anschlussdetails fehlen an geneigten Wänden weiterhin.
- Öffnen der IFC-Datei in einem anderen Programm, Praxistest und Fachabnahme stehen aus.

## Berührungspunkte

Neue Dateien: `baukoerper/wandform/{flanke,rand,raumabnahme}.rs`, `raeume/form.rs`.

Beim Zusammenführen zu beachten:

- `raum/gpu/cache.rs` trägt jetzt `KPLVIEWA` und Schema 10.
- `raeume::im_modell(doc, book)` ersetzt `raeume::erkennen(doc)` überall, wo Flächen oder Punkte zählen. Neue Aufrufer mit Projektdaten sollen diese Funktion verwenden.
- `baukoerper::wandform::rand::umriss(doc, book)` ersetzt `platte::umriss(doc)`, wo die Plattenkante gemeint ist.
- `schichten::Menge` hat das Feld `geformt`, `folgen::Geometry` das Feld `form`.
- `Formen::profil` im Schnitt erhält die Räume als zweiten Wert.
- `fensterprobe/wandformbild.rs` hat neun statt fünf Bilder.
- `ifc.rs`: `wall` hat einen weiteren Parameter für den Plan.
