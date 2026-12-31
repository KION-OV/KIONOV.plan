# STR-14 · Gemeinsamer Gebäudelauf in PLAN

**Synthetische Softwareprüfung. Kein Netzpaar erfüllt alle Ziele. Keine Bemessung oder Freigabe.**

## Wohnhaus mit Anbau

In „Tragwerk · Probelauf“ die Prüfannahmen einsetzen. Unter „Bilanz und 3D“ die vier Schalen prüfen. Die Bodenplatte bringt 24 × 8 = 192 kN in G und 48 kN in Q ein. Das Flachdach hat eine eigene Auflast. Die Satteldachhälften übertragen ihr Eigengewicht über sechs starre Arme. Die Auflast liegt auf der oberen Geschossplatte. Gesamtlast G 6.671,207 kN, zwölf Fälle. Im Mischversuch ergänzt ein Unterzug 22,5 kN in G und 12 kN in Q. Am Anfangsgelenk verschwinden beide Biegemomente.

| Durchgehend verfeinert | Über Ziel / Feldvergleiche | αcr in G | Ähnlichkeit der Eigenformen (MAC) |
|---|---:|---:|---|
| 158 → 592 | 133.295 / 134.112 | 118,16 → 764,17 | Wand → Dach. Dritte zu erster 0,985 |
| 592 → 2.222 | 529.826 / 536.448 | 764,17 → 556,88 | Erste zu erster 0,997 |
| 2.222 → 3.418 | 3.624.633 / 3.821.268 | 556,88 → 469,11 | Erste zu zweiter 0,9996 an nur 158 gemeinsamen Knoten |

Teilungen 8, 7 und 6 unterschreiten 12 mm Knotenabstand. Teilung 5 erzeugt mehr Schnittzellen durch versetzte Raster. Der MAC nutzt globale Translationen und erlaubt hier keine eindeutige Modenzuordnung. Die 85 Nahtlängen, sechs Arme und 2.240.000 kN/m Gesamtbettung bleiben gleich. Die Last- und Reaktionssummen ändern sich um weniger als 0,00001 kN bzw. kNm.

**Weitere Halbierungen mit 3 m Zielweite** erhöhen den kleinsten Winkel von 1,09° auf 4,19°. Bei 261 → 1.006 → 3.882 → 15.178 Knoten bleiben zuletzt 3.725.558 von 3.902.976 Werten über 1 % des größeren Betrags plus 0,001 mm bzw. 0,01 in der jeweiligen Schnittgrößeneinheit. Davon entfallen 8.395 auf Einleitungen, 815.154 auf Ränder und Nähte sowie 2.902.009 auf das übrige Feld. Auch an identischen Knoten verfehlen 43.728 von 46.584 vertikalen Wegen das Ziel.

In G sinkt der flächengewichtete quadratische Mittelwert der Wegdifferenz in Z an der Bodenplatte von 0,123 auf 0,042 mm und an der Dachhälfte „first-plus“ von 0,903 auf 0,376 mm. Dort bleiben bei Qx 20,26 kN/m Differenz. Innere Rotationen ergeben bis 3.882 Knoten einschließlich Schubausgleich zuletzt 1.136.590 Überschreitungen und 13 unentschiedene Prüfungen. Die zusätzlichen Reihen betreffen die Statik ohne Eigenwertlauf.

## Gegenrechnung am zweiten Gebäude

Dachplatte 24 × 6,5 = 156 kN, Unterzüge 12 × 3,75 = 45 kN. Die Stützenköpfe tragen 201 kN, die Füße mit 4 × 2,75 × 0,09 × 25 zusätzlich insgesamt 225,75 kN. Mit Bodenplatte folgen 405,75 kN Auflagerkraft. Die isolierte Plattenlast und der Querkraftsprung je mittlerem Verbinder stimmen bei Teilung 4 mit −23,99456 kN überein, Knotenrest unter 10⁻⁶ kN. Bei Teilung 1 sind es −1,31797 kN. Der lokale Betrag bleibt netzabhängig. Eine unabhängige FEM-Gegenrechnung des ganzen Hauses fehlt.

36 PLAN-Prüfungen einschließlich STR-13, Projektablage, Dachänderung und Rücknahme sowie acht Kernprüfungen bestanden. Separat reproduziert `Tragwerk/tests/plan_netz.rs` den historischen Stand 141 → 535 → 1.672 mit 119.706 und 410.616 Überschreitungen und einem unentschiedenen Vergleich.
