# DET-05 · Detailstufen aus einer Quelle

Stand 23. Dezember 2026 · Paket DET-05 · Voraussetzung DET-02

**Prüfstand:** Übersetzt. Alle Tests dieses Pakets bestanden im gemeinsamen Release-Lauf des zweiten Parallellaufs am 24. Dezember 2026, kein Fehler. Das Blatt 1:20 der Detailreihe wurde in vier Fensterbreiten am Bild geprüft. Die Sollmaße unten sind von Hand gerechnet. Eine fachliche Freigabe ist damit nicht verbunden.

## Umfang

KIONOV.plan zeichnet Sohlbank, Laibung und Sturz eines Fensters in 1:100, 1:50, 1:20, 1:10, 1:5 und 1:1. Alle sechs Stufen lesen dieselben Fachdaten aus DET-02. Der Maßstab entscheidet nur, was gezeigt wird. Er geht in kein Maß ein.

Detailzeichnung, Wandmodell, 3D, Gebäudeschnitt, IFC und Bestellliste verwenden jetzt die Fuge und den Anschlag der jeweiligen Kante.

| Teil | Datei | Aufgabe |
| --- | --- | --- |
| Stufen und Maßtafel | [`src/detailstufe.rs`](../../src/detailstufe.rs) | `Stufe`, `Inhalt`, `masse`, `zeichne` |
| Schnitt durch das Fenster | [`src/detailstufe/schnitt.rs`](../../src/detailstufe/schnitt.rs) | 1:100, 1:50, 1:20 |
| Einzelner Anschluss | [`src/detailstufe/knoten.rs`](../../src/detailstufe/knoten.rs) | 1:10, 1:5, 1:1 |
| Schrift, Maßlinien, Maßtafel | [`src/detailstufe/stift.rs`](../../src/detailstufe/stift.rs) | Feste Größe auf dem Papier |
| Wirksame Einbaumaße | [`src/anschlusskante/wirksam.rs`](../../src/anschlusskante/wirksam.rs) | Fugen, Anschläge und Rahmentiefe für alle Darstellungen |
| Sechs Blätter | [`src/planbuch/detailreihe.rs`](../../src/planbuch/detailreihe.rs) | „In sechs Maßstäben“ im Planbuch |
| Tests | [`src/detailstufe/tests.rs`](../../src/detailstufe/tests.rs) | Abnahme und Grenzfälle |

### Was welche Stufe zeigt

Eine feinere Stufe enthält alles aus den gröberen.

| Ab | Neu gegenüber der gröberen Stufe |
| --- | --- |
| 1:100 | Rohbauöffnung B × H, Brüstung roh, UK Sturz roh, Rahmen und Glas vereinfacht |
| 1:50 | Stockmaß, UK und OK Stock, Fensterbänke, Kasten |
| 1:20 | Wandschichten, Fuge, fertige Laibung, Flügel, fertige Höhen |
| 1:10 | Einzelner Anschluss mit Maßketten, Fuge, Anschlag, Einbau- und Rahmentiefe samt Herkunft |
| 1:5 | Rahmenprofil, Bänder, Putzkanten, Unterbau der Bänke |
| 1:1 | Profilkammern |

Annahmen aus DET-02 bleiben als „(Annahme)“ gekennzeichnet. Unter der Maßtafel steht die Zahl der Konflikte und offenen Angaben.

### Bedienung

Im Planbuch eine Ansicht von Sohlbank, Laibung oder Sturz wählen und „In sechs Maßstäben“ drücken. Es entstehen sechs Blätter im kleinsten passenden Format von A3 bis A1. Sie gelten wie jede andere Änderung erst mit „Blätter übernehmen“ und lassen sich zurücknehmen. Der Maßstab einer einzelnen Ansicht lässt sich auch von Hand wählen.

In der Detailansicht lassen sich Maße aus Fenstertyp oder Freiraum nicht mehr am Aufbau ziehen. Sie werden an ihrer Quelle geändert.

### Kopierwege

„Duplizieren“ in den Eigenschaften und der Hausaufbau aus dem Geschossentwurf (`src/ebenen/aufbau.rs`) nehmen die Freiräume mit. Der Hausaufbau übernimmt jetzt auch die Fensterausstattung.

## Prüffälle

Alle Beispiele sind synthetisch.

**Abnahme.** Fenster 1200 × 1300 mm, Brüstung 900 mm. Danach 1260 × 1385 mm, Brüstung 850 mm.

- UK Sturz roh 900 + 1300 = **2200**, danach 850 + 1385 = **2235**
- In allen sechs Stufen und allen drei Anschlüssen stehen genau diese Werte. Bei 1:100, 1:50 und 1:20 misst der Test zusätzlich die gezeichnete Maßlinie nach.
- Im Planbuch prüft derselbe Vergleich sechs fertige Blätter vor und nach einer Änderung um 25 mm in der Breite und 35 mm in der Höhe.

**Fuge je Kante.** Fenstertyp mit 15 mm Fuge seitlich und oben, 30 mm unten, Rahmen 80 mm tief. Eingabe am Sturz 22 mm.

- Stockbreite 1200 − 2 × 15 = **1170**, Stockhöhe 1300 − 22 − 30 = **1248**
- Mit 220 mm Aufsatzkasten 1300 − 22 − 30 − 220 = **1028**
- UK Stock 900 + 30 = **930**
- Der Test misst die gezeichnete Fuge und vergleicht Fachdaten, Wandmodell und Bestellliste auf getrennten Rechenwegen.

| Test | Prüft |
| --- | --- |
| `geaendertes_rohbaumass_ist_in_allen_stufen_gleich` | Abnahme an Maßtafel und Zeichnung |
| `sechs_massstaebe_lesen_dasselbe_geaenderte_rohbaumass` | Abnahme an sechs Blättern samt PDF, in `src/planbuch/tests.rs` |
| `feinere_stufen_enthalten_alles_aus_den_groeberen` | Nur die Zeichnungstiefe ändert sich |
| `jede_kante_zeigt_ihre_eigene_fuge` | 15, 22 und 30 mm in 1:20 bis 1:1 und in der Detailansicht |
| `wandmodell_bestellmass_und_zeichnung_haben_denselben_stock` | Ohne und mit Aufsatzkasten |
| `ohne_eigene_angaben_bleibt_die_bisherige_geometrie` | Projekte ohne Fenstertyp und Freiraum bleiben bitgleich |
| `grenzfaelle_bleiben_in_jeder_stufe_zeichenbar` | Bodentief, 400 × 400 mm, ohne Fuge, 50 mm oben und 5 mm unten, Aufsatzkasten |
| `schrift_ist_auf_dem_papier_ueberall_gleich_gross` | 2,2 mm in jeder Stufe |
| `detailreihe_braucht_ein_fenster_und_platz_im_planbuch` | Ein Fehler lässt das Planbuch unverändert |
| `kontrollbalken_bei_eins_zu_eins_passt_in_das_schriftfeld` | 50 mm bei 1:1 |
| `duplizieren_nimmt_die_freiraeume_mit` | In `src/anschlusskante/tests.rs`, mit Rückgängig |
| `hausaufbau_kopiert_ausstattung_und_freiraeume` | In `src/entwurf/tests.rs` |
| `jedes_feld_der_szene_steht_im_auftrag` | Erweitert: 3D bemerkt geänderte Freiräume |

## Grenzen

- Sohlbank und Sturz zeigen in 1:100, 1:50 und 1:20 denselben Vertikalschnitt. Nur die Maßtafel nennt die Höhen des gewählten Anschlusses.
- Der Schnitt zeigt keine Pfosten, Sprossen oder Teilung in mehrere Flügel. Neben der Öffnung sind bis zu 300 mm Wand zu sehen, ohne Prüfung gegen die tatsächliche Wandhöhe.
- Rahmenprofil, Bänder, Kammern und Fensterbänke stammen aus der bestehenden Detailstudie und sind kein Produkt.
- Die Tiefe eines Kastens ist nicht erfasst. Ein Aufsatzkasten erscheint in Rahmentiefe, Vorbau- und Sturzkasten nur mit ihren Höhen. Die Detailansicht lässt den Aufsatzkasten weg und weist darauf hin.
- Eine schräge Laibung ist in 1:100 bis 1:20 gezeichnet. In 1:10 bis 1:1 steht nur ihr Maß, und zwar für die linke Seite.
- Reicht der Rahmen des Fenstertyps über die Innenfläche der Wand, behält das Wandmodell die Rahmentiefe des Aufbaus. DET-02 meldet das als Konflikt.
- Die kleine Fensteransicht in den Eigenschaften zeichnet weiter die Fugen des Fenstertyps. Die Maße daneben berücksichtigen die Freiräume.
- Sockel und Deckenrand bleiben bei 1:5 und 1:10.
- Handergänzungen an bestehenden Detailansichten im Planbuch müssen einmal neu bestätigt werden, weil sich die Zeichnung geändert hat.
- Wärmebrücken, Dichtheit, Befestigung und Statik werden nicht bewertet.

## Offene Punkte

- Die sechs Blätter am Ausdruck prüfen, besonders Lesbarkeit und Lage der Beschriftung.
- Italienische, englische und französische Begriffe fachlich gegenlesen.
- Bauphasen (`src/phasen/staende.rs`) speichern weder Ausstattung noch Freiräume.
- Praxistest mit einem Architekten.
