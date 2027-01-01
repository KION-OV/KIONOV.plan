# STR-14 · Gemeinsamer Gebäudelauf in PLAN

**Synthetische Softwareprüfung. Kein Netzpaar erfüllt alle Ziele. Keine Bemessung oder Freigabe.**

**BIM-20 im Menü „Referenzwohnhaus“.** Unter „Stabilität und Netzfolge“ Messorte übernehmen. In „Bilanz und 3D“ pro Dachhälfte eine Verbundlinie zwischen den bisherigen Traufarmen anlegen und die beiden einzelnen Arme entfernen. Wahlweise nur die Enden oder alle Linienknoten koppeln. Je Variante zwei Halbierungen mit integrierter Bettung und inneren Rotationen. Identische Knoten, Dreiecke, Stäbe, Lager und Knotenlasten bei 728 → 2.756 → 10.670 Knoten. G = −7.967,276 kN, vertikale Traufkraft im Ausgangsnetz jeweils 1.490,602 kN.

| Traufanschluss | Feld über Ziel bei 802.464 / 3.209.856 Prüfungen | Unentschieden | uz über Ziel bei 8.736 / 33.072 Prüfungen | αcr in G |
|---|---:|---:|---:|---|
| Vier Punkte | 643.654 / 2.478.773 | 0 / 1 | 800 / 1.542 | 268,09 → 264,84 → 263,02 |
| Zwei Linien | 634.136 / 2.453.110 | 0 / 0 | 310 / 397 | 263,22 → 261,60 → 260,35 |

**Festes Dachfeld in G.** Bei (1,003 / 7,738 / 7,024) m fällt die letzte Änderung von Nx bei durchgehendem Verbund von 21,825 auf 1,993 kN/m, der Kantensprung von 24,150 auf 2,627 kN/m. Grenze der Änderung 0,594 kN/m. Bei (1,424 / 8,385 / 6,570) m wechselt My bei Punktstützung von +0,260 auf −3,841 kNm/m, beim Linienverbund von +1,433 auf +0,661. Bei (1,634 / 8,061 / 6,797) m steigt die Änderung von Qy von 1,002 auf 2,130 kN/m. Die Punktstützung trägt zu den Abweichungen bei. Die erste Eigenform behält ihr Maximum bei (10,68 / 4,50 / 9,291) m, MAC > 0,9999.

**Offen.** Reale Traufdetails klären. Einen Schubansatz mit veränderlicher Querkraft in Spannrichtung zuerst am Kragstreifen gegen die geschlossene Lösung prüfen. Danach Dach und Streifen bei unveränderten Zielen kontrollieren. Die Varianten sind getrennte Modelle. Eine unabhängige Gesamtrechnung fehlt.

**Geprüft.** Elf PLAN-Fälle einschließlich STR-13, danach Traufenvergleich und Kontrollnetz, 15 Kernfälle. Historischer STRUCT-Test separat unverändert bei 141 → 535 → 1.672 und 119.706 / 410.616 Überschreitungen. Die genauere affine Prüfung entscheidet den vormals offenen Vergleich innerhalb der Grenze. Die Folge bleibt verfehlt.

<details>
<summary>Ausgangsmodell, Streifen, Raster und frühere Kontrollwerte</summary>


Über „Tragwerk · Probelauf“ die Prüfannahmen einsetzen. SF 01–04 stützen die Kellerplatte, SF 05–07 die Anbauplatte. Gebettete Rechteckstäbe mit 20 MN/m³, starrer Verbund auf der überdeckten Achse, elastische Überstände. Keine Bettung der beiden Platten. Das Pultdach kragt in der Probe vom östlichen Wandkopf aus. Zielweite 1,5 m vor der Teilung wegen des schmalen Stegs am Treppenloch.

49,64 × 0,65 = 32,266 m² Sohle. Eigengewicht 32,266 × 0,50 × 25 = 403,325 kN. In G stehen −7.967,276 kN und +7.967,276 kN gegenüber. Je Streifen in G und Q stimmen Anschlusskraft, Bodenreaktion und Eigengewicht. Alle zwölf Fälle behalten ihre Kräfte und Momente bis 10⁻⁵ kN bzw. kNm. Fehlender Ansatz und doppelte Bettung sperren. Nach Ablegen und Laden macht 1 cm geänderte Höhe das Ergebnis ungültig. Abheben, Bodenwiderstand und Querbiegung sind ungeprüft.

Im Ergebnis G für Stabilität wählen. In den Annahmen „Zweites Netz mit halber Kantenlänge rechnen“, „Netz weiter verfeinern und Konvergenz prüfen“ und „Alle Netzstufen im ganzen Gebäude verfeinern“ einschalten. Zwei Paare, Quelle und Grund eintragen und neu rechnen. Ziel je Ort und Komponente 1 % des größeren Betrags plus 0,001 mm bzw. 0,01 in der Schnittgrößeneinheit, bei kPa nur 1 %. Den Fall im Ergebnis wählen und unter „Stabilität und Netzfolge“ den Streifen prüfen. 725 → 2.744 → 10.622 Knoten, 50 → 92 → 176 Linienkopplungen. Die Tabelle zählt Überschreitungen je Paar über alle Fälle.

| Verfahren | Setzung von 1.164 / 2.244 | Pressung von 1.164 / 2.244 | Fz mit Biegelinie von je 552 | αcr in G |
|---|---:|---:|---:|---:|
| Knotenfedern | 108 / 1 | 110 / 11 | 402 / 194 | 270,79 → 265,74 → 263,40 |
| Integrierte Bettung | 1 / 0 | 6 / 9 | 382 / 200 | 268,32 → 265,14 → 263,26 |
| Zusätzlich innere Rotationen | 0 / 0 | 5 / 9 | 338 / 182 | 268,16 → 264,89 → 263,05 |

Bei integrierter Bettung ist Qz im Freischnitt mit verteilter Pressung an sechs freien Enden in allen Fällen kleiner als 10⁻⁵ kN im Betrag. Die diskreten Endkräfte bleiben mitgezählt. Am 3-m-Streifen mit p = 20 (1+x) kPa und 0,65 m Breite folgen bei 1, 2, 4 und 8 Elementen 97,5 kN, 175,5 kNm und 0,273 kNm doppelte Federenergie.

SF 07 bei (11,345 / 8,500 / −0,610) m, G, integrierte Bettung. Zuletzt 24,38 kN Änderung bei linearer Gewichtung der Anschlusskräfte. Mit kubischer Biegelinie und Arbeit der Momente an der Neigung bleiben 3,05 kN bei 1,74 kN Grenze. Innere Rotationen ergeben 21,20 bzw. 3,85 kN. Die Zuordnung erklärt einen Teil der Differenz. Beide Vergleiche bleiben bindend. Vor der genaueren Auswertung der Nulldurchgänge mit inneren Rotationen zuletzt 2.468.104 von 3.194.880 Feldwerten über Ziel und 83 offen. Erste Eigenform immer maximal bei (10,68 / 4,50 / 9,291) m, MAC > 0,9999. Kein Nachweis der Netzunabhängigkeit.

### Woher kommen die Abweichungen?

Bei affinen Feldern zusätzlich die Schnittpunkte von a+b=0 mit den Dreieckskanten prüfen. Dort kann die relative Abweichung trotz unauffälliger Ecken am größten sein. Bei quadratischen Momenten muss eine gemeinsame Schranke über das ganze Teildreieck gelten. Bleibt ein Ort mehrdeutig, ist die Prüfung offen. In „Stabilität und Netzfolge“ Messorte übernehmen und unter „Annahmen“ für die Gegenprobe auswählen. Automatische Orte stammen aus den Schwerpunktwerten des ersten Paares. Sämtliche Feldvergleiche und Spitzen bleiben erhalten.

Stand `af0159cb` mit integrierter Bettung und inneren Rotationen. Im letzten Paar 2.468.128 Überschreitungen und 32 offene Biegewerte. Allein im Innenfeld 477.392 von 501.804 Membranwerten, 493.351 von 501.804 Momenten und 318.681 von 334.536 rohen Querkräften über Ziel. Davon 33.660, 100.345 und 36.551 mit Gegenzeichen am Prüfpunkt. Die Kontrolle Q* zählt separat 330.571 von 334.536. Das optionale achsparallele Raster ergibt 722 → 2.732 → 10.574 Knoten. Zuletzt 1.134 von 32.784 gemeinsamen uz über Ziel gegenüber 1.513 von 32.928. Im Feld bleiben 2.454.100 von 3.179.904 Überschreitungen und 35 offene Werte. αcr 269,37 → 265,85 → 263,63, MAC > 0,9999.

</details>

<details>
<summary>Wohnhaus aus der STRUCT-Prüfdatei und Gegenrechnung am zweiten Gebäude</summary>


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

</details>

<details>
<summary>Handrechnung und Elementgrenze am Kragstreifen</summary>

**Kragstreifen auf einem Stab.** 4 × 2 m, 20 cm dick, ν = 0, 8 kN/m², Stirnzug 10 kN/m. Einziger Lastweg über einen starren Querarm und einen 1 m langen Kragstab. Am Stabkopf 64 kN und 128 kNm, am Fuß 192 kNm. Bei x = 4/3 m ergeben sich je Meter Nx = 10 kN, Mx = 28,444 kNm, Qx = −21,333 kN. Mit inneren Rotationen und versetzten Reihen sinkt der flächenbezogene RMS-Fehler von Qx bei Teilung 1, 2, 4 und 8 von 3,270 über 1,193 und 0,462 auf 0,206 kN/m. Im Schnitt zuletzt −21,334 kN/m, bei y = 0,137 m noch −20,991 kN/m. Die Schnittbilanz allein erfasst den lokalen Fehler nicht. Beim Standarddreieck senkt das Achsraster den letzten Qx-Fehler von 0,529 auf 0,289 kN/m und erhöht den Mx-Fehler von 0,451 auf 0,667 kNm/m. Deshalb bleibt die Rasterwahl ausdrücklich beim Bearbeiter.

Das Dreieck liefert lokal Qx = A + C y. Gefordert ist Qx = −8 (4−x). Selbst bei freier Wahl von A und C je Dreieck beträgt das kleinste mittlere Fehlerquadrat 8² [Var(x) − Cov(x,y)²/Var(y)]. Flächengewichtet mit versetzten Reihen folgt bei Teilung 8 eine Untergrenze von 0,194 kN/m für den RMS-Fehler. Sie gilt für diesen Ansatz, dieses Netz und diese Last.

</details>
