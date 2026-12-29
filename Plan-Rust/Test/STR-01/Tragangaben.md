# STR-01 · Belegte Tragangaben für KIONOV.struct

Stand 23. Dezember 2026 · Paket STR-01 · nur synthetische Daten

**Prüfstand:** Übersetzt. Alle Tests dieses Pakets bestanden im gemeinsamen Release-Lauf des zweiten Parallellaufs am 24. Dezember 2026, kein Fehler. Die Liste wurde in vier Fensterbreiten am Bild geprüft.

## Abgrenzung

PLAN hält fest, was zur Tragfunktion eines Bauteils belegt ist. Tragwerkserkennung, Lastpfade, Rechnung, Bemessung und Nachweise gehören zu KIONOV.struct. PLAN leitet aus Bauteilart, Dicke, Lage oder Wandfuß keine Tragfunktion ab.

## Ausgangslage

Verglichen wurde der Leser von KIONOV.struct mit den Daten, die PLAN speichert.

| Angabe | KIONOV.struct | PLAN bisher |
| --- | --- | --- |
| Tragfunktion je Objektzeile | liest ein optionales Feld `structure` mit `rolle` („Tragend“, „Nichttragend“, „Offen“) | nicht vorhanden, STRUCT meldet „Tragfunktion offen“ |
| Geschossplatten, Gründung, Dachplatte, mehrschichtige Decken | leitet Bauteile aus dem Projektkopf ab, kein Eingang für die Tragfunktion | nicht vorhanden |
| Stützen und Träger aus CAD-13 | liest den Projektteil `tragwerk` nicht | Bauteile vorhanden, ohne Angabe zur Tragfunktion |
| „Rohdecke · tragend geplant“ am Wandfuß | nicht verwendet | Planungsabsicht ohne Quelle |

In PLAN fehlte damit ein Feld für die belegte Tragfunktion. Die Planungsabsicht am Wandfuß eignet sich nicht dafür, weil sie nur Wände betrifft und keine Quelle hat.

## Umfang

Je Wand, Geschossplatte, Dachplatte, mehrschichtiger Decke, Stütze, Träger, Dach und freiem Platten- oder Dachkörper gibt es drei Zustände: **tragend**, **nicht tragend** und **ungeklärt**. Die ersten beiden brauchen Quelle und Stand. Ohne Angabe ist ein Bauteil ungeklärt. Eine tragend geplante Wand bleibt ungeklärt und trägt in der Liste den Hinweis „tragend geplant, ohne Beleg“.

Die Daten stehen im neuen Projektteil `tragangaben`, das Modul liegt in [`src/tragangaben/`](../../src/tragangaben.rs).

| Teil | Inhalt |
| --- | --- |
| [bauteile.rs](../../src/tragangaben/bauteile.rs) | Liste der Bauteile mit Kennung, Geschoss und Ort |
| [auftrag.rs](../../src/tragangaben/auftrag.rs) | Fachoperation für Hand und Agent, Vorschau, Rücknahme, Sprung |
| [ansicht.rs](../../src/tragangaben/ansicht.rs) | Abschnitt „Tragfunktion“ in den Eigenschaften |
| [liste.rs](../../src/tragangaben/liste.rs) | Liste vor der Übergabe |

Wände, Geschossplatten und Dachplatte verwenden dieselbe dauerhafte Kennung wie die Projektdatei. Mehrschichtige Decken heißen `decke/<Nr>`, Stützen `stuetze/<Nr>`, Träger `traeger/<Nr>`, Dächer `dach/<Kennung>`, freie Körper `koerper/<Kennung>`. Mit einer Sparrenlage kommen Sparren, Grat- und Kehlsparren und Wechsel unter `dach/<Kennung>/…` dazu, siehe [Sparrenlage](../BIM-36/Sparrenlage.md).

## Bedienung

- **Eigenschaften:** Wand, Stütze, Träger und mehrschichtige Decke zeigen den Abschnitt „Tragfunktion“ mit aktueller Angabe, Auswahl, Quelle und Stand. Eine Änderung zeigt Bisher und Neu und wirkt erst mit „Tragangabe übernehmen“.
- **Vor der Übergabe:** „Baustelle → Fachmodule → KIONOV.struct“ zeigt die Zahl der ungeklärten, tragenden und nicht tragenden Bauteile und listet die ungeklärten. „Zeigen“ wechselt in das Geschoss, wählt das Bauteil und rückt es in die Mitte. Beim nächsten Öffnen der Baustelle geht es in derselben Liste weiter.
- **Mehrere Bauteile:** In der Liste gewählte Bauteile erhalten eine gemeinsame Angabe, mit Vorher und Nachher. Geschossplatten, Dachplatte und Dächer werden hier angegeben. „Auch geklärte Bauteile zeigen“ erlaubt Korrekturen.
- **Rücknahme:** Jeder Auftrag ist ein Schritt und mit Strg+Z rücknehmbar.
- **Agent:** Derselbe Auftrag als JSON mit `"auftrag"` (`Plan::tragangabe_json`).

Die Liste sperrt den Fachauftrag nicht. Ungeklärte Bauteile sind zulässig und bleiben sichtbar.

## Verhalten bei Änderungen

- Eine gelöschte und neu gezeichnete Wand erhält eine neue Kennung und beginnt ungeklärt.
- Stützen, Träger und mehrschichtige Decken vergeben Nummern neu. Ihre Angabe endet deshalb mit dem Bauteil. Die Rücknahme des Löschens bringt sie zurück.
- Kopierte Bauteile beginnen ungeklärt.
- Projekte ohne diesen Projektteil öffnen unverändert, alle Bauteile sind ungeklärt. Eine gespeicherte Angabe ohne Quelle oder Stand wird beim Öffnen abgelehnt.

## Prüffälle

```sh
cargo test --locked --offline --release -p kionov-plan tragangaben::
cargo test --locked --offline --release -p kionov-plan baustelle::tragtest::
```

Prüfhaus 10 × 6 m, zwei Geschosse mit je fünf Wänden. Im Obergeschoss zusätzlich eine Stütze, ein Träger, eine mehrschichtige Decke und ein Satteldach. Das sind 17 Bauteile: 10 Wände, 2 Geschossplatten, Dachplatte, Decke, Stütze, Träger und Dach.

| Test | Soll |
| --- | --- |
| `alles_beginnt_ungeklaert` | 17 ungeklärt, auch bei tragend geplanter Wand |
| `kennungen_stimmen_mit_der_projektdatei_ueberein` | Wände, unterste Platte und Dachplatte mit der Kennung aus der Projektdatei |
| `auftrag_json_und_ruecknahme` | Hand und JSON ergeben denselben Stand, drei Schritte zurück und wieder vor |
| `ungueltige_auftraege_aendern_nichts` | leere Auswahl, unbekanntes Bauteil, fehlende Quelle oder fehlender Stand, Steuerzeichen, Überlänge, Auftrag ohne Wirkung, unbekannte Felder |
| `vorschau_aendert_nichts` | 17 → 0 ungeklärt, Projekt unverändert |
| `alte_nummer_uebernimmt_keine_angabe` | neue Wand und neue Stütze mit alter Nummer ungeklärt, Rücknahme stellt die Angabe her |
| `speichern_oeffnen_und_alter_bestand` | 9 tragend, 3 nicht tragend, 5 ungeklärt nach erneutem Öffnen, älteres Projekt ohne Angaben |
| `unbelegte_angabe_im_projekt_wird_abgelehnt` | Fehler mit Kennung des Bauteils |
| `sprung_zum_bauteil` | Geschoss, Auswahl und Bildmitte für Stütze, Decke und Wand, jedes Bauteil erreichbar |
| `schreibrecht_tragwerk` | Projektteil gehört zum Fachmodell Tragwerk |
| `eigenschaften_verlangen_quelle_und_stand` | Taste erst mit Quelle und Stand frei, Spalte 260 px breit |
| `liste_passt_in_alle_breiten` | Zahl, Sprung, Auswahl und Übernehmen bei 1440, 1280, 1024 und 720 px erreichbar |
| `angabe_aus_der_liste_uebernehmen` | 13 Bauteile in einem Schritt, Vorschau ändert nichts, Rücknahme |
| `sprung_und_zurueck_zur_liste` | „Zeigen“ wählt Wand 1, danach dieselbe Liste |

## Grenzen

- **KIONOV.struct wertet die Angaben noch nicht aus.** Sie stehen im Projektkopf der `.kplan`. Das Übergabeformat ist unverändert. Die Liste weist darauf hin, dass die Zuordnung in STRUCT bis dahin von Hand erfolgt.
- PLAN prüft, ob Quelle und Stand eingetragen sind, nicht ob sie zutreffen. Eine Angabe ist keine fachliche Freigabe.
- Eine Wand hat eine Angabe für das ganze Bauteil, nicht für einzelne Abschnitte oder Schichten.
- Beim Dach gilt die Angabe für das Dach als Ganzes. Kellerkörper aus dem Gelände stehen nicht in der Liste.
- Der Sprung zu Platten und Dächern zeigt die Stelle im Grundriss, ohne Auswahl.
- Der IFC-Export schreibt die Angabe nicht.

## Offene Punkte

1. Entscheidung zum Übergabeformat: PLAN könnte je Wand das von KIONOV.struct bereits gelesene Feld `structure` mit `rolle` und der Quelle als Annahme schreiben. Frühere PLAN-Ausgaben lehnen Objektzeilen mit unbekannten Feldern ab.
2. Wünsche an KIONOV.struct: Tragangaben für Geschossplatten, Dachplatte, Dächer und mehrschichtige Decken lesen, Stützen und Träger aus `tragwerk` übernehmen und die Angabe bei Wänden mit Wandprofil nicht auf „Offen“ zurücksetzen.
3. `Plan::tragangabe_json` ist noch nicht an die Werkzeuge des Agenten angeschlossen.
