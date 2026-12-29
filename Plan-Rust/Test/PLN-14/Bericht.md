# PLN-14 · Ausführungsschnitte und Ansichten 1:50

**Stand 29. Dezember 2026:** Umgesetzt. Programm und Tests sind geschrieben und übersetzt. Die Tests sind noch nicht gelaufen, die Prüfbilder noch nicht aufgenommen. Beides folgt im gemeinsamen Lauf des Blocks.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und maschinenlesbar im [Prüfblatt](Pruefblatt.csv). Beide lagen vor dem ersten Lauf fest.

## Was neu ist

**Zwei Blattarten im Planbuch.** „Ausführungsschnitt“ (`AS`) zeichnet die Linie A–A und jede benannte Schnittlinie. „Ausführungsansicht“ (`AA`) gibt es für Süd, West, Nord und Ost. Beide liegen unter „Ansicht platzieren“ und folgen dem Modell wie jede andere Zeichnung. Vorgabe ist 1:50, möglich ist auch 1:100. Der bisherige Entwurfsschnitt und die bisherigen Ansichten bleiben unverändert.

**Schnitt**

| Angabe | Darstellung |
|---|---|
| Rohdecke, Fertigboden | Koten je Geschoss, gefülltes Dreieck roh, leeres Dreieck fertig |
| Lichte Höhe | im Raum fertig und roh, dazu Ketten links (Rohbau) und rechts (fertig, Geschosshöhe) |
| Brüstung, Öffnung, Sturz | eigene Kette je Außenwand, an Innenöffnungen im Raum. Koten für Sturz und Sohlbank |
| Aufbauten | Kürzel am Bauteil, Schichten mit Dicke neben der Zeichnung |
| Unterzug, Abhängung | Name, Querschnitt, Unterkante, Kette bis zur Rohdecke |
| Treppe | Steigungen und Auftritt, Laufplatte, Podesthöhen, kleinste Durchgangshöhe an ihrer Stelle |
| Gründung | Breite und Tiefe jedes Fundaments, Sohle als Kote, UK Bodenplatte |
| Dach | Neigung, Traufe, First, Attika, Kürzel des Aufbaus, Kniestock als Maß oder als Hinweis „kein Kniestock“ |
| Gelände | Planung voll, Bestand gestrichelt, Erdreich nur außerhalb des Hauses, Anschlusshöhen an beiden Außenflächen |
| Waagerecht | Rohbaukette der tragenden Kerne und Kette der fertigen Wanddicken je Geschoss, gleiche Ketten nur einmal |
| Detailverweise | Sturz und Sohlbank an Außenfenstern, Sockel und Deckenrand an Außenwänden |

**Ansicht:** Höhenketten links und rechts mit den Öffnungen am Rand, Geschosshöhen, Gesamthöhe, Koten für Fertigböden, Traufe, First und Attika. Jede sichtbare Öffnung trägt Nummer, Rohbaumaß und Brüstung. Oberflächen stehen mit Kürzel an der Fläche. Dazu Gelände mit verdeckten Kanten darunter, Rinnen und Fallrohre mit Durchmesser, Sockelabschluss und Dachränder.

**Gemeinsame Regeln.** Maßketten, Koten, Schraffuren, Stifte, Aufbauten und Öffnungsmaße kommen aus PLN-13. Hier gibt es davon keine eigene Fassung.

## Fehlende Angaben

Was das Modell nicht festlegt, bleibt ohne Schraffur oder ohne Maß und steht als „Offen“ unter der Zeichnung. An den Referenzgebäuden sind das: absolute Höhe von ±0,00, Gelände, Baustoff der Fundamente, Stufenbelag, Dachentwässerung und Sockel. Weicht eine Höhenkette um mehr als einen halben Millimeter von der Geschosshöhe ab, steht auch das dort.

## Abnahme

| Prüfung | Handrechnung | Test in `src/ausfuehrung/schnitttest.rs` |
|---|---|---|
| Rohdecke + Aufbau + lichte Höhe = Geschosshöhe | 0,22 + 0,11 + 2,73 = 3,06 (UG, EG), 0,20 + 2,50 = 2,70 (OG) | `geschosshoehe_ist_rohdecke_aufbau_und_lichte_hoehe` |
| Rohbaukette UK Bodenplatte bis OK Dachplatte | 9,15 | ebenda |
| Querketten im EG | 9,36 fertig, 9,15 Rohbau | `querketten_im_erdgeschoss` |
| Traufe, First, Gründung | 6,267 / 9,544 / −3,89 | `dach_und_gruendung_des_wohnhauses` |
| Fenster Nord im EG | Brüstung roh 1,01, Höhe 1,385, Sturz bis UK Rohdecke 0,445 | `oeffnungen_im_schnitt` |
| Gleiche Werte in Schnitt, Ansicht und Grundriss | jede geschnittene Außenöffnung in genau einer Ansicht | `gleiche_oeffnung_hat_ueberall_gleiche_werte` |
| Treppe Wohnhaus | 17 Stg 18/27, Durchgang 2,19 | `treppe_im_wohnhaus` |
| Hotel, Schnitt durch Treppe und Fenster | Podeste 1,75 / 5,05 / 8,15, Durchgang 2,761 / 2,741 / 2,925 | `hotel_mit_treppe_und_fenstern` |
| Gelände, Abhängung, Unterzug | −0,4205 / −0,6545, 2,5175, 2,23 | `gelaende_abhaengung_und_unterzug` |
| Absolute Höhe | nur belegt und nur einmal je Blatt | `absolute_hoehe_steht_einmal_je_blatt` |
| Fallrohr | unteres Ende ±0,00 | `fallrohr_steht_in_der_suedansicht` |
| Jede Kette ergibt ihr Gesamtmaß | in Baumaß und in Millimetern | `ketten_gehen_auf_und_koten_stehen_auf_dem_blatt` |

## Prüfbilder

Vorbereitet in `src/fensterprobe/ausfuehrungsschnittbild.rs`: Schnitt quer und durch die Treppe am Wohnhaus, Schnitt durch Treppe und Fenster am Hotel, Schnitt mit Gelände, Abhängung und Unterzug, Südansicht, Westansicht mit Gelände. Vor der Freigabe ausdrucken und in Schwarzweiß prüfen: Lesbarkeit der Koten am Fußboden, Text an Treppe und Dach, Schraffur der schmalen Schichten.

## Grenzen

- Der Baustoff von Fundamenten, Bodenplattenkörpern und einigen Fachbauteilen (Balkone, Vorbauten, Hallen, Kellerteile, Schornsteine) ist im Modell nicht festgelegt. Sie erscheinen mit Umriss und ohne Schraffur.
- Stufen stehen in Fertighöhe. Rohhöhen der Stufen brauchen einen festgelegten Belag.
- Eine gebogene Wand hat in der Rohbaukette keine Maße.
- Die Ansicht nimmt das Gelände in der Ebene der vordersten Außenwand. Bei zurückspringenden Bauteilen liegt der Anschluss an anderer Stelle.
- Schornsteine und Dacheinbauten fehlen in der Ansicht. Das Blatt nennt sie dann als offen.
- Die Attikahöhe am Hotel ist nicht von Hand nachgerechnet.
- Beide Blattarten kommen nicht von selbst in den abgeleiteten Plansatz.
