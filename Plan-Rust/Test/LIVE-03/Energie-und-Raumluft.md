# LIVE-03 · Wärmeverluste und Raumluft beim Zeichnen

**Stand 29. Dezember 2026: Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Rechenzeiten sind noch nicht gemessen.**

Sobald Wände einen Raum bilden, zeigt die Kennzahlenleiste den Wärmeverlust, die Heizlast je Raum und die Luftmengen. Fehlende Angaben ergänzt ein Überschlag mit Startannahmen. Jede Annahme steht mit Quelle unter „Damit wurde gerechnet“. Eine Angabe im Projekt geht immer vor. Ins Projekt wird nichts geschrieben.

## Was rechnet

| Ergebnis | Rechenkern |
|---|---|
| Wärmeverlust der Hülle, Lüftungsverlust, Heizlast je Raum | Heizlast (HEI-01) |
| Zu- und Abluft | Luftmengen (LUE-03) |
| Flächen, Nachbarräume, U-Werte | Raumhülle der Analyse und Bauteilbibliothek |

- **Ohne Außentemperatur** erscheinen Verluste nur je Grad Temperaturunterschied (W/K). Die fehlende Angabe steht unter „Das fehlt noch“.
- **Schwächstes Bauteil:** Genannt werden das Bauteil mit dem größten Verlust und die schwächste Stelle je Quadratmeter. Eine Himmelsrichtung erscheint nur mit belegtem Nordwinkel.
- **Rat zur Dämmung:** Gerechnet sind 4 cm mehr Dämmung an Außenwänden, Dach und Boden bei gleicher Geometrie.
- **Wirkung eines Schritts:** Geänderte Flächen und geänderte Aufbauten stehen getrennt. Ein größeres Fenster zählt ganz zur Fläche, obwohl sein U-Wert mit dem Rahmenanteil leicht sinkt.
- **Unveränderte Räume** kommen aus dem Rechenstand. Energie und Raumluft teilen sich ein Ergebnis.

## Offene Stellen der Raumhülle

Freie Wandenden, abweichende Wandhöhen und Wandstücke ohne geschlossenen Raum kommen beim Zeichnen ständig vor. Der Überschlag rechnet darüber hinweg und nennt sie. Steht eine Wand frei im Raum, ist die lichte Fläche nicht eindeutig. Dann zählt die Fläche bis zu den Wandachsen, im Abnahmefall 22,85 statt 20,00 m². Der Überschlag nennt auch das. Die Toleranz gilt außerdem für gebogene, geneigte oder an das Dach angepasste Wände. Die Fenster „Heizlast“ und „Analyse“ bleiben streng und lassen solche Räume offen. Räume mit Luftraum oder Teilgeschoss bleiben auch im Überschlag offen.

## Startannahmen

| Annahme | Wert | Herkunft |
|---|---|---|
| Raumtemperatur | 20 °C, Bad 24 °C, Treppenhaus außerhalb von Wohnungen 15 °C | Vortrag Oschatz 2021 zu DIN/TS 12831-1:2020 |
| Küche, Hauswirtschaftsraum, unbekannte Nutzung | 20 °C | ohne eigenen Beleg |
| Mindestluftwechsel | 0,5 je Stunde im Raum, 0,25 für das Gebäude | derselbe Vortrag |
| Wärmekapazität der Luft | 0,34 Wh/(m³·K) | SBZ Monteur |
| Abminderung | 0,8 Decke zum kalten Dachraum, 0,5 unbeheizte Räume, 0,6 Boden und Untergeschosswand | EnEV, Anhang 1, Tabelle 3 |
| Schichten und Wärmeleitfähigkeiten | Wandtyp und Dachtyp des Projekts, sonst Beispielbibliothek | synthetische Beispielwerte, ohne Beleg |
| Abluft | 45 m³/h je Küche und Bad, 25 m³/h je WC und Hauswirtschaftsraum | verbreitete Werte zu DIN 1946-6, nicht an der Norm geprüft. Andere Quellen nennen 40 und 20 m³/h |
| Zuluft | gleich groß wie die Abluft, nach Fläche auf Wohn- und Schlafräume verteilt | ohne Beleg |
| Beheiztes Nachbarhaus | gleich warm, also 20 °C hinter der Haustrennwand | ohne Beleg, nur für den Überschlag |
| Keller, Garage, Technik, Lager | unbeheizt | ohne Beleg |
| Wärmebrücken | 0,10 W/(m²K) auf die Hüllfläche, bis alle Anschlüsse belegt sind | EnEV, Anlage 1 Nr. 2.5, siehe [ENE-03](../ENE-03/Waermebruecken.md) |

Keine der genannten Normen lag im Original vor. Vor einer Freigabe sind die Werte dort zu prüfen.

## Abnahmefall

Zwei Räume mit je 5,00 × 4,00 m, 2,50 m Höhe, Außenwänden, Fenster, Dach und Boden. Die [Handrechnung](Handrechnung.py) entstand vor dem ersten Programmwert und schreibt das [Prüfblatt](Pruefblatt.csv).

| Größe bei −12 °C | Soll |
|---|---|
| Hülle und Lüftung des Gebäudes | 1125,0 W |
| Wärmeverlust mit pauschalen Wärmebrücken (ENE-03) | 1618,5 W |
| Heizlast des Raums mit Fenster | 716,6 W |
| Heizlast des Raums ohne Fenster | 680,4 W |
| Fenster 1,00 m breiter | +20,9 W |
| Danach 4 cm mehr Wanddämmung | −80,9 W |

Die dickeren Wände verkleinern zusätzlich die Räume. Das senkt den Verlust über Dach und Boden um 4,9 W und erscheint bei den Flächen.

Die [Prüffälle](../../src/mitrechnung/energie/tests.rs) decken außerdem ab: fehlende Außentemperatur, Vorrang der Projektangaben, Bad neben Wohnraum, offenes Wandende, Rücknahme, Speichern und Laden, Abbruch und alle Referenzgebäude. Eine eigene Fachoperation gibt es nicht, weil der Überschlag nichts ändert.

## Rechenzeit

`--mitrechnung-test` misst zusätzlich alle Referenzgebäude und schreibt `Messung.json` in diesen Ordner. Das Ziel sind höchstens 2 s für ein neues Projekt und für einen Schritt.

## Grenzen

- Heizwärmebedarf und Überhitzung rechnet PLAN nicht. Beides steht als offen in der Leiste.
- In der Heizlast je Raum fehlen Wärmebrücken, Aufheizen und innere Gewinne wie in HEI-01. Der Wärmeverlust des Gebäudes enthält Wärmebrücken nach [ENE-03](../ENE-03/Waermebruecken.md).
- Glasdach, Lichtband, Giebel und Shedverglasung bleiben ohne belegten U-Wert offen. Der Raum darunter fehlt dann in der Summe.
- Die Raumart folgt Stichwörtern in Name und Nutzung.
- Für Büros und Gasträume fehlen Luftmengen, weil die Personenzahl fehlt.
- Zu- und Abluft gleichen sich im ganzen Gebäude aus, nicht je Wohnung. Überströmung ergänzt der Überschlag nicht.
- Ein gedämmtes Dach über dem Raum zählt mit seiner waagerechten Fläche, solange es in der Analyse nicht als Hülle gewählt ist.
