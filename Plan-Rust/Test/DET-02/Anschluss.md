# DET-02 · Anschlusskanten und Referenzhöhen am Fenster

Stand 23. Dezember 2026 · Paket DET-02 · Voraussetzungen DET-01 und BIM-14

**Prüfstand:** Übersetzt. 17 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. Seitdem hat DET-05 Zeichnung, 3D und Kopierwege angepasst. Ein Test ist dabei geändert, einer neu. Alle bestanden im gemeinsamen Release-Lauf des zweiten Parallellaufs am 24. Dezember 2026, kein Fehler. Die Sollmaße unten sind von Hand gerechnet. Eine fachliche Freigabe ist damit nicht verbunden.

## Umfang

KIONOV.plan leitet für jedes Fenster die Kanten und Höhen der drei Anschlüsse Sohlbank, Laibung und Sturz ab. Grundlage sind Fenstertyp, Wandaufbau, Einbaulage und die eingegebenen Freiräume (Fuge und Anschlag). Das Ergebnis liegt als Fachdaten vor, nicht nur als Zeichnung. DET-05 zeichnet daraus die Detailstufen, DET-03 und DET-04 können darauf aufbauen.

Gespeichert wird nur die Eingabe. Kanten und Höhen entstehen bei jedem Lesen neu und können deshalb nicht vom Modell abweichen.

| Teil | Datei | Aufgabe |
| --- | --- | --- |
| Ableitung | [`src/anschlusskante.rs`](../../src/anschlusskante.rs) | `ableiten(doc, book, fenster)`, `Fensteranschluss::veraltet`, `Hoehenlage` |
| Fachdaten | [`src/anschlusskante/daten.rs`](../../src/anschlusskante/daten.rs) | Kanten, Höhen, Einbaumaße mit Herkunft, Schichten, Befunde |
| Eingabe | [`src/anschlusskante/freiraum.rs`](../../src/anschlusskante/freiraum.rs) | `Freiraum` je Fenster, Fachoperation `Befehl` für Hand und Agent |
| Befunde | [`src/anschlusskante/befund.rs`](../../src/anschlusskante/befund.rs) | Konflikte, offene Angaben, Merkmale für DET-01 |
| Anzeige | [`src/anschlusskante/anzeige.rs`](../../src/anschlusskante/anzeige.rs) | Abschnitt „Freiräume am Stock“ in der Detailansicht |
| Abnahmefälle | [`src/anschlusskante/tests.rs`](../../src/anschlusskante/tests.rs) | 18 Rust-Tests, davon einer aus DET-05 |

Einhängepunkte in bestehenden Dateien, mit `DET-02` markiert: `main.rs` (Modul), `detail.rs` (Feld `freiraeume`, Abgleich, Prüfung beim Laden, Bindung der Entwürfe), `detailauftrag.rs` (zusätzliche Merkmale und Auslöser), `detail_ui.rs` (Aufruf der Anzeige), `journal/ausstattung.rs` (Verlauf), `ebenen.rs`, `gruppe.rs` und `umformen/modell.rs` (Kopien behalten ihre Freiräume). Die übrigen Kopierwege und die Darstellungen hat [DET-05](../DET-05/Detailstufen.md) angeschlossen.

## Fachdaten

Alle Maße in Millimetern. `tiefe` läuft von der fertigen Außenfläche der Wand nach innen. `quer` ist bei Sohlbank und Sturz die Höhe über Oberkante Fertigfußboden (FFB), bei der Laibung der Abstand von der Rohbaukante in die Öffnung.

| Anschluss | Kanten | Referenzhöhen |
| --- | --- | --- |
| Sohlbank | Rohbau, Stock, Fuge außen und innen, Außenbank, Innenbank | Brüstung roh, UK Stock, OK Außenbank am Rahmen und vorn, OK Innenbank |
| Laibung, links und rechts | Rohbau, Stock, Fuge außen und innen, äußere und innere Laibung fertig | keine |
| Sturz | Rohbau, Stock, Fuge außen und innen, äußere und innere Laibung fertig, OK Sturz | UK Sturz roh, OK Stock, UK Sturz außen und innen fertig, OK Sturz, UK und OK Kasten |

`Hoehenlage` rechnet eine Höhe auf Projektnull oder Oberkante Rohdecke um.

**Vorrang der Maße:** Eingabe am Fenster, dann Rahmenprofil des Fenstertyps, dann Fensterdetail oder Wandaufbau, zuletzt die Vorlage. Die Herkunft steht an jedem Wert.

**Anschlag:** Überdeckung des Stocks durch die äußere Laibung, gemessen ab Stockkante.

**Eingabegrenzen:** Fuge seitlich und oben 0 bis 50 mm, Fuge unten 0 bis 100 mm, Anschlag 0 bis 200 mm. Die Grenzen fangen Tippfehler ab und sind keine fachlichen Empfehlungen.

**Befunde:** *Konflikt* (Angaben passen geometrisch nicht zusammen), *Ungeklärt* (Eingabe oder Quelle fehlt, oder der Wert ist eine Annahme) und *Hinweis*. Ein Maß ohne Eingabe oder ohne Quelle bleibt als ungeklärt erkennbar.

### Bindung an DET-01

Jeder Schnitt trägt den Stand aus DET-01. `Fensteranschluss::veraltet` nennt die Anschlüsse, deren Stand nicht mehr zum Modell passt. Zu den Merkmalen aus DET-01 kommen Fenstertyp, Freiräume samt Quelle, Wandform, Aufweitung der Laibung, Fenstersturz und Verschattungskasten hinzu. Projekte ohne diese Angaben erhalten keine neuen Merkmale, ihre gespeicherten Stände bleiben gültig.

### Fachoperation für Hand und Agent

```json
{"befehl":"setzen","teil":10,"freiraum":{"fuge_oben":20,"quelle":"Aufmaß"}}
{"befehl":"zuruecksetzen","teil":10}
```

`Befehl::anwenden` liefert die Vorschau, ohne etwas zu ändern. `Plan::freiraum` übernimmt sie als einen Schritt, der sich zurücknehmen lässt.

## Prüffälle

### Sechs Abnahmefälle

Drei Fenstergrößen, jeweils in zwei Wänden. Alle Angaben sind synthetisch.

| Wand | Aufbau von außen | Dicke | Einbautiefe | Rahmen |
| --- | --- | --- | --- | --- |
| Mauerwerk | 10 Putz, 160 Mineralwolle, 175 Mauerwerk, 15 Putz | 360 | 155 | 82, liegt von 155 bis 237 |
| Holz | 10 Putz, 180 Holzfaser, 120 Brettsperrholz, 15 innen | 325 | 120 | 82, liegt von 120 bis 202 |

Eingaben:

| Größe | Rohbau B × H | Brüstung | Fuge seitlich / oben / unten | Anschlag seitlich / oben |
| --- | --- | --- | --- | --- |
| klein | 885 × 760 | 1500 | 12 / 15 / 30 | 25 / 30 |
| mittel | 1260 × 1385 | 900 | 15 / 15 / 35 | 30 / 35 |
| groß | 2010 × 1510 | 750 | 20 / 25 / 40 | 20 / 20 |

Rechenweg am mittleren Fenster:

- Stockbreite 1260 − 2 × 15 = **1230**, Stockhöhe 1385 − 15 − 35 = **1335**
- UK Stock 900 + 35 = **935**, UK Sturz roh 900 + 1385 = **2285**, OK Stock 2285 − 15 = **2270**. Probe: 935 + 1335 = 2270
- UK Sturz außen fertig 2285 − 15 − 35 = **2235**, innen fertig 2285 − 15 (Putz) = **2270**
- Äußere Laibung seitlich 15 + 30 = **45** ab Rohbau, innere Laibung **15**
- Außenbank am Rahmen 935 + 14 = **949**, Innenbank 935 + 18 = **953**
- Außenbank vorn bei 5° Neigung und 45 mm Überstand: Mauerwerk 949 − (155 + 45) × tan 5° = **931,502**, Holz 949 − (120 + 45) × tan 5° = **934,564**

Sollmaße aller Größen:

| Maß | klein | mittel | groß |
| --- | --- | --- | --- |
| Stock B × H | 861 × 715 | 1230 × 1335 | 1970 × 1445 |
| UK Stock | 1530 | 935 | 790 |
| OK Stock | 2245 | 2270 | 2235 |
| UK Sturz roh | 2260 | 2285 | 2260 |
| UK Sturz außen fertig | 2215 | 2235 | 2215 |
| UK Sturz innen fertig | 2245 | 2270 | 2245 |
| Äußere Laibung ab Rohbau | 37 | 45 | 40 |
| Außenbank am Rahmen | 1544 | 949 | 804 |
| Außenbank vorn, Mauerwerk | 1526,502 | 931,502 | 786,502 |
| Außenbank vorn, Holz | 1529,564 | 934,564 | 789,564 |
| Innenbank | 1548 | 953 | 808 |

Lage des Rahmens in der Wand: im Mauerwerk 15 mm in der Dämmung und 67 mm im Mauerwerk, in der Holzwand 70 mm in der Dämmung und 12 mm im Brettsperrholz. Beides ergibt 82 mm.

Tests: `abnahme_mauerwerk_885_mal_760`, `abnahme_mauerwerk_1260_mal_1385`, `abnahme_mauerwerk_2010_mal_1510`, `abnahme_holz_885_mal_760`, `abnahme_holz_1260_mal_1385`, `abnahme_holz_2010_mal_1510`.

### Weitere Tests und Grenzfälle

| Test | Prüft |
| --- | --- |
| `eingabe_geht_vor_fenstertyp_und_dieser_vor_dem_aufbau` | Vorrang und Herkunft, Eingabe ohne Quelle bleibt offen. Seit DET-05 zeigt die Zeichnung die wirksamen Maße (geändert) |
| `duplizieren_nimmt_die_freiraeume_mit` | Seit DET-05: Kopie behält die Freiräume, ein Schritt im Verlauf (neu) |
| `aufsatzkasten_und_fenstersturz_bestimmen_die_hoehen_am_sturz` | Kasten 220 mm senkt OK Stock auf 1965. Ein 560 mm hoher Sturz ragt 10 mm über die Wand und ist ein Konflikt |
| `konflikte_werden_benannt_und_unmoegliche_eingaben_abgewiesen` | Falsche Außenseite, Anschlag über den ganzen Rahmen, Aufbau ungleich Wanddicke. Zu große, leere und unmögliche Eingaben werden abgewiesen |
| `bodentiefes_fenster_hat_keine_fensterbank` | Brüstung 0: keine Bankkanten, Schwelle bleibt offen |
| `schraege_laibung_weitet_die_rohbaukante_nach_aussen` | Aufweitung 150 und 100 mm, links und rechts wie in BIM-14 |
| `hoehen_lassen_sich_auf_rohdecke_und_projektnull_beziehen` | Zwei Geschosse, Umrechnung auf Projektnull und Rohdecke |
| `geaendertes_fenster_oder_wand_macht_die_anschlussdaten_veraltet` | Verschieben entlang der Wand: nichts. Breite: Sohlbank und Sturz. Wandaufbau: alle drei. Rückgängig macht den Stand wieder gültig |
| `freiraum_ist_ein_schritt_und_meldet_nur_seinen_anschluss` | Fuge oben meldet nur den Sturz. Rückgängig, Wiederholen, Zurücksetzen, Löschen des Fensters |
| `neuer_fenstertyp_und_schraege_laibung_melden_die_anschluesse` | Fenstertyp betrifft alle drei, Aufweitung nur die Laibung |
| `agent_verwendet_denselben_befehl_und_sieht_neue_freiraeume` | JSON und Hand ergeben denselben Befehl, ein älterer Detailentwurf gilt als überholt |
| `freiraeume_werden_gespeichert_und_alte_projekte_bleiben_lesbar` | Speichern und Laden, ohne Eingabe steht kein Feld in der Datei |

## Grenzen

- Die Höhen der Fensterbänke (14 mm außen und 18 mm innen über UK Stock, 22 mm Überstand innen) sind Annahmen aus der bestehenden Detailzeichnung. Sie sind in den Daten als Annahme gekennzeichnet und als offen gemeldet, bis ein Produkt gewählt ist.
- Deckt der Innenputz den Rahmen um mehr als 10 mm, begrenzt die Ableitung ihn wie die bestehende Zeichnung und kennzeichnet die Kante als Annahme.
- Gebogene, geneigte oder in der Dicke veränderliche Wände werden als offen gemeldet. Die Kanten gelten für eine gerade, lotrechte Wand.
- Bei Stahlständer und Holz-Beton-Verbund ist nur die Schichtlage bekannt, nicht die Lage einzelner Profile.
- Türen haben keine Anschlüsse, wie in DET-01.
- Wärmebrücken, Dichtheit, Befestigung und Statik werden nicht bewertet.

## Offene Punkte

- Anzeige bei 1440, 1280, 1024 und 720 px prüfen.
- Änderungen an Fenstertyp und Wandform erzeugen jetzt Detailaufträge. Bei eingeschaltetem „Beim Zeichnen mitarbeiten“ plant der Agent diese Fenster mit ein.
- `Befehl::aus_json` ist vorbereitet, der Agentenkanal dafür gehört zu KI-10.
- Praxistest mit einem Architekten.
