# BIM-46 · Wandformen in allen Darstellungen

Stand 29. Dezember 2026. Alle Prüfmodelle sind synthetisch. Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und wurden vor dem ersten Lauf festgelegt.

## Was neu ist

- **Ein Körper für alle Ansichten.** [schichtung.rs](../../src/baukoerper/wandform/schichtung.rs) überträgt die Schichten der geraden Wand auf Bogen, Neigung, Enddicke, Oberkante und schräge Laibung. 3D, Schnitt und Grundriss lesen dieselben Schichtkörper. Ansicht und IFC nutzen dieselbe Wandform.
- **Schichten.** Putz und Dämmung behalten ihre Dicke. Eine veränderliche Wanddicke nimmt die Tragschicht auf. Laibungsputz und Sturz folgen der Form.
- **3D.** Gebogene Wände bestehen aus lotrechten Teilen, geneigte aus freien Flächen. Fenster und Türen sitzen am Bogen und neigen sich mit der Wand. Die Auswahl trifft die sichtbare Oberfläche. Der Ansichtsspeicher hat die Kennung `KPLVIEW9`.
- **Schnitt.** Die Schnittebene schneidet die Schichtkörper. Schnittkanten, Räume, Fensterrahmen und Oberkante liegen an der wirklichen Stelle.
- **Grundriss.** Der Bogen und die Öffnungen darin erscheinen in Zeichnung und Planblatt. Ein Klick auf den Bogen wählt die Wand.
- **Ansicht.** Im Planbuch stehen Wandseiten, Stirnflächen und Öffnungen in ihrer Gestalt. Das gilt auch für eine Wand, deren Oberkante unter dem Dach ansteigt.
- **IFC.** Eine Wand mit eigener Form steht als geschlossenes Flächenmodell mit Aussparungen, Fenstern und Türen in der Datei. Dazu kommen Achslänge, Radius, Neigung, Enden, beide Nettoflächen und das Volumen. Bei gleichbleibender Dicke stehen die Schichten als Liste dabei.
- **Eingabe.** Der Arbeitsbereich „Wandformen“ öffnet sich über Browser, Befehlssuche und das Kontextmenü der Wand. Er zeigt Bogen, Neigung, Dicke und Höhe am Ende, Dachfläche und Laibungen mit Vorschau und Mengen.
- **KI-Agent.** Der Fachauftrag `wandform` nutzt dieselbe Fachoperation. Er nennt nur, was sich ändert.

Jede Änderung ist ein Schritt, Strg+Z nimmt ihn zurück. Überdeckt eine neue Form Möbel, verlangen Maske und Agent eine Bestätigung. Das Dateiformat hat sich nicht geändert, ältere Projekte öffnen wie bisher.

## Abnahme gegen die Handrechnung

| Größe | Wand 1, geneigt | Wand 2, gebogen | Test |
|---|---:|---:|---|
| Volumen netto, Mengen | 2,532 m³ | 4,358258 m³ | `mengen_wie_von_hand` |
| Summe der Schichten | 2,532 m³ | 4,358258 m³ | `schichten_ergeben_das_volumen` |
| Körper in 3D | 3,000 m³ ohne Fenster | 4,826258 m³ ohne, 4,358258 m³ mit Fenster | `geneigte_wand_ohne_und_mit_fenster`, `gebogene_wand_mit_fenster` |
| Schnitt durch das Fenster | 0,36 m² | 0,36 m² | `geneigte_wand_durch_und_neben_dem_fenster`, `gebogene_wand_im_scheitel_und_daneben` |
| Schnitt daneben | 0,75 m² | 0,818401 m² | wie oben |
| Schnittkante | 0,85 bis 1,40 m | 1,85 bis 2,15 m | wie oben |
| Ansicht | 0,55 m breit, Stirnseite | −0,09 bis 6,09 m | `ansicht_zeigt_neigung_und_bogen` |
| Wandkörper in IFC, brutto | 3,000 m³ | 4,826258 m³ | `koerper_und_mengen_wie_von_hand` |
| Volumen netto in IFC | 2,532 m³ | 4,358258 m³ | wie oben |

Gerade Wände laufen weiter über den bisherigen Weg. Die Tests `gerade_wand_bleibt_wie_vorher`, `schnittbild_nur_bei_eigener_form_anders` und `gerade_waende_bleiben_einfache_koerper` vergleichen sie in 3D, Schnitt und IFC mit und ohne Wandform an anderen Wänden.

## Prüfstand

Programm und Tests lassen sich übersetzen. Die Tests sind geschrieben und noch nicht ausgeführt. Sie laufen gemeinsam mit den anderen Paketen.

```sh
cargo test --locked --release -p kionov-plan wandform
cargo test --locked --release -p kionov-plan bericht_stimmt_mit_den_tabellen_ueberein
cargo test --locked --release -p kionov-plan verzeichnis_ist_vollstaendig_und_eindeutig
```

### Prüfbilder

Vorbereitet, noch nicht aufgenommen: `Wandformen-Uebersicht`, `Wandformen-Maske`, `Wandformen-Grundriss`, `Wandformen-Schnitt`, `Wandformen-3D`. Ein Prüfbild der Ansicht im Planbuch fehlt. Der Vergleich der vorhandenen Bilder gerader Wände steht aus.

## Grenzen

- **Stöße.** Eine geneigte Wand wird an ihren Nachbarn nicht verschnitten. Der Arbeitsbereich und der Agent nennen jeden solchen Stoß. An einer Bogenwand gilt die Gehrung der geraden Zeichenachsen.
- **Plattenrand und Räume.** Die Kante der Geschossplatte bleibt gerade. Raumflächen rechnen mit der Sehne einer Bogenwand.
- **Mengen je Schicht.** Volumen und beide Wandseiten folgen der Form. Die einzelnen Schichtzeilen im Mengenauszug rechnen noch mit der geraden Wand.
- **Schnitt.** Fensterbank und Blech fehlen an Wänden mit eigener Form, ebenso die Verweise auf Anschlussdetails an geneigten Wänden. Hinter der Schnittebene steht eine geneigte Wand auf der Linie ihres Fußes.
- **3D.** Beim Ausblenden einer geneigten Wand bleiben ihre freien Flächen sichtbar. Die Auswahl zeigt sich am Umriss.
- **Grundriss.** Die Griffe zum Ziehen bleiben auf der geraden Zeichenachse.
- **IFC.** Wände mit veränderlicher Dicke haben keine Schichtliste, die Dicken stehen als Eigenschaft. Wände mit eigener Form haben keine Achsdarstellung.
- **Oberkante unter dem Dach.** Gerade Wände unter einer Dachfläche enden jetzt auch in der IFC-Datei an der Dachunterseite. Bisher standen sie dort bis zur Wandhöhe.
- **Glastrennwände** bleiben gerade. Die Eingabe weist eine Form ab.
- Oberfläche und Materialwechsel einer Wandform lassen sich im neuen Bereich nicht eingeben, vorhandene Angaben bleiben erhalten.
- Öffnen der IFC-Datei in einem anderen Programm, Praxistest und Fachabnahme stehen aus.

## Berührungspunkte

Einhängezeilen, mit „BIM-46“ markiert: `agent/fachauftraege.rs`, `app.rs`, `arbeitsplatz.rs`, `bedienung.rs`, `dateien.rs`, `einstieg.rs`, `fensterprobe.rs`, `fensterprobe/fachbild.rs`, `flaeche.rs`, `gruppe.rs`, `ifc.rs`, `kontext.rs`, `planbild.rs`, `planblatt.rs`, `planbuch/layout.rs`, `platte/boden.rs`, `rahmen/browser.rs`, `raum.rs`, `raum/erstbild.rs`, `raum/fenster/auswahl.rs`, `raum/treffer.rs`, `schnittbild.rs`, `schnittbild/arbeitsansicht.rs`, `schnittbild/geschosse.rs`.

Beim Zusammenführen zu beachten:

- `raum/gpu/cache.rs` trägt `KPLVIEW9` und Schema 9. Ändert ein anderes Paket die 3D-Darstellung, muss die Kennung weiter steigen.
- `agent/fachauftraege/tests.rs` zählt 53 Fachaufträge.
- `fensterprobe.rs`: Die Bilder der Wandformen stehen vor dem Erststart am Ende.
- `ifc.rs`: `opening` hat einen weiteren Parameter für die Wandform, `wall_material` einen für die gerade Wand. `faceset` schreibt bei Farbe 0 keine Darstellung.
- `ifc_schema/inhalt.rs`, `ifc_schema/tabelle.rs` und `Test/IFC-09/Schemata.md` gehören zusammen, je eine Zeile ist angepasst.
- `baukoerper/wandform/vorgang.rs`: Der Rumpf von `wandform_wechsel` steht jetzt in der freien Funktion `wechsel`. BIM-13 ruft weiter dieselbe Methode.
