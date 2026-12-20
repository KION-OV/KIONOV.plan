# BIM-12 Mehrschichtige Platten

Stand 2026-12-17 · Paket BIM-12 · Arbeitsweise laut Koordination direkt auf `main`, nicht gepusht.

## Was neu ist

Decken bestehen jetzt aus einer Schichtfolge mit eigener Geometrie je Schicht. Das Modul liegt unter [`src/platte/decke.rs`](../../src/platte/decke.rs) mit [Geometrie](../../src/platte/decke/geometrie.rs), [Fachoperation](../../src/platte/decke/auftrag.rs) und [Tests](../../src/platte/decke/tests.rs).

- **Deckentypen.** Schichtfolge von unten nach oben mit den Rollen Unterdecke, Tragschicht, Trittschalldämmung, Estrich und Belag. Jede Schicht hat Baustoff und Dicke. Die Typen und Baustoffe kommen nur lesend aus der gemeinsamen Bauteilbibliothek (`Bibliothek/Bauteile.json`, Geschossdecken GD01 und GD02). Die Rollen werden aus den Baustoffrollen der Bibliothek abgeleitet. Bekleidungen über der Tragschicht, etwa die Holzwerkstoffplatte bei GD02, bleiben Teil der Tragschicht. Reihenfolge und Dickenbereiche werden geprüft.
- **Gefälle je Schicht.** Lineares Gefälle mit Tiefpunkt, Richtung bergauf und Neigung bis 5 %. Am Tiefpunkt gilt die Nenndicke. Darüberliegende Schichten folgen der geneigten Oberkante. Die Dicke wird an jeder Ecke der Schichtfläche gegen den zulässigen Bereich geprüft, ein zu steiler oder zu flacher Estrich wird abgelehnt.
- **Freie Öffnungen.** Beliebige einfache Polygone. Sie wirken auf alle Schichten oder nur auf gewählte, etwa ein Leuchtenausschnitt nur in der Unterdecke. Abgelehnt werden Öffnungen außerhalb der Decke und solche, die eine Schicht vollständig entfernen.
- **Randanschlüsse je Schicht.** Pro Deckenkante und Schicht bündig, Rücksprung, Randdämmstreifen oder Überstand, bis 500 mm. Optional mit Bezug auf eine Wand-ID aus dem Wandplan. Die Schichtkontur wird kantenweise parallel verschoben. Gerade durchlaufende Kanten mit unterschiedlichem Rand bilden eine Stufe.
- **Körper, Schnitt und Mengen.** Je Schicht Ober-, Unter- und Seitenflächen als 3D-Dreiecke und Vierecke, auch an Öffnungsrändern. Senkrechter Schnitt entlang einer Linie mit Unter- und Oberkante an beiden Enden jedes Stücks. Mengen je Schicht mit Fläche, Volumen, Masse aus der Rohdichte, kleinster und größter Dicke und Länge der Randdämmstreifen. Weil jede Dicke im Grundriss linear ist, sind die Flächen je Dreieck eben und das Volumen ist exakt.
- **Eine Fachoperation.** `Auftrag` deckt Anlegen, Typwechsel, Kontur, Gefälle, Öffnung, Öffnung schließen, Randanschluss und Entfernen ab. `anwenden` ist rein und prüft den vollständigen Endstand. `ausfuehren` übernimmt ihn über `Plan::install_ready` als einen Verlaufsschritt, Strg+Z nimmt ihn zurück. Ein Agent schickt denselben Auftrag als JSON (`Auftrag::aus_json`). Beim Typwechsel folgen Gefälle, Ränder und Schichtwahl der Rolle und Reihenfolge, nicht übertragbare Angaben werden in der Meldung genannt.

## Schnittstelle für die Typwahl

Für `typwahl-zeichnen`:

```rust
crate::platte::decke::deckentypen() -> &'static [Deckentyp]   // alle Deckentypen
crate::platte::decke::deckentyp(id: &str) -> Option<&'static Deckentyp>
Deckentyp { id: "GD01@1", name, schichten }                   // titel(), aufbau(), dicke()
Auftrag::Anlegen { ebene, typ: id, kontur, unterkante }.ausfuehren(&mut plan)
Auftrag::Typ { decke, typ: id }.ausfuehren(&mut plan)
```

## Abnahmefall

Trapezförmige Decke (0|0), (8|0), (6|5), (2|5) mit 30 m², Typ GD01 (Innenputz 15, Stahlbeton 220, Trittschall 30, Estrich 60, Parkett 15 mm). Estrich mit 1,5 % Gefälle von y = 0 nach y = 5. Schacht 1,0 × 0,8 m durch alle Schichten.

| Prüfung | Ergebnis |
|---|---|
| Fläche jeder Schicht | 29,2 m², Schachtmitte in keiner Schicht belegt |
| Schnitt quer durch den Schacht | In allen fünf Schichten dieselbe Lücke von 4,0 bis 5,0 m |
| Schachtwände im 3D-Körper | Vier Seitenflächen je Schicht |
| Estrichdicke | 60 mm am Tiefpunkt, 135 mm am Hochpunkt, 96 mm im Schnitt bei y = 2,4 |
| Estrichvolumen | 2,8 − 0,0768 = 2,7232 m³, analytisch nachgerechnet |
| Belagoberkante | 415 mm am Hochpunkt, folgt dem Estrich |
| Randanschlüsse | Estrich mit 10 mm Randstreifen rundum, Unterdecke 50 mm Rücksprung, Tragschicht 100 mm Auflager |
| Teilöffnung | Leuchtenausschnitt nur in der Unterdecke |
| Typwechsel GD01 → GD02 | Gefälle und Schacht bleiben, Estrich am Hochpunkt 125 mm |
| Ungültige Aufträge | Neun Fälle abgelehnt, Stand unverändert |
| Rücknahme | Anlegen und Schacht mit Strg+Z einzeln zurück und wieder vor |

Tests: `cargo test --locked platte::decke` (9 Tests). Ergebnis siehe Abschnitt Prüflauf.

## Prüflauf

2026-12-17, Windows, GNU-Toolchain, Debug-Profil, kein Gesamtlauf:

- `cargo test --locked platte::decke`: 9 bestanden, 0 fehlgeschlagen.
- `cargo test --locked journal::`: 10 bestanden, 0 fehlgeschlagen. Der Journaltest prüft, dass jedes Buchfeld in der Rücknahme steht.
- Keine Fensterprobe. Die übernimmt die Koordination mit dem Gesamttest.

## Berührungspunkte

- `src/detail.rs`: ein neues Feld `Book::decken` (serde-Standardwert, leer nicht gespeichert). Ältere Projektdateien bleiben lesbar.
- `src/journal/ausstattung.rs`: eine Zeile im `fields!`-Block, damit Deckenänderungen im Verlauf stehen.
- `src/platte.rs`: Modulzeile `pub(crate) mod decke;`.
- Wände (`bim-10-abschluss`) werden nur über die Wand-ID im Randanschluss bezogen, nicht gelesen oder geändert.

## Nachtrag: Treppentest zur Öffnung darunter

Auf `main` schlug `treppentest::zweiter_lauf_darf_nicht_in_der_bestehenden_oeffnung_beginnen` fehl, auch auf dem Stand `c419123`, also schon vor BIM-12. Laut `git log -L` hat `bbbb9fb` (ENT-01/BIM-10, H1) in `treppe.rs` bewusst die Ausnahme `Stair::above` eingeführt. Ein Lauf über der Öffnung darunter ist seitdem zulässig, wenn er deckungsgleich ist, also gleichen An- und Austritt sowie gleiche Breite hat, und über allen überlappenden Tritten mindestens 2,10 m frei bleiben. Die H1-Planung in `moebel/planung/wohnhaus.rs` braucht genau diesen Fall, und `Test/ENT-01/Moebel.md` beschreibt die Regel. Die Prüfung ist also nicht weggefallen, sie wurde bewusst geändert.

Der Test verwendete noch einen deckungsgleichen Lauf und erwartete die Ablehnung. Er prüft jetzt beides: Der deckungsgleiche Lauf wird angenommen, ein 4 cm schmalerer Lauf an derselben Stelle wird abgelehnt, ohne dass sich Modell oder Verlauf ändern. Der anschließende Lauf neben der Öffnung bleibt unverändert. Der Code in `treppe.rs` bleibt, wie er ist.

## Deckenwerkzeug (Stand 2026-12-18)

Das Deckenmodell ist jetzt in der App bedienbar. Neue Module: [Werkzeug](../../src/platte/decke/werkzeug.rs), [Bedienung auf der Zeichenfläche](../../src/platte/decke/bedienung.rs), [Eigenschaften, Typleiste und Kontextmenü](../../src/platte/decke/dialog.rs), [3D, Schnitt und Mengen](../../src/platte/decke/ansicht.rs).

- **Zeichnen.** Palette „Decke“ oder Taste N. Vier Konturarten in der Infoleiste: Rechteck über zwei Ecken, Polygon mit Klick auf den Startpunkt, Doppelklick, Enter oder Rechtsklick zum Schließen, Raum per Klick bis zur Wandinnenseite und Raum per Klick bis zu den Wandachsen der umschließenden Wände. Am Zeiger lassen sich Maße tippen: beim Rechteck `Breite;Tiefe` in Richtung des Zeigers, beim Polygon Länge, `Länge<Winkel` oder `X;Y`. Backspace löscht Zeichen oder den letzten Punkt. Esc und jeder Werkzeugwechsel beenden das Werkzeug. Die Oberkante des Belags liegt auf dem Fertigfußboden der aktiven Ebene. Das Werkzeug läuft intern auf dem Verschiebewerkzeug, damit die bisherigen Zeichenwerkzeuge keine Klicks auswerten.
- **Typwahl.** Die Deckentypen der Bibliothek stehen in der Infoleiste über `typwahl::leiste`, mit Schichtbild und Aufbau als Hinweis. Bei gewählter Decke wechselt dieselbe Liste den Typ der Decke.
- **Bearbeiten.** Ein Klick wählt eine Decke, ein Doppelklick öffnet das Eigenschaftenfenster. Rechtsklick an der Decke: Eigenschaften, Öffnung durch alle Schichten, Öffnung nur im Bodenaufbau, Randstreifen an Wänden, Deckentyp und Decke löschen. Das Fenster zeigt Schichten von oben mit Gefälle in Stufen von 0,5 % bis 3 % und Richtung, die Öffnungen mit Schichtwahl je Schicht, Randanschlüsse mit Kante, Schicht und Art und die Mengen je Schicht. Entf löscht die gewählte Decke. „Randstreifen an Wänden“ findet anliegende Wände über die Lage der Wandachse und setzt Estrich und Trittschalldämmung mit 10 mm Randstreifen und Wandbezug. Mehrere Änderungen gehen dann als ein Schritt durch (`Auftrag::ausfuehren_alle`). Scheitert einer, ändert sich nichts.
- **Anzeige.** Grundriss mit gestrichelter Kontur, leichter Fläche, Öffnungen mit Kreuz und Kennung `D-01 · Typ`. In 3D jede Schicht als eigener Körper in der Farbe ihrer Rolle, auch in der Explosions- und Einzelgeschossansicht. Im Gebäudeschnitt jede Schicht als Fläche mit Gefälle. Im Mengenauszug je Schicht eine Zeile mit Brutto, Abzug der Öffnungen, Netto und Volumen, bei Gefälle mit kleinster und größter Dicke.
- **Prüfung beim Öffnen.** `Decken::pruefe` läuft jetzt in `validate_modules`. Eine beschädigte Decke in einer Projektdatei wird abgelehnt.

### Bezug zur Geschossplatte

Entscheidung: **abbilden, nicht ersetzen.** Die bisherige Geschossplatte (`gebaeude::Plate`) bleibt unverändert und bestimmt weiter die Geschosshöhen, Treppenöffnungen und bestehende Auswertungen. Bestehende Projekte ohne Decken sehen und rechnen genau wie vorher, weil `Book::decken` leer bleibt und nicht gespeichert wird. Eine mehrschichtige Decke ist ein zusätzliches Bauteil. „Aus Geschossplatte“ in der Infoleiste übernimmt die Kontur der Platte der aktiven Ebene als Decke mit dem gewählten Typ. Ihre Oberkante liegt auf dem Fertigfußboden. In 3D liegt die Decke 2 mm über der Platte, damit die gleich hohen Oberflächen nicht flackern. Ein Ersatz der Platte würde Höhenbezug, Treppenprüfung, Bodenbelag und Mengen der bestehenden Projekte verändern. Das sollte ein eigenes Paket mit Migration sein.

### Tests zum Werkzeug

In [`werkzeug/tests.rs`](../../src/platte/decke/werkzeug/tests.rs):

| Test | Inhalt |
|---|---|
| `rechteck_mit_getippter_breite_und_tiefe` | `4;2,5` am Zeiger, Richtung zum Zeiger, 10 m², gegen den Uhrzeigersinn |
| `polygon_schliesst_am_startpunkt_und_ist_gegen_den_uhrzeigersinn` | Klick auf den Start schließt, `2<90` setzt die Ecke |
| `raum_per_klick_bis_innenseite_oder_wandachse` | Raum 6 × 4 m: 5,7 × 3,7 m innen, 24 m² auf Achsen |
| `decke_im_raum_oeffnung_gefaelle_typwechsel_und_ruecknahme` | Decke im Raum, Öffnung nur im Bodenaufbau mit getipptem Maß, 1,5 % Estrichgefälle, Typwechsel GD01 → GD02, vier Schritte zurück und einer vor |
| `randstreifen_an_waenden_als_ein_schritt` | Vier Kanten an Wänden, ein Verlaufsschritt, ein fehlerhafter Auftrag ändert nichts |
| `speichern_und_wieder_oeffnen` | JSON und KPLAN, beschädigte Decke wird abgelehnt |
| `darstellung_in_3d_schnitt_und_mengenauszug` | Dreiecke je Schicht, Schnittstücke 2,15 bis 7,85 m, Volumensumme, Zeilen im Mengenauszug |
| `geschossplatte_abbilden_ohne_bestehendes_zu_aendern` | Musterhaus: Gebäude unverändert, Decke auf Fertigfußboden |

Bedientest mit echten Zeiger- und Tastaturereignissen in [`interaktion/decken.rs`](../../src/interaktion/decken.rs): Raum mit R zeichnen, N, Klick in den Raum, V, Rechtsklick auf die Decke, Menüpunkt „Öffnung durch alle Schichten“, Ecke klicken, `1;0,8` tippen, Enter, Esc, Doppelklick öffnet die Eigenschaften, N, Polygon mit Ecke, `3`, Enter, Ecke, Enter, dann Strg+Z, Strg+Z, Strg+Y und Speichern mit erneutem Öffnen. Die Konturart wird im Test direkt gesetzt, nicht über die Schaltfläche in der Infoleiste. Vor jeder Klickfolge passt der Test den Grundriss neu ein. Beim Kontextmenü ändert sich die Zeichenfläche kurz, und der Grundriss bleibt nach bisherigem Verhalten unter dem Zeiger stehen.

### Prüflauf Deckenwerkzeug

2026-12-18, Windows, GNU-Toolchain, Debug-Profil, kein Gesamtlauf. Geprüft auf einem getrennten Arbeitsstand aus `HEAD` und nur den BIM-12-Änderungen, damit halbfertige Dateien anderer Sitzungen das Ergebnis nicht verfälschen:

- `decke`: 33 bestanden, 0 fehlgeschlagen. Auf dem gemeinsamen Stand mit allen laufenden Änderungen 35 bestanden.
- `platte`: 63 bestanden, 2 ignoriert. `raum::`: 76 bestanden. `interaktion::`: 24 bestanden. `mengen`: 14, `schnittbild`: 13 (1 ignoriert), `journal::`: 10, `kontext`: 7, `typwahl`: 8, `rahmen::`: 6, alle bestanden.

Berührte gemeinsame Dateien, jeweils nur wenige Zeilen: `app.rs` (Feld `decke`, Ende des Werkzeugs bei `tool`), `rahmen/palette.rs` (Decke startet das Werkzeug, Dach unverändert), `rahmen/infoleiste.rs`, `typwahl/liste.rs`, `flaeche.rs` (Eingabe, Kontextziel, Zeichnen, Mauszeiger), `kontext.rs` (`Ziel::Decke`), `bedienung.rs` (Eigenschaftenfenster), `raum.rs` und `raum/fenster.rs` (3D), `schnittbild.rs`, `mengen.rs`, `detail.rs` (Prüfung beim Öffnen), `interaktion.rs` (Testmodul). Die Infoleiste und das Kontextmenü teilen sich die Stellen mit CAD-13, CAD-14, BIM-13 und BIM-16.

## Offen

- **Fensterprobe.** Die Bedienung ist nur im Bedientest und nicht am echten Fenster geprüft. Das übernimmt die Koordination mit dem Gesamttest.
- **Kontur nachträglich bearbeiten.** Griffe zum Verschieben von Deckenecken fehlen. Die Fachoperation `Kontur` ist vorhanden.
- **Gefälle frei setzen.** Im Fenster nur feste Stufen und vier Richtungen. Der Tiefpunkt liegt automatisch am niedrigsten Konturpunkt.
- **Wandbezug folgt nicht.** Der Randanschluss merkt sich die Wand-ID. Wird die Wand verschoben, bleibt die Deckenkontur, wo sie ist.
- **Randstreifenlänge.** Gemessen entlang der verschobenen Kante ohne Abzug, wo eine Öffnung die Kante schneidet.
- **Geschossplatte ersetzen.** Bewusst nicht umgesetzt, siehe oben.
- **Auswahl in 3D.** Decken lassen sich in 3D sehen, aber nicht anklicken.
- **Gesamttest** übernimmt die Koordination.
