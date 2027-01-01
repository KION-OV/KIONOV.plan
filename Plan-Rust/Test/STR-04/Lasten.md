# STR-04 · Lasten und Kombinationen aus dem PLAN-Modell

> Ergänzung vom 1. Januar 2027 · Für die neuen Rechenwege, Eingaben und verbleibenden Grenzen gilt die [Fachprüfung DE und AT](../STR-18/Fachpruefung-DE-AT.md). Der folgende Bericht dokumentiert den bisherigen Stand.

Stand 25. Dezember 2026 · Paket STR-04 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Die Oberfläche wurde nicht am Bildschirm geprüft.

**Keine fachliche Freigabe.** Eine unabhängige Gegenprobe durch eine Tragwerksplanerin oder einen Tragwerksplaner ist offen.

## Was schon rechnete

| Baustein | Stand vorher | Jetzt |
| --- | --- | --- |
| `lastmanager` | Eigengewicht, Bodenaufbau, Raumlasten und Lastbilanz, Eingabe von Hand | wird aus Schichten und Raumbuch gefüllt |
| `einwirkung`, `norm` | Katalog, γ, ψ, Kombinationen für DE und AT, Ausschlüsse | wird über eine strukturierte Vorgabe aufgerufen |
| `lastmodelle`, `wetter` | Schichten, Schnee, Wind, Stellungen, Kräftebilanz | erhält die Lastbilder der Gebäudehülle |
| `gebaeudelasten` | Dachzonen für Schnee und Wind, ohne Verbindung zum Lastmodell | angeschlossen, Fassadenzonen A bis E ergänzt |

Elemente, Gleichungslöser und Kennwerte sind unverändert. Die Kombinationsregel ist an einer Stelle ergänzt: Gekennzeichnete Nutzlasten führen gemeinsam, siehe [Mehrere Nutzungskategorien](#mehrere-nutzungskategorien). Neu ist, dass der Rechenkern über 512 Fällen bei linearer Rechnung nur die Basisfälle löst und die Kombinationen überlagert, siehe [Rechenverfahren](#rechenverfahren-für-kombinationen). In `norm.rs` richtet sich die Fallgrenze jetzt danach, und die Meldung nennt die nötige Zahl. In `wind.rs` ist die Verteilung der vorhandenen Druckbeiwerte A bis E auf die Wände ergänzt.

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
| Kombinationen | Vorhandene Regeln, alle Nutzlasten führen gemeinsam. Windstellungen und Schneestellungen schließen sich jeweils aus |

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

Die Tests stehen in [`lastansatz/tests.rs`](../../Tragwerk/src/lastansatz/tests.rs), [`norm.rs`](../../Tragwerk/src/norm.rs) und [`ueberlagerung_test.rs`](../../Tragwerk/src/ueberlagerung_test.rs).

| Test | Inhalt |
| --- | --- |
| `decke_mit_oeffnung_de_lastsumme_gleich_lagersumme` | Summen, Bilanz, Lagersumme aus dem Rechenkern, größte Kombination |
| `zwei_nutzungen_fuehren_gemeinsam` | Wohnen und Büro auf einer Decke, größte Auflast 1,35 · 142,225 + 1,5 · 35 = 244,50 kN |
| `oesterreich_mit_linienlast_und_eigenen_faktoren` | zweite nationale Variante, fehlende Faktoren |
| `fehlende_angaben_bleiben_mit_kennung_offen` | Wichte, Nutzung, Klima, Querverteilung, Land |
| `gewicht_zaehlt_nur_einmal` | vorhandenes Eigengewicht, erneuter Ansatz, Zuschlag oder Linienlast |
| `wandschichten_zaehlen_nur_ausserhalb_der_schale` | Schalendicke mit und ohne Schichten |
| `schnee_und_wind_auf_dach_und_fassade` | Handrechnung, Ausschlüsse, Lastsumme gleich Lagersumme je Fall |
| `oertlicher_schnee_in_oesterreich_und_fehlende_zone` | AT mit örtlichem Wert, fehlende Zone |
| `norm::keine_kombination_ist_abgedeckt` | Nachweis an der vollständigen Menge, 73 Kombinationen |
| `norm::nutzlasten_fuehren_gemeinsam` | 161 statt 180 Kombinationen, Beiwerte von Hand, jede frühere Kombination liegt zwischen zwei neuen |
| `norm::grenze_nennt_die_volle_fallzahl` | linear 1.076 Kombinationen, mit Lastschritten oder abhebendem Lager gesperrt mit Zahl in der Meldung |
| `ueber_512_faelle_werden_linear_ueberlagert` | Gebäude mit Schnee, 16 Wind und 10 Wartungsstellen, Lagersumme je Kombination gegen Faktor × Last |
| `zu_viele_kombinationen_sperren_den_ansatz` | dasselbe Gebäude mit abhebendem Lager, Sperre statt Auswahl |
| `dreiundsiebzig_kombinationen_direkt_und_ueberlagert` | 78 Fälle auf beiden Wegen, alle Ergebnisgrößen, falsche Faktoren werden erkannt |
| `versatzarm_direkt_und_ueberlagert` | Kräfte am Versatzarm auf beiden Wegen und von Hand |
| `abhebendes_lager_rechnet_direkt` | Lastschritte je Fall, Überlagerung wird abgewiesen, Haus mit solchem Lager bleibt gesperrt |
| `haus_mit_1096_faellen` | 20 Basisfälle, Handsummen für 1.076 Kombinationen, 40 davon zusätzlich direkt gelöst, K · u = f an drei Fällen |
| `bericht_nennt_das_verfahren` | 512 Fälle direkt, 513 überlagert, Wortlaut im Bericht |
| `aenderung_macht_den_ansatz_veraltet` | Querschnitt, Last und PLAN-Revision |
| `suchschritt_fuehrt_das_eigengewicht_nach` | Kopie für STR-18 |

## Grenzen

- **Zahl der Kombinationen:** Linear sind bis 4.096 Basisfälle und Kombinationen möglich. Mit abhebenden Lagern, Stabausfall oder Theorie II. Ordnung bleibt es bei 512. Ein Haus mit zwei Nutzungskategorien und solchem Verhalten bleibt also gesperrt.
- **Netzgröße bei vielen Fällen:** Die Grenze von 3,2 Millionen Ergebnissen gilt weiter. Bei 1.096 Fällen bleiben rund 2.900 Knoten und Elemente. Feiner vernetzte Häuser sind gesperrt. Aus den Datentypen geschätzt belegt der Rechenkern an dieser Grenze bis 0,4 GB, der vollständige Bericht zusätzlich gut 1 GB. Vor einer höheren Grenze muss der Bedarf gemessen und der Bericht sparsamer ausgegeben werden.
- **Auswertungen mit eigenen Grenzen:** Stationswerte je Stab (250.000), Schnittwerte im Bericht und in den Bauwerksschnitten (je 500.000) sowie Anschlusskräfte im Lastabtrag (1,8 Millionen) sind unverändert. Bei über 1.000 Fällen können sie früher greifen als bisher. Sie melden das und kürzen nicht.
- **Nutzlasten in bestehenden Entwürfen** sind nicht gekennzeichnet und führen weiter getrennt. Das kann mit Wind und Schnee zu geringe Lasten ergeben. Die Kennzeichnung steht je Lastfall in den Kombinationen. Eigene veränderliche Lasten ohne Kennzeichnung nennt der Lastansatz als Hinweis.
- **Nutzlasten in AT:** Das gemeinsame Führen folgt aus dem Text der EN 1991-1-1. Die österreichischen nationalen Festlegungen dazu sind nicht geprüft.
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

## Mehrere Nutzungskategorien

**Regel:** Wirken Wind, Schnee oder andere veränderliche Lasten mit, gelten alle Nutzlasten eines Lastfalls zusammen als eine Einwirkung.

| Fundstelle | Inhalt, sinngemäß |
| --- | --- |
| DIN EN 1991-1-1:2010-12, 3.3.1(2)P, [PDF-Seite 141](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=141) | Alle Nutzlasten des Lastfalls bilden mit anderen veränderlichen Lasten eine Einwirkung |
| DIN EN 1990/NA:2010-12, NDP zu A.1.2.2, [PDF-Seite 122](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=122) | Führend dürfen die Kategorien voll addiert werden, begleitend gilt je Kategorie ihr eigener Beiwert |

Beide Stellen sind am Text im amtlichen Anlagenband geprüft. Die dort abgedruckten nationalen Ergänzungen zu 3.3.1 ändern die Regel nicht. Neuere Ausgaben des Nationalen Anhangs sind nicht eingesehen.

**Vorher:** Eine Kategorie führte, die anderen wirkten mit ψ0. Bei Wohnen und Versammlung mit Schnee waren das 1,5 · Q₁ + 1,05 · Q₂. Das lag auf der unsicheren Seite.

**Jetzt:** Nutzlasten sind gekennzeichnet und führen gemeinsam, hier mit 1,5 · Q₁ + 1,5 · Q₂. Führt Wind oder Schnee, wirkt jede mit ihrem eigenen ψ0. Auch die Wartungslast zählt dazu, ihr ψ ist in DE null. Lastansatz, Einwirkungskatalog und neue Lastfälle aus dem Lastmanager setzen die Kennzeichnung selbst.

Bei linearer Rechnung geht nichts verloren, solange α nicht kleiner als ψ0 ist: Jede frühere Kombination liegt zwischen der neuen mit beiden Nutzlasten und der ohne die zweite. Der Lastansatz rechnet immer mit α = 1. Bestehende Entwürfe behalten Prüfsumme, Bestätigung und Ergebnis.

## Warum keine Kombination entfällt

**Regel:** Eine Kombination darf nur entfallen, wenn ihre Beiwerte in der konvexen Hülle der gebildeten Kombinationen derselben Art liegen. Dann liegt bei linearer Rechnung jede ihrer Schnittgrößen zwischen denen der gebildeten.

**Ergebnis für 6.10 (DE):** Keine erfüllt die Regel. Zu jeder Kombination gibt es ein Schnittgrößenbild, das nur bei ihr sein Maximum hat: Die führende Einwirkung wirkt stark ungünstig, die begleitenden wirken schwach ungünstig, die fehlenden günstig. Ohne diese Kombination würde das Maximum unterschätzt.

| Fall | Kombinationen | davon abgedeckt | mit Basisfällen |
| --- | --- | --- | --- |
| DE, 1 Nutzung, Schnee, 2 Wind | 73 | 0 | 78 |
| DE, 1 Nutzung, Schnee, 16 Wind | 437 | 0 | 456 |
| DE, 1 Nutzung, Schnee, 16 Wind, Wartung | 539 | 0 | 559, nur linear |
| DE, 2 Nutzungen getrennt, Schnee, 16 Wind | 1.076 | 0 | 1.096, nur linear |
| DE, 2 Nutzungen gemeinsam führend, Schnee, 16 Wind | 973 | nicht gesondert geprüft | 993, nur linear |
| AT mit 6.10a/b, 2 Nutzungen getrennt, Schnee, 16 Wind | 1.348 | 136 | 1.368, nur linear |

In AT wären nur Kombinationen nach 6.10a mit günstigem G entbehrlich. Sie liegen zwischen Kombinationen nach 6.10b. Das gilt nicht mehr bei abhebenden Lagern oder Theorie II. Ordnung und reicht dort ohnehin nicht bis 512. Deshalb wird auch in AT nichts weggelassen.

Über der Grenze zählt `norm` weiter und nennt in der Meldung die nötige Zahl. Der Test `keine_kombination_ist_abgedeckt` führt den Nachweis an der vollständigen Menge mit 73 Kombinationen. Die größeren Fälle hat ein getrenntes Skript mit denselben Regeln geprüft.

## Rechenverfahren für Kombinationen

| Tragwerk | Fälle | Verfahren |
| --- | --- | --- |
| linear | bis 512 | jeder Fall einzeln gelöst, wie bisher |
| linear | 513 bis 4.096 | Basisfälle gelöst, Kombinationen linear überlagert |
| abhebendes Lager oder Auflager, Stabausfall, Theorie II. Ordnung | bis 512 | jeder Fall einzeln in Lastschritten |
| abhebendes Lager oder Auflager, Stabausfall, Theorie II. Ordnung | über 512 | gesperrt |

Ergebnisansicht und Prüfbericht nennen das Verfahren, zum Beispiel „20 Basisfälle direkt gelöst, 1076 Kombinationen daraus linear überlagert“. In den Ergebnisdaten steht es unter `caseMethod`.

Die Umsetzung liegt in [`fem/ueberlagerung.rs`](../../Tragwerk/src/fem/ueberlagerung.rs):

- **Ein Kern:** Die Basisfälle löst der vorhandene Rechenkern. Danach werden nur vorzeichenbehaftete Größen addiert: Wege, Drehungen, Stabendkräfte, Schalengrößen, Lagerkräfte und Kräfte an Versatzarmen. Beträge, Hauptwerte und Umhüllende entstehen erst am fertigen Fall.
- **Gleichgewicht:** Für jede Kombination wird die Reaktion aus ihren überlagerten Lagerkräften neu gebildet und mit ihrer Last verglichen, Kräfte und Momente, Schranke 10⁻⁵ wie bisher. Der Vergleich von Eingabe, Netz und Ergebnis läuft weiter für alle Fälle.
- **Sperre:** Vor dem Lösen prüft der Kern, dass das Netz linear ist und jede Streckenlast einer Kombination aus ihren Basisfällen folgt. Sonst bricht er mit einer Meldung ab.

**Toleranz im Vergleich beider Wege:** 10⁻⁷ des größten Werts je Größe plus 10⁻⁹. Beide Wege unterscheiden sich nur durch Rundung, etwa 10⁻¹⁶ mal Konditionszahl. Der Löser verwirft Pivots unter 10⁻¹⁰, im ungünstigsten Fall bleiben also rund 10⁻⁶. Die gut gelagerten Prüfkörper müssen eine Größenordnung darunter liegen. Ob sie das tun, zeigt erst der Testlauf.

## Zusammenspiel

- **STR-11:** Freie Platten, Dachflächen und Kellerwände laufen über Kontur, Dicke und Rolle mit, ohne eigene Sonderfälle.
- **STR-18:** Nach einer Maßänderung ruft der Bemessungslauf `lastansatz::nachfuehren` auf. Der Aufruf ist auf `feature/str-bemessung` eingebaut und dort gegengelesen. Dieser Zweig ändert `bemessung/` nicht.
- **Knotenlasten:** Über 512 Fällen enthält `Netz::lasten` nur die Basisfälle. Lasten je Kombination liefert `Netz::knotenlasten`. Auf `feature/str-bemessung` (geprüft am Stand 80cce25) liest keine Stelle Kombinationslasten aus `lasten`.
- **Zusammenführung:** Der Umzugszweig `feature/str-11-umzug-struct` (c0df64e) ist ohne Konflikt übernommen. Die Typprüfung danach ist offen. Überlagerung und gemeinsam führende Nutzlasten liegen in je einem eigenen Commit.

## Weitere Dateien

- `Roadmap.md` führt STR-04 als „In Prüfung“ und verweist auf diesen Bericht.
- `Cargo.toml`, `Cargo.lock` und `LIZENZEN` sind unverändert.
