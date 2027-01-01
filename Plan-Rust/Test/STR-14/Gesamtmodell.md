# STR-14 · Gemeinsamer Gebäudelauf in PLAN

**Synthetische Softwareprüfung. Kein Netzpaar erfüllt alle Ziele. Keine Bemessung oder Freigabe.**

## PLAN-Befehl „Referenzwohnhaus“ (BIM-20)

Über „Tragwerk · Probelauf“ die Prüfannahmen einsetzen. SF 01–04 stützen die Kellerplatte, SF 05–07 die Anbauplatte. Gebettete Rechteckstäbe mit 20 MN/m³, starrer Verbund auf der überdeckten Achse, elastische Überstände. Keine Bettung der beiden Platten. Das Pultdach kragt in der Probe vom östlichen Wandkopf aus. Zielweite 1,5 m vor der Teilung wegen des schmalen Stegs am Treppenloch.

49,64 × 0,65 = 32,266 m² Sohle. Eigengewicht 32,266 × 0,50 × 25 = 403,325 kN. In G stehen −7.967,276 kN und +7.967,276 kN gegenüber. Je Streifen in G und Q stimmen Anschlusskraft, Bodenreaktion und Eigengewicht. Alle zwölf Fälle behalten ihre Kräfte und Momente bis 10⁻⁵ kN bzw. kNm. Fehlender Ansatz und doppelte Bettung sperren. Nach Ablegen und Laden macht 1 cm geänderte Höhe das Ergebnis ungültig. Abheben, Bodenwiderstand und Querbiegung sind ungeprüft.

Im Ergebnis G für Stabilität wählen. In den Annahmen „Zweites Netz mit halber Kantenlänge rechnen“, „Netz weiter verfeinern und Konvergenz prüfen“ und „Alle Netzstufen im ganzen Gebäude verfeinern“ einschalten. Zwei Paare, Quelle und Grund eintragen und neu rechnen. Ziel je Ort und Komponente 1 % des größeren Betrags plus 0,001 mm bzw. 0,01 in der Schnittgrößeneinheit, bei kPa nur 1 %. Den Fall im Ergebnis wählen und unter „Stabilität und Netzfolge“ den Streifen prüfen. 725 → 2.744 → 10.622 Knoten, 50 → 92 → 176 Linienkopplungen. Die Tabelle zählt Überschreitungen je Paar über alle Fälle.

| Verfahren | Setzung von 1.164 / 2.244 | Pressung von 1.164 / 2.244 | Fz mit Biegelinie von je 552 | αcr in G |
|---|---:|---:|---:|---:|
| Knotenfedern | 108 / 1 | 110 / 11 | 402 / 194 | 270,79 → 265,74 → 263,40 |
| Integrierte Bettung | 1 / 0 | 6 / 9 | 382 / 200 | 268,32 → 265,14 → 263,26 |
| Zusätzlich innere Rotationen | 0 / 0 | 5 / 9 | 338 / 182 | 268,16 → 264,89 → 263,05 |

Bei integrierter Bettung ist Qz im Freischnitt mit verteilter Pressung an sechs freien Enden in allen Fällen kleiner als 10⁻⁵ kN im Betrag. Die diskreten Endkräfte bleiben mitgezählt. Am 3-m-Streifen mit p = 20 (1+x) kPa und 0,65 m Breite folgen bei 1, 2, 4 und 8 Elementen 97,5 kN, 175,5 kNm und 0,273 kNm doppelte Federenergie.

SF 07 bei (11,345 / 8,500 / −0,610) m, G, integrierte Bettung. Zuletzt 24,38 kN Änderung bei linearer Gewichtung der Anschlusskräfte. Mit kubischer Biegelinie und Arbeit der Momente an der Neigung bleiben 3,05 kN bei 1,74 kN Grenze. Innere Rotationen ergeben 21,20 bzw. 3,85 kN. Die Zuordnung erklärt einen Teil der Differenz. Beide Vergleiche bleiben bindend. Auch mit inneren Rotationen zuletzt 2.468.104 von 3.194.880 Feldwerten über Ziel und 83 offen. Erste Eigenform immer maximal bei (10,68 / 4,50 / 9,291) m, MAC > 0,9999. Kein Nachweis der Netzunabhängigkeit.

## Wohnhaus aus der STRUCT-Prüfdatei

„Tragwerk · Probelauf“ mit synthetischen Prüfannahmen, „Bilanz und 3D“. Die vier freien Schalen sind enthalten. Die Bodenplatte bringt 24 × 8 = 192 kN in G und 48 kN in Q ein. Auflast auf Flachdach und oberer Geschossplatte, Eigengewicht der beiden Dachhälften über sechs starre Arme. G gesamt 6.671,207 kN, zwölf Fälle. Der zusätzliche Unterzug im Mischversuch bringt 22,5 kN in G und 12 kN in Q ein.

| Durchgehend verfeinert | Über Ziel / Feldvergleiche | αcr in G | Ähnlichkeit der Eigenformen (MAC) |
|---|---:|---:|---|
| 158 → 592 | 133.295 / 134.112 | 118,16 → 764,17 | Wand → Dach. Dritte zu erster 0,985 |
| 592 → 2.222 | 529.826 / 536.448 | 764,17 → 556,88 | Erste zu erster 0,997 |
| 2.222 → 3.418 | 3.624.633 / 3.821.268 | 556,88 → 469,11 | Erste zu zweiter 0,9996 an nur 158 gemeinsamen Knoten |

Teilungen 8, 7 und 6 unterschreiten 12 mm Knotenabstand. Bei Teilung 5 erzeugen versetzte Raster zusätzliche Schnittzellen. Der MAC nutzt globale Translationen und erlaubt hier keine eindeutige Modenzuordnung. Lasten und Reaktionen bleiben bis 10⁻⁵ kN bzw. kNm gleich.

**Netz und Anschluss getrennt prüfen.** Es gelten dieselben Grenzen. Bei 3 m Zielweite und 261 → 1.006 → 3.882 → 15.178 Knoten überschreiten zuletzt 43.728 von 46.584 gemeinsamen uz und 3.725.558 von 3.902.976 Feldwerten die Grenzen. Die Biegeenergie in G steigt von 0,640 auf 3,837 kNm, die Schubenergie sinkt von 0,490 auf 0,180 kNm. Arbeitsrest unter 10⁻⁸ kNm. Allein eine integrierte Bettung senkt die Zahl der Wegabweichungen bei 3.882 Knoten nicht.

Mit 16 m durchgehend starrem Traufanschluss und integrierter Bettung sinkt die letzte RMS-Differenz auf „first-plus“ in G bei uz von 0,376 auf 0,136 mm, bei Qx von 20,26 auf 6,66 kN/m. Bei 15.306 Knoten bleiben 3.703.593 von 3.936.768 Feldwerten über Ziel, eine Prüfung ist offen. Die dünn besetzte Zerlegung liefert bei unveränderter Speichergrenze αcr 517,55 → 462,23 → 426,07 → 412,58, MAC über 0,999.

Bei 1,5 m Zielweite mit inneren Rotationen und Linienverbund folgen 628 → 2.442 → 9.562 Knoten. Zuletzt 13.737 von 29.304 gemeinsamen uz sowie 2.534.047 von 2.905.344 Feldwerten über Ziel, 33 Prüfungen offen. RMS-Differenz am selben Dach 0,064 mm und 2,96 kN/m. αcr 448,08 → 420,97 → 410,53, letzte Änderung 2,48 % bei MAC 0,99999. Die erste Form hat ihr Maximum weiterhin bei (6,00 / −0,30 / 9,625) m. Geänderte Anschlüsse sind eigene Modellvarianten. Weder Singularitäten noch ein Modenwechsel erklären alle Feldabweichungen.

## Gegenrechnung am zweiten Gebäude

Dachplatte 24 × 6,5 = 156 kN, Unterzüge 12 × 3,75 = 45 kN. Die Stützenköpfe tragen 201 kN, die Füße mit 4 × 2,75 × 0,09 × 25 zusätzlich insgesamt 225,75 kN. Mit Bodenplatte folgen 405,75 kN Auflagerkraft. Die isolierte Plattenlast und der Querkraftsprung je mittlerem Verbinder stimmen bei Teilung 4 mit −23,99456 kN überein, Knotenrest unter 10⁻⁶ kN. Bei Teilung 1 sind es −1,31797 kN. Der lokale Betrag bleibt netzabhängig. Eine unabhängige FEM-Gegenrechnung des ganzen Hauses fehlt.

Bei durchgehendem Verbund tragen zehn Anschlüsse 156 kN. Die Stützen- und Lagersummen bleiben gleich. Gegenproben im Kern umfassen die 4-mm-Sinusplatte mit 1,232 % Wegfehler bei Teilung 20 bzw. 0,865 % mit innerer Rotation sowie NAFEMS LE5 mit −108,493 MPa im Ufermittel gegenüber −108 MPa. Die Einzelufer weichen stärker ab.

37 PLAN-Prüfungen einschließlich STR-13 sowie 24 Kernprüfungen bestanden. Separat reproduziert `Tragwerk/tests/plan_netz.rs` den historischen Stand 141 → 535 → 1.672 mit 119.706 und 410.616 Überschreitungen und einem unentschiedenen Vergleich.
