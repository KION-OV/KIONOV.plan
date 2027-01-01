# STR-14 · Gemeinsamer Gebäudelauf in PLAN

**Synthetische Softwareprüfung. Kein Netzpaar erfüllt alle Ziele. Keine Bemessung oder Freigabe.**

## PLAN-Befehl „Referenzwohnhaus“ (BIM-20)

Über „Tragwerk · Probelauf“ die Prüfannahmen einsetzen. SF 01–04 stützen die Kellerplatte, SF 05–07 die Anbauplatte. Gebettete Rechteckstäbe mit 20 MN/m³, starrer Verbund auf der überdeckten Achse, elastische Überstände. Keine Bettung der beiden Platten. Das Pultdach kragt in der Probe vom östlichen Wandkopf aus. Zielweite 1,5 m vor der Teilung wegen des schmalen Stegs am Treppenloch.

| Knoten | Arme im Haus | Last G / Bodenreaktion in kN | Sohldruck in G in kPa |
|---:|---:|---:|---:|
| 725 | 54 | −7.967,276 / +7.967,276 | 138,16 bis 355,63 |
| 2.744 | 96 | −7.967,276 / +7.967,276 | 136,52 bis 355,78 |

49,64 × 0,65 = 32,266 m² Sohle. Eigengewicht 32,266 × 0,50 × 25 = 403,325 kN. Je Streifen gilt in G und Q die Bilanz aus Anschlusskraft, Bodenreaktion und Eigengewicht. Alle zwölf Lastfälle behalten ihre Kräfte und Momente bis 10⁻⁵ kN bzw. kNm. Fehlender Ansatz und doppelte Bettung sperren. Nach Ablegen und Laden macht 1 cm geänderte Höhe das Ergebnis ungültig. Lineare Federn können Zug übertragen. Abheben, Bodenwiderstand und Querbiegung sind ungeprüft.

## Wohnhaus aus der STRUCT-Prüfdatei

„Tragwerk · Probelauf“ mit synthetischen Prüfannahmen, „Bilanz und 3D“. Die vier freien Schalen sind enthalten. Die Bodenplatte bringt 24 × 8 = 192 kN in G und 48 kN in Q ein. Auflast auf Flachdach und oberer Geschossplatte, Eigengewicht der beiden Dachhälften über sechs starre Arme. G gesamt 6.671,207 kN, zwölf Fälle. Der zusätzliche Unterzug im Mischversuch bringt 22,5 kN in G und 12 kN in Q ein.

| Durchgehend verfeinert | Über Ziel / Feldvergleiche | αcr in G | Ähnlichkeit der Eigenformen (MAC) |
|---|---:|---:|---|
| 158 → 592 | 133.295 / 134.112 | 118,16 → 764,17 | Wand → Dach. Dritte zu erster 0,985 |
| 592 → 2.222 | 529.826 / 536.448 | 764,17 → 556,88 | Erste zu erster 0,997 |
| 2.222 → 3.418 | 3.624.633 / 3.821.268 | 556,88 → 469,11 | Erste zu zweiter 0,9996 an nur 158 gemeinsamen Knoten |

Teilungen 8, 7 und 6 unterschreiten 12 mm Knotenabstand. Bei Teilung 5 erzeugen versetzte Raster zusätzliche Schnittzellen. Der MAC nutzt globale Translationen und erlaubt hier keine eindeutige Modenzuordnung. Lasten und Reaktionen bleiben bis 10⁻⁵ kN bzw. kNm gleich.

**Netz und Anschluss getrennt prüfen.** Ziel je Ort und Komponente ist 1 % des größeren Betrags plus 0,001 mm bzw. 0,01 in der jeweiligen Schnittgrößeneinheit. Bei 3 m Zielweite und 261 → 1.006 → 3.882 → 15.178 Knoten überschreiten zuletzt 43.728 von 46.584 gemeinsamen uz und 3.725.558 von 3.902.976 Feldwerten die Grenzen. Die Biegeenergie in G steigt von 0,640 auf 3,837 kNm, die Schubenergie sinkt von 0,490 auf 0,180 kNm. Arbeitsrest unter 10⁻⁸ kNm. Allein eine integrierte Bettung senkt die Zahl der Wegabweichungen bei 3.882 Knoten nicht.

Mit 16 m durchgehend starrem Traufanschluss und integrierter Bettung sinkt die letzte RMS-Differenz auf „first-plus“ in G bei uz von 0,376 auf 0,136 mm, bei Qx von 20,26 auf 6,66 kN/m. Bei 15.306 Knoten bleiben 3.703.593 von 3.936.768 Feldwerten über Ziel, eine Prüfung ist offen. Die dünn besetzte Zerlegung liefert bei unveränderter Speichergrenze αcr 517,55 → 462,23 → 426,07 → 412,58, MAC über 0,999.

Bei 1,5 m Zielweite mit inneren Rotationen und Linienverbund folgen 628 → 2.442 → 9.562 Knoten. Zuletzt 13.737 von 29.304 gemeinsamen uz sowie 2.534.047 von 2.905.344 Feldwerten über Ziel, 33 Prüfungen offen. RMS-Differenz am selben Dach 0,064 mm und 2,96 kN/m. αcr 448,08 → 420,97 → 410,53, letzte Änderung 2,48 % bei MAC 0,99999. Die erste Form hat ihr Maximum weiterhin bei (6,00 / −0,30 / 9,625) m. Geänderte Anschlüsse sind eigene Modellvarianten. Weder Singularitäten noch ein Modenwechsel erklären alle Feldabweichungen.

## Gegenrechnung am zweiten Gebäude

Dachplatte 24 × 6,5 = 156 kN, Unterzüge 12 × 3,75 = 45 kN. Die Stützenköpfe tragen 201 kN, die Füße mit 4 × 2,75 × 0,09 × 25 zusätzlich insgesamt 225,75 kN. Mit Bodenplatte folgen 405,75 kN Auflagerkraft. Die isolierte Plattenlast und der Querkraftsprung je mittlerem Verbinder stimmen bei Teilung 4 mit −23,99456 kN überein, Knotenrest unter 10⁻⁶ kN. Bei Teilung 1 sind es −1,31797 kN. Der lokale Betrag bleibt netzabhängig. Eine unabhängige FEM-Gegenrechnung des ganzen Hauses fehlt.

Bei durchgehendem Verbund tragen zehn Anschlüsse 156 kN. Die Stützen- und Lagersummen bleiben gleich. Gegenproben im Kern umfassen die 4-mm-Sinusplatte mit 1,232 % Wegfehler bei Teilung 20 bzw. 0,865 % mit innerer Rotation sowie NAFEMS LE5 mit −108,493 MPa im Ufermittel gegenüber −108 MPa. Die Einzelufer weichen stärker ab.

37 PLAN-Prüfungen einschließlich STR-13 sowie 23 Kernprüfungen bestanden. Separat reproduziert `Tragwerk/tests/plan_netz.rs` den historischen Stand 141 → 535 → 1.672 mit 119.706 und 410.616 Überschreitungen und einem unentschiedenen Vergleich.
