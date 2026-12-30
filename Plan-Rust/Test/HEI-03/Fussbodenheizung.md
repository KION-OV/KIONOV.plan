# HEI-03 · Fußbodenheizung

Stand 29. Dezember 2026 · Paket HEI-03 · nur synthetische Daten

> **Prüfstand:** Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Sechs Prüfbilder sind vorbereitet, noch nicht aufgenommen. Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und wurden vor dem Programm festgelegt. Eine unabhängige fachliche Gegenprobe durch eine Person steht aus.

## Umfang

PLAN leitet für jeden beheizten Raum die belegbare Fläche aus dem Modell ab, verlegt die Kreise, führt sie zum Verteiler und vergleicht die Leistung mit der Heizlast aus HEI-01.

| Schritt | Woher |
| --- | --- |
| Raumfläche | erkannter Raum am gewählten Punkt |
| Abzug | Randabstand, Wandbekleidung, Dusche, Küche, Einbauschrank, Stütze, Treppe, Luftraum, Schacht, Verteiler, Schornstein und Feuerstätte |
| Bodenaufbau und Belag | Innenausbau des Raums (BIM-17, BIM-41) |
| Vorlauf und Rücklauf | Heizkreis aus HEI-02 |
| Raumtemperatur und Heizlast | HEI-01 |
| Grenzwerte, Rohr, Wärmeleitfähigkeiten | „Vorgaben“ im Projekt, jeweils mit Quelle und Stand |

Einzelne Möbel lassen sich je Raum zusätzlich aussparen oder freigeben, zum Beispiel eine bodengleiche Dusche.

Im Programm steht **kein** Grenzwert für Kreislänge, Bodentemperatur oder Estrichfeld und keine Wärmeleitfähigkeit. Für die gebräuchlichen Zahlen lag keine Quelle vor, die sich ohne die Norm prüfen ließ. PLAN schlägt sie deshalb nicht vor und meldet sie als offen, bis sie eingetragen sind.

## Abgleich mit den anderen Modulen

| Modul | Vorhanden | Folge |
| --- | --- | --- |
| HEI-01, HEI-02 in PLAN | Heizlast je Raum, Übertemperatur, Leistung aus K_H, Grenze der Bodentemperatur, Deckung | Werden aufgerufen. Neu ist nur K_H aus dem Bodenaufbau. |
| ENERGY | Stündlicher Energiebedarf, ausdrücklich ohne Rohrhydraulik. Keine Verlegung, keine Auslegung von Heizflächen | Nichts nachgebaut |
| BUILDINGPHYSICS | Fußbodenheizung nur als Angabe im KlimaHaus-Nachweis, etwa für die Dämmung unter der Heizebene. Keine Verlegung, keine Leistung | Nichts nachgebaut. Die Wärme nach unten bleibt offen. |

## Verlegung

Quadratische Felder mit der doppelten Weite des Verlegeabstands füllen die belegbare Fläche. Nur ganze Felder zählen. Ein Baum verbindet die Felder, das Rohr läuft einmal um ihn herum. Vorlauf und Rücklauf liegen dadurch nebeneinander, und im Feld kreuzt sich nichts.

- belegte Fläche = N · (2 · VA)²
- Rohr im Feld = 4 · N · VA
- Kreislänge = Rohr im Feld + 2 · Anbindung

**Teilung.** Überschreitet ein Kreis die eingetragene Kreislänge, teilt PLAN den Raum quer zur längsten Kante in möglichst gleich große, zusammenhängende Gruppen. Die Anbindung zählt mit.

**Bewegungsfugen.** Mit eingetragener Feldlänge oder Feldfläche teilt PLAN zu große Estrichfelder. Eigene Fugen je Raum ersetzen diese Teilung. Kein Kreis quert eine Fuge. Quert eine Anbindung eine Fuge, steht ein Hinweis am Raum.

**Randzone.** Ein Streifen vor den Außenwänden oder vor gewählten Wänden erhält eigene Kreise mit eigenem Abstand und eigener Bodentemperatur.

**Anbindung.** Der kürzeste Weg durch die Türen kommt aus der vorhandenen Wegsuche. Gibt es keinen, bleiben Anbindung und Kreislänge offen.

## Leistung

K_H gibt der Hersteller mit Quelle vor. Fehlt er, rechnet PLAN ihn aus vier Widerständen in Reihe:

| Widerstand | Formel |
| --- | --- |
| Rohrwand | T · ln(d_a / d_i) / (2π · λ_R) |
| Rohrlage | T · ln(T / (π · d_a)) / (2π · λ_E) |
| Estrich über der Rohrachse | z / λ_E mit z = d_E − d_a / 2 |
| Schichten darüber | Σ d / λ |

T ist der Verlegeabstand. Rohrlage und Estrich folgen aus dem bekannten Formfaktor einer Rohrreihe in der Tiefe z unter einer Oberfläche mit einheitlicher Temperatur:

S / L = 2π / ln[(2T / (π · d_a)) · sinh(2π · z / T)]

Für z ≥ T / 2 ist sinh(x) ≈ eˣ / 2 mit weniger als 0,2 % Abweichung, damit wird T / (S / L · λ_E) = z / λ_E + T · ln(T / (π · d_a)) / (2π · λ_E). Bei flacherer Deckung ist die Näherung gröber, im Wohnraum der Abnahme mit z = 62 mm und T = 150 mm bleibt der Fehler im Logarithmus unter 0,006.

Die Wärmestromdichte q löst (q / 8,92)^(1 / 1,1) + q · R = Δθ. K_H ist q / Δθ und geht an HEI-02. Dort greifen Grenze der Bodentemperatur, Grenzwärmestromdichte und Deckung wie bei einer Heizfläche von Hand. Der Fensterbereich „Heizlast je Raum“ zeigt diese Flächen mit dem Vermerk „aus den Kreisen“. Sie stehen nicht im Projekt und lassen sich dort nicht ändern.

Die Quellen für Übertemperatur, K_H und Basiskennlinie nennt der Bericht zu [HEI-02](../HEI-02/Heizflaechen.md). Die Norm EN 1264 lag nicht vor. Die Rechnung ist eine Vorbemessung und kein Nachweis danach.

**Zu wenig Leistung.** PLAN nennt Bedarf, Leistung und Fehlbetrag in Watt und dazu, was im Raum hilft: enger verlegen mit der Leistung bei 10 cm, Vorlauf anheben, Belag mit kleinerem Widerstand oder ein zusätzlicher Heizkörper. Begrenzt schon die Bodentemperatur, sagt PLAN, dass ein wärmerer Vorlauf nicht hilft, und nennt mehr Fläche, einen Heizkörper oder eine kleinere Heizlast.

## Änderungen am Modell

Ohne Handarbeit folgen die Kreise jeder Änderung an Wand, Einbau, Boden oder Verteiler. „So festhalten“ oder ein verschobener Punkt macht den Raum zur Handführung. Ändern sich danach Raum, Einbauten, Fugen oder Verteiler, bleibt das Rohr liegen und gilt als **veraltet**. Seine Leistung zählt dann nicht mehr. „Automatisch verlegen“ führt die Kreise neu.

## Bedienung

Der Bereich „Fußbodenheizung“ öffnet über die Befehlssuche oder den Projektbrowser. Er enthält „Raum beheizen …“, „Neuer Verteiler …“, „Vorgaben …“, „Rohr verschieben …“ und „Rohrführung …“. Jede Eingabe zeigt zuerst eine Vorschau.

| Vorgang | Wirkung |
| --- | --- |
| `raum` | Raum beheizen oder ändern |
| `verteiler` | Verteiler setzen oder ändern |
| `vorgaben` | Grenzwerte, Rohr, Wärmeleitfähigkeiten, Rohre in 3D zeigen |
| `punkt` | Punkt eines Rohrs verschieben, einfügen, entfernen |
| `fuehrung` | Kreise festhalten oder wieder automatisch verlegen |
| `entfernen` | Raum oder Verteiler herausnehmen |

Jeder Vorgang ist ein Rücknahmeschritt. Der KI-Agent nutzt dieselben Vorgänge über den Fachauftrag „fussbodenheizung“. Der Auszug für den Agenten enthält keine Quellenangaben.

Der Grundriss zeigt Rohre, Kreisnummern, Längen, Fugen und Verteiler. In 3D liegen die Rohre auf der Unterkante des Estrichs. „Rohre in 3D zeigen“ blendet Estrich und Belag der beheizten Räume aus. Die Mengenliste enthält belegte Fläche, Rohrlänge je Kreis und Verteiler.

Ältere Projektdateien haben das Feld nicht und öffnen unverändert. Es entsteht erst mit der ersten Eingabe.

## Daten für den Verlegeplan (PLN-19)

`crate::fussbodenheizung::verlegung(doc, book)` liefert Verteiler und Räume. Jeder Kreis hat Kennung („BH-03.1“), Nummer am Verteiler („2.1“), Zone, Verlegeabstand, Rohr und Anbindung als Linienzug, Längen und eine Stelle für die Beschriftung. Offene Werte sind `None`. Papierplan 1:50 und Beschriftung gehören zu PLN-19.

## Ergebnisse der Handrechnung

| | Bad mit Dusche | Wohnraum mit Kücheninsel |
| --- | ---: | ---: |
| Raumfläche | 7,50 m² | 40,00 m² |
| Belegbar | 5,54 m² | 34,58 m² |
| Belegt | 5,16 m² | 33,84 m² |
| Verlegeabstand | 10 cm | 15 cm |
| Kreise | 1 mit 57,2 m | 3 mit 71,1, 80,1 und 82,0 m |
| Vorlauf und Rücklauf | 35/30 °C | 35/28 °C |
| Bodentemperatur | 28,4 °C | 24,1 °C |
| Leistung | 234,7 W | 1419,7 W |
| Heizlast | 433,0 W | 1351,5 W |
| Ergebnis | es fehlen 198,3 W | reicht, Reserve 68,2 W |

**Grenzfall.** Mit 45/40 °C würde der Badboden 33,45 °C warm. Eingetragen sind 33 °C. Die Leistung zählt nur bis 516,0 W und reicht damit noch.

## Tests

```sh
cargo test --locked --offline --release -p kionov-plan fussboden
```

| Test | Prüft |
| --- | --- |
| `abnahme_bad_mit_dusche` | **Abnahme.** Fläche, Rohr, Kreislänge, Leistung, Fehlbetrag und Abhilfe |
| `abnahme_wohnraum_mit_kuecheninsel` | **Abnahme.** Drei Kreise mit Längen, Nummern, Leistung und Reserve |
| `grenzfall_oberflaechentemperatur` | **Abnahme.** Begrenzte Leistung und Text ohne falschen Rat |
| `verschobene_wand_fuehrt_die_kreise_nach` | **Abnahme.** Neue Kreise nach der Wandänderung und Rücknahme |
| `von_hand_gefuehrte_kreise_werden_veraltet` | **Abnahme.** Handführung bleibt, gilt als veraltet und zählt nicht |
| `bewegungsfuge_teilt_die_kreise` | Teilung nach Feldlänge, eigene Fuge, querende Anbindung |
| `randzone_vor_aussenwaenden` | Streifen, eigener Abstand, offene Vorgabe |
| `fehlende_angaben_bleiben_offen` | Jede fehlende Angabe wird genannt, Kennwert des Herstellers |
| `stempel_folgt_nur_der_geometrie`, `punkte_bearbeiten`, `einbauten_waehlen` | Handführung und Aussparungen |
| `speichern_oeffnen_und_zuruecknehmen`, `neue_geschossordnung` | Datei, ältere Dateien, Rücknahme |
| `agent_von_der_antwort_bis_zur_ruecknahme`, `jede_operation_mit_fehlender_angabe`, `gleiche_fachoperation_wie_von_hand`, `auszug_ohne_quellen` | KI-Agent |
| `mengen_und_zeichnung`, `rohre_in_3d`, `heizlast_zaehlt_die_verlegten_kreise` | Ausgabe und Anbindung |
| `masken_aendern_ohne_eingabe_nichts`, `rohr_mit_zwei_klicks_verschieben`, `rohrfuehrung_mit_der_maus_und_zurueck`, `bedienung_ist_in_jeder_fenstergroesse_erreichbar` | Bedienung |

Prüfbilder: `Fussbodenheizung-Uebersicht`, `-Maske`, `-Grenze`, `-Veraltet`, `-Grundriss` und `-3D`.

## Grenzen

- Die Bodentemperatur ist ein Mittelwert je Zone. Direkt über dem Rohr ist der Boden wärmer.
- Die Wärme nach unten und die Leistung der Anbindungen sind nicht gerechnet.
- Anbindungen sind einzelne Linien für Vor- und Rücklauf. Sie laufen im Plan über andere Felder und haben untereinander keinen Abstand.
- Im Feld rundet PLAN nach Mindestbiegeradius der Rohrachse aus dem belegten Rohrdatenblatt. Ohne Radius bleibt der Polygonzug eine Schätzung. Die automatische Aufteilung nutzt weiterhin die ursprüngliche Länge. Der Übergang zur gemeinsamen Anschlusstrasse und Kollisionen zwischen Rohren sind nicht nachgewiesen.
- Einbauten sind im Grundriss Rechtecke.
- Ein Raum in L-Form erhält an der Innenecke keine automatische Fuge.
- Der Verteiler muss auf demselben Geschoss stehen.
- Räume mit Fußbodenheizung lassen sich beim Kopieren eines Hauses nicht spiegeln.
- IFC4 und IFC4.3 enthalten Verteilerschränke sowie aktuelle Feldrohre mit Rohrdaten, Radius und Höhenbezug. Die Anschlusstrasse liefert eine geschätzte Länge. Der Mantel ist keine geschlossene Volumengeometrie. Armaturen und Anschlüsse fehlen. Die Kosten nutzen Rohrmeter und Verteilerstücke mit der bestehenden Preiszuordnung.
- Hydraulischer Abgleich und Rohrnetz gehören zu HEI-05 und HEI-06.

## Änderungen an gemeinsamen Dateien

Alle Zeilen tragen `HEI-03`.

| Datei | Eintrag |
| --- | --- |
| `src/detail.rs`, `src/journal/ausstattung.rs`, `src/hausgruppe/kopie.rs`, `src/raum/fenster.rs` | Feld `fussbodenheizung` im Projektstand, in einer `Box` wegen der Größengrenze von `Plan` |
| `src/heizlast/` | Bilanz mit den verlegten Kreisen. Der Grenzwärmestrom darf jetzt auch bei Heizflächen von Hand fehlen, wenn eine zulässige Bodentemperatur eingetragen ist |
| `src/ausbau/ansicht.rs`, `src/raum.rs` | Rohre in 3D, auf Wunsch ohne Estrich und Belag |
| `src/moebel/lage.rs` | Welche Einbauten fest am Boden stehen |
| `src/agent/fachauftraege.rs`, `src/mengen.rs`, `src/ifc_schema/inhalt.rs`, `src/fensterprobe.rs` | Je ein Eintrag im Verzeichnis |

## Offene Punkte

- Am 30. Dezember 2026 sind sieben gezielte Prüfungen bestanden. Zwei Viertelkreise teilen sich 100 mm, der größte Radius beträgt 50 mm. Die [Probe](../../src/fussbodenheizung/bogen.rs) mit zwei 1-m-Schenkeln ergibt 1,90 + π × 0,05 = 2,05708 m. Bei 51 mm ist die Stelle zu eng.
- Im Bad wurden 20 mm und 500 mm über die [Maske](../../src/fussbodenheizung/tests.rs) geprüft. Der erste Fall berücksichtigt die Bogenlänge mit einem synthetischen Preis von 2 €/m. Im zweiten bleiben Menge und Leistung offen. Beide IFC-Schemata wurden intern zurückgelesen, die Rücknahme wurde geprüft. Unabhängige IFC-Prüfung und Fensterbilder stehen aus.
- Fachliche Gegenprobe mit einem echten Datenblatt und der Norm.
- Quellen für Grenzwerte über ein Regelprofil bereitstellen.
