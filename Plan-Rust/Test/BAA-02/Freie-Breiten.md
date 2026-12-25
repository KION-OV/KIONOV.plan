# BAA-02 · Freie Breiten und Höhen

Stand: 25. Dezember 2026. Übersetzt. 9 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben.

## Umfang

PLAN misst lichte Breite und Höhe an jeder Tür, die engste Stelle in Fluren und Durchgangsräumen sowie die niedrigste Stelle jedes Raums. Gemessene Werte werden mit Grenzwerten aus dem gewählten Regelprofil verglichen. Der Bereich „Breiten und Höhen“ liegt im Fenster „Bewegungsflächen“. Eine gewählte Zeile zeigt Stelle und Maß im Grundriss.

PLAN bringt keinen Grenzwert mit. Jeder Wert ist eine Eingabe mit Fundstelle, Stand und Regelprofil. Fehlt er oder wechselt die Fassung des Profils, bleibt der Vergleich offen und nennt den Grund.

## Verfahren

| Größe | Ermittlung | Quelle |
|---|---|---|
| Rohbaumaß der Tür | Länge und Höhe der Wandöffnung | Zeichnung |
| Lichte Öffnung | Rohbaumaß abzüglich Fugen und Rahmenansicht | Türausstattung im Modell |
| Flügelbreite | Anteil des Flügels an der lichten Breite | Türausstattung im Modell |
| Durchgangsbreite | engste Stelle auf dem Weg zwischen je zwei Türen eines Raums | gemeinsame Wegsuche aus BRA-03 |
| Raumhöhe | Unterkante fertige Decke minus Oberkante Fertigfußboden, niedrigste Überlagerung | Geschoss und Ausbau |

- **Verglichen wird nur die lichte Öffnung.** Rohbaumaß, lichte Öffnung und Flügel stehen getrennt im Befund. Ohne Türausstattung ist die lichte Öffnung unbekannt und der Vergleich offen. Ist schon der Rohbau zu klein, steht die Abweichung fest.
- **Mehrflügelige Türen:** Reicht die Breite nur mit mehreren offenen Flügeln, bleibt der Vergleich offen und nennt das größte Flügelmaß.
- **Durchgang:** Mit Grenzwert sucht PLAN zuerst einen Weg, der überall breit genug ist. Gibt es keinen, zeigt es am kürzesten Weg die erste zu schmale Stelle.
- **Rechenstand:** Abzug, Breite, Höhe und Abstand zum Grenzwert sind Rechenschritte mit Eingaben und Herkunft. Gleichstand gilt als eingehalten, Rundungsspielraum 0,001 mm.
- **Veralten:** Jede Änderung am Plan verwirft den Befund. Er wird beim nächsten Bild neu gebildet.

## Abnahme und Gegenproben

| Fall | Handrechnung | Test |
|---|---|---|
| Innentür, Rohbau 1,00 × 2,10 m | 1,00 − 2 · 0,01 − 2 · 0,03 = 0,92 m, 2,10 − 0,01 − 0,03 = 2,06 m | `abnahme_lichte_oeffnung_ist_weder_rohbau_noch_fluegel` |
| Grenzwert 0,95 m | Rohbau reicht, licht fehlen 0,03 m | derselbe |
| Zwei Flügel | licht 0,92 m, ein Flügel 0,46 m | derselbe |
| Grenzfall 0,92 und 0,921 m | eingehalten, dann Abweichung | `grenzfall_an_der_tuer_und_zu_kleiner_rohbau` |
| Flur mit Stütze | 1,50 − 0,20 = 1,30 m, neben der Stütze 1,10 − 0,10 = 1,00 m | `flur_und_engstelle_an_einer_stuetze` |
| Unabhängige Gegenprobe | Flur alle 5 cm quer abgetastet, nur aus den Rohmaßen | `gegenprobe_durch_abtasten` |
| Versperrter Flur | kein freier Weg, deshalb kein Maß | `versperrter_flur_ist_eine_abweichung_ohne_mass` |
| Teilweise abgehängte Decke | 3,00 − 0,2125 = 2,7875 m | `niedrigste_stelle_bestimmt_die_raumhoehe` |

Weitere Tests prüfen Modell- und Profiländerung, Auftrag, Speichern und Laden, alte Projekte sowie die Bedienung über echte Klicks. Alle Maße und Grenzwerte sind erfunden. Alle bestanden.

## Grenzen

- Dicke des offenen Türblatts, Griffe, Türschließer und Falz sind nicht modelliert. Sie können die nutzbare Breite weiter verringern. Die Flügelbreite ist kein Bestellmaß.
- Räume mit weniger als zwei Türen haben keine Durchgangsbreite. Der Weg zu ihnen gehört zu BAA-03.
- Gemessen wird auf dem gefundenen Weg, nicht an jeder Stelle des Raums. Bewegungsflächen prüft BAA-01.
- Unterzüge, Leitungen und Treppenläufe verringern die gezeigte Raumhöhe nicht.
- Schwellen sind im Türmodell nicht vorhanden und werden nicht bewertet.

## Offene Punkte

- Fachliche Gegenprobe durch eine zweite Person an einem Projektbeispiel.
- Zulässigkeit einzelner Maße gibt eine Fachperson frei. Der Befund ist eine Vorbemessung.

## Geänderte gemeinsame Dateien

Keine. Das optionale Feld `wege` liegt in den Bewegungsflächen und wird ohne Inhalt nicht gespeichert. `src/wegsuche.rs` hat die neue Funktion `Tuer::vor`.
