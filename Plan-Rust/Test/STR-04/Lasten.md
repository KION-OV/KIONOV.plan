# STR-04 · Lasten und Kombinationen aus dem PLAN-Modell

Stand 25. Dezember 2026 · Paket STR-04 · nur synthetische Daten

**Prüfstand:** Typprüfung (`check --tests --offline -p tragwerk`) am 25. Dezember 2026 nach Übernahme von 58a0235 fehlerfrei und ohne Warnungen. Die Tests sind geschrieben und übersetzen, sind aber noch nicht gelaufen. Den Testlauf übernimmt die Koordination. Die Oberfläche wurde nicht angesehen.

**Keine fachliche Freigabe.** Eine unabhängige Gegenprobe durch eine Tragwerksplanerin oder einen Tragwerksplaner ist offen.

## Was schon rechnete

| Baustein | Stand vorher | Jetzt |
| --- | --- | --- |
| `lastmanager` | Eigengewicht, Bodenaufbau, Raumlasten und Lastbilanz, Eingabe von Hand | wird aus Schichten und Raumbuch gefüllt |
| `einwirkung`, `norm` | Katalog, γ, ψ, Kombinationen für DE und AT, Ausschlüsse | wird über eine strukturierte Vorgabe aufgerufen |
| `lastmodelle`, `wetter` | Schichten, Schnee, Wind, Stellungen, Kräftebilanz | erhält die Lastbilder der Gebäudehülle |
| `gebaeudelasten` | Dachzonen für Schnee und Wind, ohne Verbindung zum Lastmodell | angeschlossen, Fassadenzonen A bis E ergänzt |

Rechenverfahren, Kennwerte und Kombinationsregeln sind unverändert. In `norm.rs` ist nur die Meldung über der Grenze von 512 genauer. Ergänzt ist in `wind.rs` die Verteilung der vorhandenen Druckbeiwerte A bis E auf die Wände.

## Umfang

Der neue Teil liegt in [`lastansatz`](../../Tragwerk/src/lastansatz.rs).

| Schritt | Regel |
| --- | --- |
| Eigengewicht | Tragende Bauteile mit Wichte aus dem Modell oder aus der belegten Stoffliste |
| Schichten | Putz und Dämmung der Wand aus PLAN, Boden- und Deckenaufbau aus PLAN, eigene Schichten für Dächer |
| Trennwände | Zuschlag zur Nutzlast (nur DE, bis 5 kN/m) oder Linienlast, nie beides |
| Nutzlast | Raumbuch über den vorhandenen Katalog. Eindeutige Nutzungen erhalten in DE einen Vorschlag, eigene Regeln haben Vorrang |
| Wartung | Mannlast je Stelle, alternativ zueinander und nicht mit Schnee |
| Schnee, Wind | Über `gebaeudelasten` auf tragende Dach- und Wandflächen |
| Kombinationen | Vorhandene Regeln. Windstellungen und Schneestellungen schließen sich jeweils aus |

Die Vorschau zeigt je Lastfall Herkunft, Quelle, Bauteil, Menge, Wert, Summe und das erste Bauteil im Lastabtrag. Sie zählt die wirklichen Lastzeilen des Fachmodells. Zu finden ist sie im Lastmanager unter „Ansatz aus PLAN“.

### Bestätigung

Nach der Übernahme ist der Ansatz unbestätigt, und `System::netz` lässt keinen Rechenlauf zu. Bestätigen lässt er sich erst, wenn jeder offene Punkt behoben oder begründet ist. Ändern sich Geometrie, Querschnitt, Wichte, Lasten, Einwirkungen oder die PLAN-Revision, gilt er als veraltet. Lager und Steifigkeit gehören nicht dazu.

Für die Maßsuche in STR-18 gibt es `lastansatz::nachfuehren`. Die Funktion passt die Lasten einer Kopie an geänderte Querschnitte an, wenn der Ausgangsstand bestätigt ist. Die Kopie bleibt unbestätigt und verliert ihre Rechenerlaubnis beim Speichern. Wer das Ergebnis übernimmt, bestätigt den Ansatz neu.

### Doppelzählung

- Steckt die Dämmung oder der Putz schon in der Dicke der Schale, setzt der Ansatz die Schichten nicht noch einmal an und meldet die Wand.
- Trägt ein Bauteil bereits ein eigenes Eigengewicht, kommt kein zweites hinzu.
- Eine Trennwand mit eigener Last erhält weder Zuschlag noch zweite Linienlast.
- Die Bilanz führt je Bauteil Eigengewicht, Schichten, Bodenaufbau und Trennwand getrennt. Kommt dieselbe Quelle auf zwei Wegen an, ist die Bestätigung gesperrt.
- Wandschalen reichen bis zur Plattenmitte. Das doppelt belegte Volumen am Knoten wird in kN ausgewiesen und bleibt enthalten.

## Handrechnung

Alle Wichten und die Faktoren für AT sind Prüfannahmen.

### Decke mit Öffnung, DE

Platte 6 × 4 m, Loch 2 × 2 m, Dicke 0,20 m, netto 20 m². Bodenaufbau 15 mm Belag, 60 mm Estrich, 30 mm Dämmung. Vier Ecklager.

| Anteil | Rechnung | Summe |
| --- | --- | --- |
| Tragschicht | 20 · 0,20 · 25 | 100,00 kN |
| Aufbau | 20 · (0,015 · 22 + 0,06 · 22 + 0,03 · 1) = 20 · 1,68 | 33,60 kN |
| **G** | | **133,60 kN** |
| Trennwand | 0,115 · 2,5 · 10 = 2,875 kN/m, Stufe bis 3 kN/m, Zuschlag 0,8 kN/m² | |
| **Q A2** | 20 · (1,5 + 0,8) | **46,00 kN** |
| Größte Auflast nach 6.10 | 1,35 · 133,6 + 1,5 · 46 | 249,36 kN |

### Dieselbe Decke, AT

| Anteil | Rechnung | Summe |
| --- | --- | --- |
| Trennwand als Linienlast | 3,0 · 2,875 | 8,625 kN |
| **G** | 133,6 + 8,625 | **142,225 kN** |
| **Q** | 20 · 2,0 | **40,00 kN** |

Ohne belegte Faktoren für die Nutzung bleibt der Raum offen, es entsteht kein Ersatzwert.

### Schnee, 10 × 8 m Flachdach

| Variante | Rechnung | Summe |
| --- | --- | --- |
| DE, Zone 2, 300 m | sk = 0,25 + 1,91 · ((300 + 140) / 760)² = 0,8902 kN/m², 0,8 · sk · 80 | 56,97 kN |
| AT, sk = 2,1 kN/m² als Prüfannahme | 2,1 · 0,8 · 80 | 134,40 kN |

### Wind nach +X, DE, Höhe 3 m, qp = 0,65 kN/m²

h/d = 0,3 und e = 6 m. Zwischen h/d 0,25 und 1 interpoliert: cpe,D = 0,70667 und cpe,E = −0,31333. Der Innendruck hebt sich in Windrichtung auf.

| Größe | Rechnung | Summe |
| --- | --- | --- |
| Horizontal | 0,65 · (0,70667 + 0,31333) · 8 · 3 | 15,912 kN |
| Dachsog mit cpi = 0,2 | 0,65 · (1,8 · 1,8 + 3,0 · 1,2 + 19,2 · 0,7 + 56 · 0,6 + 80 · 0,2) | 45,422 kN |

### Wand mit Schichten

Wand 4 × 3 m, Tragschicht 175 mm, außen 20 mm Putz und 160 mm Dämmung, innen 15 mm Putz.

| Fall | Rechnung | Summe |
| --- | --- | --- |
| Schale 175 mm | 12 · 0,175 · 25 | 52,50 kN |
| Schichten | 12 · (0,02 · 18 + 0,16 · 1,5 + 0,015 · 18) | 10,44 kN |
| Schale 370 mm | 12 · 0,37 · 25, keine weiteren Schichten, Meldung mit Kennung | 111,00 kN |

## Tests

Die Tests stehen in [`lastansatz/tests.rs`](../../Tragwerk/src/lastansatz/tests.rs) und in [`norm.rs`](../../Tragwerk/src/norm.rs).

| Test | Inhalt |
| --- | --- |
| `decke_mit_oeffnung_de_lastsumme_gleich_lagersumme` | Summen, Bilanz, Lagersumme aus dem Rechenkern, größte Kombination |
| `oesterreich_mit_linienlast_und_eigenen_faktoren` | zweite nationale Variante, fehlende Faktoren |
| `fehlende_angaben_bleiben_mit_kennung_offen` | Wichte, Nutzung, Klima, Querverteilung, Land |
| `gewicht_zaehlt_nur_einmal` | vorhandenes Eigengewicht, erneuter Ansatz, Zuschlag oder Linienlast |
| `wandschichten_zaehlen_nur_ausserhalb_der_schale` | Schalendicke mit und ohne Schichten |
| `schnee_und_wind_auf_dach_und_fassade` | Handrechnung, Ausschlüsse, Lastsumme gleich Lagersumme je Fall |
| `oertlicher_schnee_in_oesterreich_und_fehlende_zone` | AT mit örtlichem Wert, fehlende Zone |
| `norm::keine_kombination_ist_abgedeckt` | Nachweis an der vollständigen Menge, 73 Kombinationen |
| `norm::grenze_nennt_die_volle_fallzahl` | 456 Fälle möglich, 1.096 gesperrt mit Zahl in der Meldung |
| `zu_viele_kombinationen_sperren_den_ansatz` | 28 Fälle über der Grenze von 512, Sperre statt Auswahl |
| `aenderung_macht_den_ansatz_veraltet` | Querschnitt, Last und PLAN-Revision |
| `suchschritt_fuehrt_das_eigengewicht_nach` | Kopie für STR-18 |

## Grenzen

- **Zahl der Kombinationen:** Rechenkern und `norm` nehmen zusammen höchstens 512 Basisfälle und Kombinationen auf. Ein übliches Haus mit zwei Nutzungskategorien braucht 1.096 und ist deshalb gesperrt. Warum nicht gekürzt wird, steht im nächsten Abschnitt.
- **Mehrere Nutzungskategorien** gelten in `norm` als unabhängige Einwirkungen: Eine führt, die andere wirkt mit ψ0. Ob sie zusammen mit Wind und Schnee als eine gemeinsame Einwirkung anzusetzen sind (EN 1991-1-1, 3.3.1), ist fachlich zu klären. Die Fundstelle ist nicht am Normtext geprüft. Der bisherige Ansatz könnte dann auf der unsicheren Seite liegen.
- **Wanddicke aus PLAN:** PLAN übergibt derzeit die Gesamtdicke samt Putz und Dämmung als Schalendicke. Das Eigengewicht rechnet dann die ganze Dicke mit der Wichte der Tragschicht. Die Vorschau nennt jede betroffene Wand.
- **Wind in DE** ohne eigene Druckbeiwerte gilt nur für ein rechteckiges Einzelgebäude ohne Dachüberstand bis 15 m Höhe. Andere Formen und AT brauchen belegte Druckbeiwerte. Diese Grenze bestand schon in `gebaeudelasten`.
- **Fassadenflächen ohne tragende Wand**, etwa Giebeldreiecke, Dachrand und Sockel, sowie Dachflächen ohne tragende Schale werden mit m² und kN genannt und nicht angesetzt. Sparren und Pfetten erhalten noch keine Flächenlast.
- **Öffnungen in Wänden** geben Winddruck an die beiden langen Ränder ab. Das ist eine Annahme des Ansatzes. Andere als rechteckige Öffnungen bleiben offen.
- **Außergewöhnlicher Schnee** (norddeutsches Tiefland) ist nicht angeschlossen.
- **Treppen, Fenster und Türen** stehen als offene Punkte. Ihr Gewicht fehlt.
- **Innenausbau** aus dem Projektteil `ausbau` (Vorsatzschalen, Unterdecken) liest das Tragwerk noch nicht. Unterdecken aus dem Deckenaufbau sind enthalten.
- **Einzellasten Qk** des Katalogs stehen am Raum. Eine örtliche Stellung legt der Ansatz nicht an, die Vorschau weist je Raum darauf hin.
- **Nutzlasten** sind Vollbelastung. Feldweise Stellungen, Flächen- und Geschossabminderung bleiben von Hand.
- **Räume** wie Flur, Küche, Bad, Technik oder Garage erhalten keinen Vorschlag, weil ihre Kategorie vom Gebäude abhängt.
- **AT:** Der Katalog enthält keine Zahlenwerte. Nutzlast, γ und ψ kommen aus belegten Projektangaben.
- **Bestehendes Lastbuch:** Hat der Entwurf schon ein eigenes Lastbuch oder eigene Wetterbilder, wird nichts überschrieben. Der Ansatz bricht mit einer Meldung ab.

## Warum keine Kombination entfällt

**Regel:** Eine Kombination darf nur entfallen, wenn ihre Beiwerte in der konvexen Hülle der gebildeten Kombinationen derselben Art liegen. Dann liegt bei linearer Rechnung jede ihrer Schnittgrößen zwischen denen der gebildeten.

**Ergebnis für 6.10 (DE):** Keine erfüllt die Regel. Zu jeder Kombination gibt es ein Schnittgrößenbild, das nur bei ihr sein Maximum hat: Die führende Einwirkung wirkt stark ungünstig, die begleitenden wirken schwach ungünstig, die fehlenden günstig. Ohne diese Kombination würde das Maximum unterschätzt.

| Fall | Kombinationen | davon abgedeckt | mit Basisfällen |
| --- | --- | --- | --- |
| DE, 1 Nutzung, Schnee, 2 Wind | 73 | 0 | 78 |
| DE, 1 Nutzung, Schnee, 16 Wind | 437 | 0 | 456 |
| DE, 1 Nutzung, Schnee, 16 Wind, Wartung | 539 | 0 | 559, gesperrt |
| DE, 2 Nutzungen, Schnee, 16 Wind | 1.076 | 0 | 1.096, gesperrt |
| AT mit 6.10a/b, 2 Nutzungen, Schnee, 16 Wind | 1.348 | 136 | 1.368, gesperrt |

In AT wären nur Kombinationen nach 6.10a mit günstigem G entbehrlich. Sie liegen zwischen Kombinationen nach 6.10b. Das gilt nicht mehr bei abhebenden Lagern oder Theorie II. Ordnung und reicht ohnehin nicht bis 512. Deshalb wird auch dort nichts weggelassen.

`norm` bildet die Kombinationen unverändert. Über der Grenze zählt es weiter und nennt in der Meldung die nötige Zahl. Der Test `keine_kombination_ist_abgedeckt` führt den Nachweis an der vollständigen Menge mit 73 Kombinationen. Die größeren Fälle hat ein getrenntes Skript mit denselben Regeln geprüft.

**Vorschlag:** Bei linearem Tragwerk nur die Basisfälle lösen, hier 20, und die Kombinationen daraus überlagern. Dann fällt nichts weg und die Gleichungen werden seltener gelöst. Das ändert den Rechenkern und die Ablage der Ergebnisse und braucht eine eigene Entscheidung. Die zweite Grenze von 3,2 Millionen Ergebnissen lässt bei 1.096 Fällen rund 2.900 Knoten und Elemente zu. Bei Kontakt oder Theorie II. Ordnung gilt die Überlagerung nicht.

## Zusammenspiel

- **STR-11:** Freie Platten, Dachflächen und Kellerwände laufen über Kontur, Dicke und Rolle mit, ohne eigene Sonderfälle.
- **STR-18:** `bemessung/` ist unverändert. Der Lauf muss nach einer Maßänderung `lastansatz::nachfuehren` aufrufen, sonst verweigert `System::netz` das Rechnen. Die Stelle ist die Schleife in `bemessung/lauf.rs`, zwischen `uebernehmen` und `s.system.bestaetigt = …`:

  ```rust
  if start.system.lastansatz.is_some() {
      s.system = crate::lastansatz::nachfuehren(&start.system, &s.system, p)?;
  }
  ```
- **Zusammenführung:** Der Umzugszweig `feature/str-11-umzug-struct` (58a0235, darin STR-11, STR-13 und STR-17) ist ohne Konflikt übernommen. `git merge-tree` meldet auch mit den aktuellen Zweigen STR-07, STR-08, STR-12, STR-14, STR-15, STR-16 und STR-18 keinen Konflikt (25. Dezember 2026). Das vergleicht nur Text, die Typprüfung nach diesen Zusammenführungen ist offen.

## Nötige Änderungen an gesperrten Dateien

- `Roadmap.md`: STR-04 auf „In Prüfung“ setzen und auf diesen Bericht verweisen.
- `Cargo.toml`, `Cargo.lock` und `LIZENZEN` brauchen keine Änderung.
