# ENE-01 und KUE-01 · Thermische Zonen

**Stand 29. Dezember 2026: Programm und Tests sind geschrieben. Die Tests sind noch nicht gelaufen, die Prüfbilder noch nicht aufgenommen. Beides folgt im gemeinsamen Testlauf.**

PLAN fasst Räume zu thermischen Zonen zusammen. Es gibt genau ein Zonenmodell für Energie, Heizung und Kühlung. Was die Kühlung betrifft, steht zusätzlich in [KUE-01](../KUE-01/Zonen-fuer-die-Kuehlung.md).

## Bedienung

„Thermische Zonen“ öffnet sich über die Befehlssuche oder mit Rechtsklick in einen Raum.

- **Vorschlag:** Solange keine Zone gespeichert ist, zeigt PLAN einen Vorschlag aus Räumen, Nutzung und Sollwerten. Er ändert nichts am Projekt. „Vorschlag übernehmen“ speichert ihn als einen Schritt.
- **Ändern:** Zonen anlegen, umbenennen, auflösen und Räume ankreuzen. Jeder Raum gehört höchstens zu einer Zone. Jede Änderung ist ein Schritt mit Strg+Z.
- **Farben:** Grundriss und 3D zeigen die Zonen, solange das Fenster offen ist, auf Wunsch auch danach. Jeder Raum im Grundriss trägt zusätzlich die Kennung seiner Zone. Unbeheizte Zonen sind grau.
- **Offene Punkte:** Lücken in der Hülle, Räume ohne Zone und fehlende Räume stehen mit „Zeigen“ in einer Liste. Der Knopf führt zur Wand oder zum Raum.
- **KI-Agent:** Der Fachauftrag „Thermische Zonen“ sendet dieselben Aufträge wie das Fenster und zeigt vorher die Änderungen.

## Woher die Angaben kommen

| Angabe | Quelle |
|---|---|
| Räume, Namen, Nutzung | Raumbuch |
| Flächen, Volumen, Nachbarn, Aufbauten | Raumhülle, wie in Heizlast und Überschlag |
| Heizsollwert je Raum | Heizlast (HEI-01), sonst Raumart nach LIVE-03 als Annahme |
| Zuluft, Abluft, Überströmung | Luftmengen (LUE-03) |
| Außenluft aus dem Luftwechsel | Heizlast |
| Geländehöhe | Gelände, wie bei der Kellerabdichtung |
| Zuordnung, Konditionierung, Kühlsollwert, innere Lasten | Zonenmodell |

„Unbeheizt“ steht auch in Heizlast und Analyse. Ein Zonenauftrag schreibt alle drei Stellen gemeinsam. Ändert jemand die Angabe in Heizlast oder Analyse, gilt die geänderte Stelle: Wechseln alle Räume einer Zone, wechselt die Zone. Sonst verlässt der Raum die Zone und erscheint als Raum ohne Zone.

## Grenzflächen

| Lage | Grenzart |
|---|---|
| Außenwand, Dach, Fenster und Tür ohne Raum dahinter | Außenluft |
| Boden im Erdgeschoss oder tiefer ohne Raum darunter | Erdreich |
| Außenwand unter dem Gelände | Erdreich, darüber Außenluft |
| Kellerwand ohne Geländehöhen | Erdreich als ausgewiesene Annahme |
| Decke unter einem Dachraum ohne eigenen Raum | Unbeheizter Raum |
| Raum einer unbeheizten Zone | Unbeheizter Raum |
| Raum einer beheizten Zone, beheiztes Nachbarhaus | Nachbarzone |
| Raum ohne Zone | offen, bis der Raum eine Zone hat |

Flächen zwischen zwei Räumen derselben Zone sind keine Grenze. Eine gemeinsame Fläche steht in beiden Zonen mit derselben Kennung. Im Gebäude zählt sie einmal, zwischen beheizt und unbeheizt als Grenze zum unbeheizten Raum. Weichen die Flächen beider Seiten voneinander ab, nennt PLAN das als offenen Punkt.

Alle Summen laufen über den gemeinsamen Rechenstand (RECH-01). Dort ist jede Fläche, jede innere Last und jede Luftmenge genau eine Eingabe. Eine doppelte Eingabe in einer Summe weist er zurück.

## Handrechnung

Die [Handrechnung](Handrechnung.py) entstand vor dem Programm und schreibt das [Prüfblatt](Pruefblatt.csv). Die Tests lesen die Sollwerte von dort.

**Referenzwohnhaus, Neubau mit Keller.** Der Keller ist eine unbeheizte Zone, alles andere eine beheizte.

| Fläche in m² | Beheizte Zone | Keller | Gebäude |
|---|---:|---:|---:|
| Außenluft | 220,58 | – | 220,58 |
| Erdreich | 13,58 | 183,56 | 197,14 |
| Unbeheizter Raum | 167,90 | – | 167,90 |
| Nachbarzone | – | 75,23 | – |
| Bodenfläche | 164,04 | 79,82 | |
| Volumen in m³ | 450,72 | 217,91 | |

Die Kellerdecke mit 75,23 m² steht in beiden Zonen und im Gebäude einmal. Von den 183,56 m² Erdreich am Keller sind 103,74 m² Kellerwand angenommen, weil das Beispiel kein Gelände hat. Mit Gelände 1,00 m unter dem Fußboden im Erdgeschoss liegen 78,28 m² Kellerwand am Erdreich und 25,46 m² an der Außenluft.

**Zwei Räume mit gemeinsamer Wand und Tür.** Je Raum 17,625 m², Übergang 12,50 m².

| Größe | Raum A | Raum B | Gebäude |
|---|---:|---:|---:|
| Außenluft mit Dach | 50,125 m² | 50,125 m² | 100,25 m² |
| Übergang | 12,50 m² | 12,50 m² | 12,50 m² |
| Innere Last | 120 W | 80 W | 200 W |

Liegen beide Räume in einer Zone, bleibt die innere Last bei 200 W. Der Übergang entfällt als Grenze.

## Heizlast und Kennzahlen

Ohne gespeicherte Zonen ändert sich nichts. Der Vorschlag liest nur. Liegt ein Raum in einer beheizten Zone, gilt er im Überschlag nicht mehr allein wegen seines Namens als unbeheizt. Die Tests vergleichen Heizlast und Kennzahlen des Referenzwohnhauses vor und nach dem Ansehen sowie vor und nach der Übernahme des Vorschlags.

Die Auswertung läuft mit einem eigenen Rechendienst (LIVE-01) im Hintergrund und nur, solange Zonen zu sehen sind. Beim Zeichnen bleibt das letzte Ergebnis stehen, bis das neue fertig ist.

## Übergabe an einen Energiekern

„Übergabe kopieren“ legt die Zonen als JSON in die Zwischenablage, Schema `kionov.plan-zonen/1`. Enthalten sind Zonen, Räume, Grenzen, Luftwege, offene Punkte, eine Prüfsumme und der Rechenstand mit Eingaben, Quellen und Zwischenwerten. Jeder Wert nennt seine Quelle. Fehlendes ist `null` und nie 0. Ein nicht übernommener Vorschlag trägt `bestaetigt: false`.

| Übergabe | ENERGY | BUILDINGPHYSICS |
|---|---|---|
| Raum mit Fläche, Höhe, Zone | Raum | Zone der Studie, dort je Raum |
| Heizsollwert, Kühlsollwert | `soll`, `kuehlen` | `heat`, `cool` |
| Grenze an Außenluft | Ziel „Außenluft“ | Außenfläche |
| Grenze an Erdreich | Ziel „Erdreich“ | Randbedingung der Fläche |
| Grenze an unbeheiztem Raum | Ziel „Unbeheizt“, Puffer dort eingeben | unbeheizte Zone |
| Grenze an Nachbarzone | Kennung des Raums dahinter | Nachbarraum |
| Innere Last in W | Gewinne, dort als Verlauf | `watt_per_m2` nach Division durch die Raumfläche |

Die Tabelle beschreibt den Stand beider Module. Ein Einlesen dieser Übergabe gibt es dort noch nicht.

## Grenzen

- Kein Energiebedarf, keine Kühllast, kein Nachweis. Gerechnet werden nur Summen.
- Eine unbeheizte Zone bekommt keine Temperatur. Ihr Puffer gehört in den Energiekern.
- Offene Treppen zwischen zwei Zonen stehen als Hinweis da. Dort liegt kein Bauteil, und einen Luftaustausch setzt PLAN nicht an.
- Eine Wand teilt sich am Gelände nur für den geschlossenen Teil. Kellerfenster zählen immer zur Außenluft.
- Die Räume des Referenzwohnhauses haben keine Namen. Der Vorschlag führt den Keller deshalb als beheizt, bis er benannt oder umgestellt ist.
- Eine Zone gilt für ganze Räume. Teile eines Raums lassen sich nicht zuordnen.
- Der IFC-Export schreibt thermische Zonen nicht und nennt das in seiner Übersicht.
- Eine eigene Schaltfläche in der Werkzeugleiste gibt es nicht.

## Prüfstand

| Prüfung | Stand |
|---|---|
| Handrechnung | gerechnet am 29. Dezember 2026, vor dem Programm |
| Programm und Tests übersetzen | siehe Commit des Pakets |
| [Prüffälle](../../src/zonen/tests.rs), [Bedientest](../../src/zonen/bedientest.rs) | geschrieben, nicht ausgeführt |
| Prüfbilder „Zonen-…“ in der Fensterprobe | vorbereitet, nicht aufgenommen |
| Fachliche Gegenprobe durch eine zweite Person | offen |
| Rechenzeit an großen Gebäuden | nicht gemessen |
