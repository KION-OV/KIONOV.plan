# Ausführungspläne für die Baustelle

Stand 29. Dezember 2026. Gemeinsame Regeln für die Pakete PLN-13 bis PLN-19.

## Ziel

Der Polier baut nach dem ausgedruckten Blatt, ohne nachzumessen und ohne nachzufragen. Ein Blatt ist erst fertig, wenn jede Wand, jede Öffnung und jede Höhe aus geschriebenen Maßen folgt. Fehlt eine Angabe, steht das auf dem Blatt und in der Prüfung vor der Ausgabe.

Die bisherigen Blätter bleiben als Entwurfspläne erhalten. Ausführungspläne sind eigene Blattarten nach [`blattarten.rs`](src/planbuch/blattarten.rs). Bestehende Projekte ändern sich dadurch nicht.

## Was heute fehlt

| Heute | Auf der Baustelle nötig |
|---|---|
| Maßkette über Wandachsen | Rohbaukanten: Wände, Pfeiler, Öffnungen, Vorsprünge, Gesamtmaß |
| Öffnungen ohne Maß | Breite, Höhe, Brüstung, Nummer, Anschlag |
| Wand als graue Fläche | Schraffur je Baustoff, Dicke, Kürzel des Wandaufbaus |
| Raum mit Nummer und Fläche | Dazu Name, Umfang, lichte Höhe, Boden, Wand, Decke |
| Nur Fertigfußboden | Rohboden und Fertigboden, Unterkanten von Decken, Stürzen und Unterzügen |
| Treppe als Symbol | Steigungen, Auftritt, Laufbreite, Podesthöhen, Durchgangshöhe |
| Keine Durchbrüche | Lage, Größe, Höhe und Gewerk |
| 1:100 auf A3 | 1:50 auf großen Formaten, 1:20 für Fenster, Türen, Treppen und Bäder |

## Zeichenregeln

1. **Maßstab:** 1:50 für Grundriss, Schnitt, Ansicht, Rohbau- und Installationsplan. 1:20 für Fenster, Türen, Treppen und Bäder. Details wie bisher 1:10 bis 1:1.
2. **Schwarzweiß lesbar:** Jede Aussage bleibt ohne Farbe erkennbar. Farbe darf Gewerke und Umbau zusätzlich unterscheiden.
3. **Stifte bei 1:50:** geschnittene tragende Kante 0,50 mm, übrige Schnittkante 0,35 mm, Ansichtskante 0,25 mm, Maß, Schraffur und Hilfslinie 0,13 bis 0,18 mm. Verdeckte Kanten gestrichelt, Kanten über der Schnittebene strichpunktiert.
4. **Schrift:** Maße und Angaben 2,5 mm, Raumname 3,5 mm, Titel 5 mm. Nichts unter 2,0 mm.
5. **Schraffur:** Stahlbeton, Beton, Mauerwerk, Holz längs und quer, Dämmung weich und hart, Putz, Estrich, Erdreich, Stahl. Eine Legende zeigt nur, was auf dem Blatt vorkommt. Unbekannter Baustoff bleibt leer und wird gemeldet.
6. **Maße:** Rohbaumaße, außer sie sind als Fertigmaß gekennzeichnet. Ab 1 m in Metern mit zwei Stellen, darunter in Zentimetern. Halbe Zentimeter und Millimeter stehen hochgestellt. Eine Projektwahl bietet auch Millimeter an.
7. **Maßketten außen, von innen nach außen:** Öffnungen und Pfeiler, Wandanschlüsse und Vorsprünge, Gesamtmaß. Auf jeder Seite, an der etwas zu messen ist.
8. **Maßketten innen:** je Raum Länge und Breite licht im Rohbau samt Wanddicken, dazu die Lage jeder Innentür und jeder freien Kante.
9. **Öffnungen:** Breite über Höhe an der Achse, daneben Brüstung ab Rohboden oder Fertigboden mit Kürzel, Nummer wie in Tür- und Fensterliste.
10. **Höhen:** Fertighöhe mit leerem, Rohhöhe mit gefülltem Dreieck. Bezug ist ±0,00 und einmal je Blatt die absolute Höhe, wenn sie belegt ist.
11. **Kürzel** folgen Sprache und Region: BRH, OKFF, OKRD und UKD in Deutschland, PH, FBOK, RDOK und DUK in Österreich. In Südtirol zweisprachig. Italienische Kürzel erst nach fachlicher Prüfung.
12. **Verweise:** Schnittlinien, Achsen, Ansichten, Details und Listen nennen ihr Zielblatt.
13. **Keine Überlagerung:** Texte und Maße ordnet die gemeinsame Anordnung aus PLN-07. Von Hand versetzte Maße bleiben, wo sie sind.

## Rechnerische Kontrolle

- Jede Maßkette ergibt auf 1 mm das Gesamtmaß. Gerundete Zahlen dürfen in der Summe nicht abweichen. Falls doch, steht das Millimetermaß da.
- Jede Öffnung steht in genau einer äußeren oder inneren Kette und in der zugehörigen Liste mit denselben Werten.
- Höhe eines Geschosses = Rohdecke + Aufbau + lichte Höhe + Abhängung.
- Dasselbe Maß hat auf allen Blättern denselben Wert.

## Pakete

| Paket | Blätter |
|---|---|
| PLN-13 | Gemeinsame Zeichenregeln und Ausführungsgrundriss 1:50 |
| PLN-14 | Schnitte und Ansichten 1:50 |
| PLN-15 | Rohbau: Fundamente, Schalung, Durchbrüche und Schlitze |
| PLN-16 | Fenster, Türen, Treppen und Bäder 1:20 |
| PLN-17 | Boden, Decke und Dach mit Aufbauten |
| PLN-18 | Blattaufbau, Legenden, Planliste und Prüfung vor der Ausgabe |
| PLN-19 | Installation: Elektro, Sanitär, Heizung und Lüftung |

Bewehrungs- und Montagepläne bleiben bei PLN-06. Sie bauen auf den Rohbauplänen und den vorhandenen Tragwerksmodulen auf.

## Gemeinsamer Code

PLN-13 legt `src/ausfuehrung/` an und stellt zuerst bereit:

| Datei | Inhalt |
|---|---|
| `stift.rs` | Strichstärken, Stricharten, Schriftgrößen nach Maßstab |
| `schraffur.rs` | Schraffur je Baustoff auf beliebigem Vieleck, Einträge für die Legende |
| `mass.rs` | Maßkette aus Stationen, Schreibweise der Zahlen, Kontrolle der Summe |
| `hoehe.rs` | Höhenkoten roh und fertig, Kürzel je Sprache und Region |
| `oeffnung.rs` | Rohbaumaß, Fertigmaß, Brüstung und Nummer jeder Öffnung |
| `kennung.rs` | Kürzel der Aufbauten, etwa `AW 01`, `IW 02`, `DE 01`, `BO 03`, `DA 01` |

Die übrigen Pakete zeichnen nur mit diesen Funktionen. Jedes hat eine eigene Datei unter `src/ausfuehrung/` und eine Zeile in `BLATTARTEN`.

## Quellen

Die Regeln oben sind eigene Festlegungen aus der Büropraxis. Vor der fachlichen Abnahme sind sie mit den gültigen Normtexten abzugleichen: DIN EN ISO 7519 und DIN 1356-1 für Deutschland, ÖNORM A 6240-2 für Österreich, Anhang I.7 des D.Lgs. 36/2023 für öffentliche Bauten in Italien. Keine Normtexte oder Normtabellen übernehmen.
