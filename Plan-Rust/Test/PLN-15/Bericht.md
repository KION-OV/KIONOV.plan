# PLN-15 · Rohbaupläne mit Fundament, Schalung und Durchbrüchen

**Stand 29. Dezember 2026:** Umgesetzt. Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Blätter der Referenzgebäude sind als PDF ausgegeben und durchgesehen, die Prüfbilder der Fenster noch nicht aufgenommen. Eine Beurteilung durch Bauleitung oder Polier steht aus.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem ersten Programmlauf fest.

## Was neu ist

Drei Blattarten im Planbuch, alle in 1:50 oder 1:100.

| Blatt | Umfang | Inhalt |
|---|---|---|
| Fundamentplan (FU) | einmal je Gebäude | Streifen- und Einzelfundamente mit Stufen, Bodenplatte, Wände darüber, Aussparungen der Bodenplatte, Grundleitungen und Drainage mit Sohle. Tabellen mit Breite, Länge, Höhe, Ober- und Unterkante, absoluter Höhe und Beton |
| Schalplan (SP) | je Decke, auch Dachplatte | Deckenrand, Dicke, Ober- und Unterkante roh, Unterzüge, Stützen und tragende Wände darunter, Öffnungen, Absätze und Felder mit eigener Höhe, Betonangabe mit Quelle. Tabelle mit Beton und Schalfläche |
| Aussparungsplan (AP) | je Geschoss mit Aussparungen | Durchbrüche in Wänden, Unterzügen und der Decke darüber, im untersten Geschoss auch in der Bodenplatte. Dazu die Liste |

Die Liste nennt je Aussparung Nummer, Bauteil, Lage ab Rohbaukante, Breite, Höhe, Tiefe, Unterkante über Rohdecke und über ±0,00, Gewerk, Leitung und den Stand der Zustimmung.

**Ein Datenmodell.** Durchbrüche und Zustimmungen kommen aus [KOD-06](../KOD-06/Durchbrueche.md), Rohrdurchführungen aus dem Keller. Gespeichert wird nichts Neues. Eine einzige Funktion rechnet Lage und Größe, alle Blätter und die Liste lesen sie. Auch der Ausführungsgrundriss zeichnet die Durchbrüche damit.

**Rohbaukanten** kommen aus dem gemeinsamen Wandmodell von PLN-13. Maßgebend ist die Tragschicht, Putz und Dämmung zählen nicht.

**Stand der Zustimmung.** Eine Aussparung ist erst dann durchgezogen gezeichnet, wenn das Tragwerk zugestimmt hat und die Öffnung im Modell ist. Vorher ist sie gestrichelt, trägt ihren Stand und steht unter den offenen Punkten. Eine abgelehnte Anfrage wird nur genannt.

## Bedienung

Die Blätter entstehen mit dem Ausführungssatz aus PLN-18 oder einzeln als Ausführungsblatt. Oberfläche und KI-Agent verwenden denselben Auftrag. Er ist ein Schritt im Verlauf.

Vor der Ausgabe meldet die Prüfung aus PLN-18 jede Kante von Fundamenten, tragenden Wänden, Unterzügen, Stützen, Öffnungen und Durchbrüchen, die in keiner Maßkette steht. Fenster, Türen und Wandaufbauten verlangt sie auf einem Rohbauplan nicht.

## Rechenregeln

- **Betonkante:** Im Modell endet eine Platte an der Wandachse, der Beton bis zur Außenseite des Wandkerns gehört dort zur Wand. Schalplan, Fundamentplan und Aussparungsplan zeichnen beides zusammen bis zur wirklichen Betonkante.
- **Plattenüberstand:** Ragt die Decke bis 1 cm über die Wand darunter, steht das als Hinweis „Deckenrand 0,5 cm vor der Wand“ im Schalplan. Die Maßkette misst dann von Wandkante zu Wandkante. Ein größerer Überstand steht in der Kette.
- **Beton und Nettofläche** entsprechen der Platte der Mengenliste samt ihrer Zeile „Plattenrand“ oder „Dachrand“. Weicht die gezeichnete Fläche davon ab, nennt das Blatt beide Werte.
- **Schalfläche** ist die Untersicht ohne Auflager, dazu Deckenrand und Ränder der Öffnungen. Als Auflager zählen belegte tragende Wände, Unterzüge und Stützen, die bis an die Decke reichen. Die Mengenliste führt noch keine Schalfläche.
- **Eine Wand mit ungeklärter Tragfunktion** ist kein Auflager. Das Blatt zeichnet sie gestrichelt und nennt sie.
- **Unterzüge** stehen mit Beton und Schalung von Seiten und Boden getrennt von der Decke.
- **Wände ohne bestätigten Aufbau** gelten in ganzer Dicke als Rohbau. Auch das steht auf dem Blatt.

## Abnahme

| Kriterium | Test | Stand |
|---|---|---|
| Ein Durchbruch hat in Modell, Schalplan, Aussparungsplan und Liste dieselbe Lage und Größe | `ein_durchbruch_ist_auf_allen_blaettern_derselbe` | bestanden |
| Beton, Fläche und Rand der Decke gleichen der Mengenliste | `schalplan_und_mengenliste_nennen_dieselbe_menge` | bestanden |
| Schalfläche 43,4936 m² nach Handrechnung | `decke_hat_hoehen_beton_und_schalflaeche_der_handrechnung` | bestanden |
| Fundamente mit Stufe, Unterkanten und 11,955 m³ Beton | `fundamente_folgen_der_handrechnung` | bestanden |
| Jede Fundamentkante steht in einer Maßkette | `jedes_fundament_ist_in_beiden_richtungen_bemasst` | bestanden |
| Auflager, Öffnungen und Durchbrüche stehen in einer Maßkette | `auflager_und_aussparungen_sind_bemasst` | bestanden |
| Fehlende Angaben stehen als offen auf dem Blatt | `offene_angaben_werden_genannt`, `angefragter_durchbruch_bleibt_offen` | bestanden |

Dass Ausführungsgrundriss und Aussparungsplan jeden Durchbruch gleich zeigen, prüft `aussparungen_stehen_wie_im_aussparungsplan` in `src/ausfuehrung/grundriss/tests.rs`.

Testfilter: `ausfuehrung::rohbauplan`, `fensterprobe::rohbaubild`. Prüfbilder: `Rohbau-Fundamentplan`, `Rohbau-Schalplan`, `Rohbau-Schalplan-Dachplatte`, `Rohbau-Aussparungsplan`, `Rohbau-Aussparungsplan-angefragt`.

## Reichen die Blätter zum Bauen?

Für Einmessen, Schalen und Aussparen stehen alle Maße auf dem Blatt, die das Modell kennt. Nicht belegt und deshalb offen sind:

- **Beton:** Festigkeitsklasse nur, wenn sie im Tragwerk mit Quelle übernommen ist. Expositionsklasse, Betondeckung und Sichtbeton kennt das Modell nicht.
- **Erdung:** Fundamenterder und Anschlussfahnen gibt es im Modell nicht.
- **Schlitze** gibt es im Modell nicht. Der Aussparungsplan weist darauf hin.
- **Frostschürze:** Es gibt kein eigenes Bauteil. Ein Streifenfundament zählt, wenn sein Name „Frost“ enthält.
- **Sauberkeitsschicht und Bodenpressung** sind nicht belegt.

Ob Beschriftung und Maßketten auf dem Papier frei stehen, zählt `…_ist_lesbar` in [`beschriftungstest.rs`](../../src/planbuch/beschriftungstest.rs) auf allen gedruckten Blättern.

## Grenzen

- Gebogene, geneigte und abgestufte Wände zählen nicht als Auflager und stehen nicht in den Maßketten. Das Blatt nennt sie.
- Der Schalplan zeigt keine Holzbalkendecken und keine Schalung von Wänden, Stützen und Treppen.
- Absätze und Felder mit eigener Höhe sind gezeichnet und bemaßt. Ihre Mengen stehen nicht in der Tabelle.
- Durchbrüche in Decken liegen parallel zu X und Y. Bei einem gedrehten Haus folgt die Maßkette der längsten Deckenkante, die Liste nennt X und Y.
- Durchbrüche sind rechteckig. Runde Kernbohrungen gibt es nur als Rohrdurchführung im Keller.
- Ein Durchbruch im Unterzug mindert dessen Beton in der Tabelle nicht.
- Leitungen außerhalb des Hauses stehen in den Außenanlagen, nicht im Fundamentplan.
- Eine Rohrdurchführung im Keller hat nur ein Rohrmaß. Größe der Aussparung, Gewerk und Zustimmung sind offen.
- Hinweise und Tabellen sind deutsch. Blatttitel gibt es in vier Sprachen, Kürzel folgen der Projektwahl aus PLN-13.

## Bewehrungspläne

Die vorhandenen Bewehrungspläne lassen sich als Blätter einbinden, das braucht aber ein eigenes Paket unter PLN-06.

- **Vorhanden:** Das Bewehrungsmodul im Tragwerk zeichnet A3-Blätter als SVG und kennt jeden Stab mit Position, Durchmesser, Biegeform, Länge und Gewicht. Die Stabachsen liegen in Modellmetern vor.
- **Weg:** Eine Blattart liest den Fachstand im Projekt und zeichnet die Stabachsen neu mit den gemeinsamen Regeln. Schalkanten kommen aus denselben Funktionen wie hier. Das fertige SVG einzubetten wäre schneller. Text, Maße und Prüfung vor der Ausgabe blieben dann aber außen vor.
- **Zu klären:** Der Bewehrungsstand gehört zu einer Fassung des Tragwerks. Ein Blatt muss zeigen, ob er noch zum Modell passt, und darf ohne Bestätigung nicht als freigegeben erscheinen.
- **Aufwand:** Erst Decken und Streifenfundamente in Grundriss und Schnitt, danach Stützen und Unterzüge, zuletzt Biegeliste und Mattenliste.
