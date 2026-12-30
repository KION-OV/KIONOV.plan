# PLN-14 · Ausführungsschnitte und Ansichten 1:50

**Stand 29. Dezember 2026:** Umgesetzt. Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Blätter der Referenzgebäude sind als PDF ausgegeben und durchgesehen, die Prüfbilder der Fenster noch nicht aufgenommen. Eine Beurteilung durch Bauleitung oder Polier steht aus.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und maschinenlesbar im [Prüfblatt](Pruefblatt.csv). Beide lagen vor dem ersten Lauf fest.

## Was neu ist

**Zwei Blattarten im Planbuch.** „Ausführungsschnitt“ (`AS`) zeichnet die Linie A–A und jede benannte Schnittlinie. „Ausführungsansicht“ (`AA`) gibt es für Süd, West, Nord und Ost. Beide liegen unter „Ansicht platzieren“, folgen dem Modell wie jede andere Zeichnung und gehören zum Satz der Ausführungspläne. Vorgabe ist 1:50, möglich ist auch 1:100. Der bisherige Entwurfsschnitt und die bisherigen Ansichten bleiben unverändert.

**Schnitt**

| Angabe | Darstellung |
|---|---|
| Rohdecke, Fertigboden | Koten je Geschoss, gefülltes Dreieck roh, leeres Dreieck fertig |
| Lichte Höhe | im Raum fertig und roh, dazu Ketten links (Rohbau) und rechts (fertig, Geschosshöhe) |
| Brüstung, Öffnung, Sturz | eigene Kette je äußerster Wand, an allen übrigen Öffnungen im Raum. Koten für Sturz und Sohlbank |
| Aufbauten | Kürzel am Bauteil, Schichten mit Dicke in der rechten Spalte des Blatts |
| Unterzug, Abhängung | Name, Querschnitt, Unterkante, Kette bis zur Rohdecke |
| Treppe | Steigungen und Auftritt, Laufplatte, Podesthöhen, kleinste Durchgangshöhe an ihrer Stelle |
| Gründung | Breite und Tiefe jedes Fundaments, Sohle als Kote, UK Bodenplatte |
| Dach | Neigung, Traufe, First, Attika, Kürzel des Aufbaus, Kniestock als Maß oder als Hinweis „kein Kniestock“ |
| Gelände | Planung voll, Bestand gestrichelt, Erdreich nur außerhalb des Hauses, Anschlusshöhen an beiden Außenflächen |
| Texte | Name, Nummer und lichte Höhen eines Raums stehen als ein Block und bleiben im Raum. Türnummer und Wandkürzel stehen neben ihrem Bauteil. Über Stufen und Kanten hinter der Schnittebene liegt weißer Grund |
| Waagerecht | Rohbaukette der tragenden Kerne und Kette der fertigen Wanddicken je Geschoss, gleiche Ketten nur einmal mit allen Geschossen, für die sie gelten |
| Detailverweise | Sturz und Sohlbank an Außenfenstern, Sockel und Deckenrand an Außenwänden |

**Ansicht:** Höhenketten links und rechts mit den Öffnungen am Rand, Geschosshöhen, Gesamthöhe, Koten für Fertigböden, Traufe, First und Attika. Jede sichtbare Öffnung trägt Nummer, Rohbaumaß und Brüstung. Oberflächen stehen mit Kürzel an der Fläche. Dazu Gelände mit verdeckten Kanten darunter, Rinnen und Fallrohre mit Durchmesser, Sockelabschluss und Dachränder.

**Gemeinsame Regeln.** Maßketten, Koten, Schraffuren, Stifte, Aufbauten und Öffnungsmaße kommen aus PLN-13. Hier gibt es davon keine eigene Fassung.

**Blattaufbau.** Legende, Aufbauten, Übersicht und Prüfung kommen aus PLN-18. Schnitt und Ansicht liefern dafür nur, was wirklich auf dem Blatt steht: benutzte Schraffuren, Linien, Höhenzeichen und Kürzel, die Aufbauten zu den geschriebenen Kürzeln und jede Maßkette mit den Zahlen vom Blatt. Dazu nennen sie die Kanten, die ein Maß brauchen: Decken und Fußböden, Öffnungen, Rohbaukanten der Wände, Fundamente und Unterzüge. Diese Liste kommt aus dem Modell. Fehlt eine Kante in den Ketten, meldet die Prüfung sie. Die absolute Höhe von ±0,00 steht im Plankopf und deshalb nicht noch einmal in der Zeichnung.

**Volle Schnitte.** „Ausführungspläne anlegen“ prüft, ob die vorhandenen Schnittlinien das Gebäude vollständig zeigen, und ergänzt, was fehlt:

- Jede Treppe wird entlang eines Laufs geschnitten. Liegen Treppen übereinander, reicht eine gemeinsame Linie.
- In Längs- und in Querrichtung geht mindestens eine Linie durch das ganze Gebäude samt Anbauten. Sie läuft nicht der Länge nach in einer Wand und trifft möglichst viele Fenster und Türen.

Die neuen Linien heißen B–B, C–C und so weiter. Sie entstehen im selben Schritt wie die Blätter, gehen mit „Rückgängig“ gemeinsam zurück und lassen sich danach verschieben. Vorhandene Linien bleiben, wie sie sind. Die Zeichen im Grundriss nennen das Ausführungsblatt, etwa AS-02 oder AA-01.

| Referenzgebäude | Schnitte im Satz |
|---|---|
| Wohnhaus | A–A durch die Treppen, B–B längs mit Anbau, C–C quer |
| Umbau | A–A, B–B längs durch die Treppen, C–C quer mit Anbau |
| Hotel | A–A längs durch den Flur, B–B und C–C quer durch die beiden Treppenhäuser |
| Büro | A–A längs, B–B und C–C quer durch die beiden Treppenhäuser |
| Mehrfamilienhaus | A–A, B–B quer durch Treppe und Aufzug, C–C längs |

## Fehlende Angaben

Was das Modell nicht festlegt, bleibt ohne Schraffur oder ohne Maß und steht als „Offen“ unter der Zeichnung. An den Referenzgebäuden sind das: Gelände, Baustoff der Fundamente, Stufenbelag, Dachentwässerung und Sockel. Weicht eine Höhenkette um mehr als einen halben Millimeter von der Geschosshöhe ab, steht auch das dort.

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
| Kanten mit Maß am Wohnhaus | 9 an Decken, 20 an Öffnungen, 24 an Wänden, 4 je Ansicht | `angaben_nennen_alles_auf_dem_blatt` |
| Keine Kante ohne Kette | auch an Treppe und Hotel, in beiden Schreibweisen | `jede_kante_steht_in_einer_kette` |
| Nichts doppelt | Legende, Aufbauten und absolute Höhe nur am Blatt | `zeichnung_wiederholt_die_rechte_spalte_nicht` |
| Fallrohr | unteres Ende ±0,00 | `fallrohr_steht_in_der_suedansicht` |
| Jede Kette ergibt ihr Gesamtmaß | in Baumaß und in Millimetern | `ketten_gehen_auf_und_koten_stehen_auf_dem_blatt` |
| Volle Schnitte an allen fünf Referenzgebäuden | jede Treppe, beide Richtungen, ein zweiter Lauf ändert nichts | `jedes_referenzgebaeude_bekommt_volle_schnitte` in `src/ausfuehrung/schnittlinien.rs` |
| Lesbarkeit aller Blätter | Texte auf Texten, auf Maßlinien und unter Linien höchstens bis zur Obergrenze je Gebäude und je Blatt | `…_ist_lesbar` in [`beschriftungstest.rs`](../../src/planbuch/beschriftungstest.rs) |
| Linien und Blätter in einem Schritt | gemeinsam zurückgenommen | `ausfuehrungssatz_legt_linien_und_blaetter_an` in `src/planbuch/ausfuehrungstest.rs` |

## Prüfbilder

Vorbereitet in `src/fensterprobe/ausfuehrungsschnittbild.rs`: Schnitt quer und durch die Treppe am Wohnhaus, Schnitt durch Treppe und Fenster am Hotel, Schnitt mit Gelände, Abhängung und Unterzug, Südansicht, Westansicht mit Gelände. Vor der Freigabe ausdrucken und in Schwarzweiß prüfen: Lesbarkeit der Koten am Fußboden, Text an Treppe und Dach, Schraffur der schmalen Schichten.

## Grenzen

- Der Baustoff von Fundamenten, Bodenplattenkörpern und einigen Fachbauteilen (Balkone, Vorbauten, Hallen, Kellerteile, Schornsteine) ist im Modell nicht festgelegt. Sie erscheinen mit Umriss und ohne Schraffur.
- Stufen stehen in Fertighöhe. Rohhöhen der Stufen brauchen einen festgelegten Belag.
- Eine gebogene Wand hat in der Rohbaukette keine Maße.
- Die Ansicht nimmt das Gelände in der Ebene der vordersten Außenwand. Bei zurückspringenden Bauteilen liegt der Anschluss an anderer Stelle.
- Schornsteine und Dacheinbauten fehlen in der Ansicht. Das Blatt nennt sie dann als offen.
- Die Attikahöhe am Hotel ist nicht von Hand nachgerechnet.
- Die Ansicht nennt Breite, Höhe und Brüstung an jeder Öffnung. Eine Höhenkette haben nur die Öffnungen am linken und rechten Rand.
- Volle Schnitte sind gerade Linien. Ein versetzter Schnitt durch zwei Gebäudeteile ist nicht möglich.
- In schmalen Räumen mit einer Höhenkette kreuzt die Maßlinie die Raumangaben. Sie stehen dort auf weißem Grund.
