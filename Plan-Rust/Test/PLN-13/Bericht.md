# PLN-13 · Gemeinsame Zeichenregeln und Ausführungsgrundriss 1:50

**Stand 29. Dezember 2026:** Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Blätter der Referenzgebäude sind als PDF ausgegeben und durchgesehen, die Prüfbilder der Fenster noch nicht aufgenommen. Eine Beurteilung durch Bauleitung oder Polier steht aus.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem ersten Lauf fest.

## Was neu ist

**Blatt.** Jedes Geschoss bekommt einen Ausführungsgrundriss im Maßstab 1:50 mit der Kennung AG. Er entsteht über den Satz „Ausführung“ oder einzeln. Der Entwurfsgrundriss bleibt, wie er war.

**Maße außen.** An jeder Seite stehen drei Ketten: Öffnungen und Pfeiler, Wandanschlüsse und Vorsprünge, Gesamtmaß. Alle Maße gelten von Rohbaukante zu Rohbaukante. Kanten eines Anbaus stehen in den Ketten der Seite, an der er liegt.

**Maße innen.** Jeder Raum hat Länge und Breite im Rohbau samt den Wanddicken. Innentüren und freie Wandenden sind entlang ihrer Wand eingemessen. Schräge Wände haben eine eigene Kette und ihren Winkel. Gebogene Wände nennen Radius, Stich und Bogenlänge der Achse. Stützen und Unterzüge sind bis zur nächsten Gebäudeecke eingemessen.

**Öffnungen.** Breite über der Maßlinie, Höhe darunter. Dazu die Nummer aus der Fenster- und Türliste, bei Fenstern die Brüstung ab Rohdecke, bei Türen die Unterkante des Sturzes ab Rohdecke.

**Räume.** Name, Nummer, Fläche, Umfang, lichte Höhe, Aufbau von Boden, Wand und Decke, fertige und rohe Höhe. Passt der Block nicht in den Raum, bleibt der Name im Raum und die Angaben stehen als Zeile unter der Zeichnung.

**Bauteile.** Schraffur je Baustoff, Kürzel des Wandaufbaus, Treppe mit Zahl und Verhältnis der Steigungen, An- und Austritt, Stützen mit Querschnitt, Unterzüge mit Unterkante, Lufträume, Bauachsen, Bestand, Neubau und Abbruch. Schnittlinien und Ansichten nennen ihr Zielblatt.

**Schreibweise.** Eine Projektwahl im Planbuch: Meter und Zentimeter mit hochgestellten Millimetern oder durchgehend Millimeter, dazu die Kürzel für Höhen. Von Hand und über den KI-Agenten läuft derselbe Auftrag `ausfuehrungsplaene`, ein Schritt im Verlauf. Ohne Wahl steht nichts in der Projektdatei.

**Durchbrüche.** Aussparungen in Wänden, Unterzügen und der Decke darüber stehen im Ausführungsgrundriss mit Nummer, Größe und Unterkante. Lage und Größe kommen aus derselben Funktion wie im Aussparungsplan (PLN-15).

**Lesbare Texte auf allen Ausführungsplänen.** Die Textanordnung kennt hier auch die Linien der Zeichnung. Ein Text rückt zuerst dorthin, wo ihn keine Maßlinie und keine kräftige Kante schneidet. Maßzahlen gleiten dabei nur entlang ihrer Maßlinie, Wandkürzel entlang ihrer Wand, Raumangaben bleiben im Raum. Findet sich keine freie Stelle, liegt unter jeder Zeile ein weißer Grund. Die Zeichen der Schnittlinien stehen vor der äußersten Maßkette. Entwurfspläne bleiben unverändert.

**Offene Angaben.** Eine Wand ohne Aufbau bleibt ohne Schraffur und wird genannt. Ein unbekannter Baustoff, eine offene lichte Höhe oder ein offener Raumaufbau stehen als „offen“ auf dem Blatt.

## Dateien

| Datei | Aufgabe |
|---|---|
| [`ausfuehrung.rs`](../../src/ausfuehrung.rs) und [`ausfuehrung/`](../../src/ausfuehrung) | Gemeinsame Regeln: Stifte, Schraffuren, Maße, Höhen, Kürzel, Rohbaukanten, Öffnungsdaten |
| [`grundriss.rs`](../../src/ausfuehrung/grundriss.rs) | Blattart, Ablauf, Legende, Angaben für die Prüfung vor der Ausgabe |
| [`grundriss/ketten.rs`](../../src/ausfuehrung/grundriss/ketten.rs) | Welche Ketten nötig sind, reine Geometrie |
| [`grundriss/bild.rs`](../../src/ausfuehrung/grundriss/bild.rs) | Wände, Öffnungen, Treppen, Tragwerk, Umbau |
| [`grundriss/raum.rs`](../../src/ausfuehrung/grundriss/raum.rs) | Raumangaben |

## Abnahme

| Prüfung | Test |
|---|---|
| Erdgeschoss des Referenzwohnhauses nur aus gedruckten Zahlen nachzeichnen, jede Wandkante und Öffnung auf 1 mm, keine erfundene Kante | `erdgeschoss_laesst_sich_aus_den_gedruckten_massen_nachzeichnen` |
| Acht Außenketten nach Handrechnung, Summe gleich Gesamtmaß | `aussenketten_ergeben_das_gesamtmass` |
| Breite, Höhe, Brüstung, Nummer und Sturz aller 16 Öffnungen | `jede_oeffnung_nennt_breite_hoehe_und_bruestung` |
| Raum, Treppe, Umbau und Legende | `raum_treppe_und_umbau_stehen_auf_dem_blatt` |
| Fünf Referenzgebäude, alle Geschosse: jede Öffnung in genau einer Kette | `keine_oeffnung_ohne_mass_in_den_referenzgebaeuden` |
| Schräge und gebogene Wand | `schraege_wand_entlang_ihrer_achse`, `gebogene_wand_mit_radius_stich_und_laenge` |
| Wohnhaus, Umbau und Hotel auf dem fertigen Blatt: keine Überlagerung von Texten, kein offenes Maß | `wohnhaus_…`, `umbau_…`, `hotel_ohne_offene_masse_und_ueberlagerung` |
| Entwurf unverändert, Satz als ein Schritt | `entwurf_bleibt_ohne_ausfuehrungsgrundriss` |
| Von Hand versetzte Maßzahl | `versetzte_masszahl_bleibt_an_ihrem_platz` |
| Durchbrüche in Grundriss und Aussparungsplan gleich | `aussparungen_stehen_wie_im_aussparungsplan` |
| Alle Blätter der fünf Referenzgebäude und des Prüfhauses für den Rohbau: Texte auf Texten, auf Maßlinien und unter Linien gezählt, Obergrenze je Gebäude und je Blatt | `…_ist_lesbar` in [`beschriftungstest.rs`](../../src/planbuch/beschriftungstest.rs) |
| Projektwahl als ein Schritt | `schreibweise_ist_ein_schritt_und_gilt_auf_dem_blatt` |

Beim Nachzeichnen liest der Test nur die Zahlen und die Lage der Hilfslinien. Eine Hilfslinie an einer schon bekannten Kante verankert die nächste Kette, so wie man es mit dem Maßstab auf dem Papier tut.

Prüfbilder: sechs Bilder `Ausfuehrungsgrundriss-…`. Das ganze Blatt des Wohnhauses entsteht zusätzlich als PDF, dazu kommen zwei vergrößerte Ausschnitte, die Schreibweise in Millimetern, der Umbau und das Hotel.

## Grenzen

- **Enge Räume.** In Schächten und schmalen Abstellräumen kreuzt eine Maßlinie weiterhin den Raumnamen. Er steht dort auf weißem Grund, die Maßlinie ist an dieser Stelle unterbrochen. Dasselbe gilt für Maßzahlen an sehr kurzen Wandstücken und für den Treppentext über den Stufen.
- **Installation fehlt.** Leuchten, Dosen und Lüftung stehen auf den Installationsplänen aus PLN-19.
- **Maße aus dem Entwurf.** Von Hand gesetzte Maße des Entwurfsgrundrisses gehen nicht in das Ausführungsblatt über.
- **Texte versetzen.** Eine im Grundriss versetzte Beschriftung gilt auch hier, wenn beide Blätter dieselbe Kennung verwenden. Maßzahlen der neuen Ketten lassen sich über den Auftrag versetzen, am Blatt selbst noch nicht ziehen.
- **Bögen.** Öffnungen in gebogenen Wänden sind entlang der Sehne eingemessen, nicht entlang des Bogens.
- **Verweise auf Details und Wandabwicklungen** stehen nicht im Ausführungsgrundriss.
- **Blattgröße.** Lange Gebäude brauchen A0 oder ein verlängertes Blatt. Ein Gebäude, das auch dort nicht passt, wird nicht auf mehrere Blätter geteilt.

## Beim Testlauf ansehen

- Stehen die Innenketten frei von Türaufschlägen, Treppe und Raumangaben?
- Bleiben Zahl und Hochzahl an schmalen Pfeilern lesbar?
- Sind Bestand, Neubau und Abbruch im Schwarzweißdruck zu unterscheiden?
- Stehen Legende und Aufbauten nur in der rechten Spalte?
