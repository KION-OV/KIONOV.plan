# BIM-42 · Hallen und Tiefgaragen

Stand 28. Dezember 2026.

## Umfang

- **Halle.** Rahmen aus zwei Stützen und einem Binder, als Reihe mit gleichem Achsabstand, dazu Giebelstützen. Stützen und Binder stehen als normale Bauteile im Tragwerk.
- **Wand und Dach.** Sandwichpaneele, Trapezblech, Wandtafeln und Hohldielen mit Baubreite, größter Plattenlänge, Fuge und Verlegung. Das Programm teilt die Flächen, setzt Stöße auf Stützen und Binder und schneidet die Platten an Toren und Fenstern zu.
- **Stückliste.** Gleiche Teile stehen in einer Zeile mit Maßen, Stückzahl, Fläche, Beton und Masse. Längsfugen und Stöße stehen in Metern in der Mengentabelle.
- **Tiefgarage.** Stellplatzreihen, Fahrgassen und Stützenreihen im Geschoss, eine vorhandene Rampe als Zufahrt und die lichte Höhe unter Decke, Unterzug und Leitungen.
- **Meldungen.** Steht eine Stütze oder Wand im Stellplatz oder in der Fahrgasse, nennt PLAN das Hindernis, die freie Breite und das nötige Maß zum Versetzen.

Bemessen wird hier nichts. Mindestbreiten, lichte Höhe, Flächengewicht des Trapezblechs und Hohlraumanteil der Hohldielen brauchen Quelle und Stand. Fehlen sie, stehen sie als offene Projektvorgabe da und abhängige Mengen als „offen“. Ohne Mindestbreite vergleicht die Prüfung mit dem geplanten Maß. Startwerte im Formular sind Vorschläge und so beschriftet.

## Umsetzung

Der Code liegt in [`src/halle.rs`](../../src/halle.rs) mit [Plattenteilung](../../src/halle/huelle.rs), [Tragwerk](../../src/halle/tragwerk.rs), [Tiefgarage](../../src/halle/garage.rs), [Befunden](../../src/halle/befund.rs), [Fachoperation](../../src/halle/auftrag.rs), [Mengen](../../src/halle/mengen.rs), [Darstellung](../../src/halle/ansicht.rs), [Arbeitsbereich](../../src/halle/fenster.rs), [Fachaufträgen](../../src/halle/fachauftrag.rs) und [IFC-Ausgabe](../../src/ifc/halle.rs).

- **Einstieg.** Befehl „Hallen und Tiefgaragen“ in der Suche, Zeile im Projektbrowser und Rechtsklick im Grundriss, dort auch direkt am Bauteil.
- **Stellplatz und Fahrgasse.** Beide stehen in [`src/stellplatz.rs`](../../src/stellplatz.rs) ohne Bezug zu Gebäude oder Gelände. Die Prüfung bekommt ein Rechteck und die Umrisse der Hindernisse und nennt den breitesten durchgehend freien Streifen. Stellplätze im Freien (LAND-08) können sie unverändert nutzen. Schleppkurven rechnet sie nicht.
- **Achsen.** Die Achsfolge kennt heute nur Anzahl und Abstand. Eine Bindung an Gebäudeachsen (BIM-33) kommt als weitere Variante dazu, vorhandene Dateien bleiben lesbar.
- **Geführte Teile.** Stützen und Binder behalten bei jeder Änderung ihre Kennung. Ein geänderter Rahmenabstand verschiebt sie. Weicht das Tragwerk nach einem Eingriff von den Angaben ab, steht das als offener Punkt da und „Nachführen“ stellt es her.
- **Binderhöhe.** Der Binder einer Halle darf über der Geschossdecke liegen. Von Hand und über den Tragwerksauftrag bleibt der Abstand unter der Decke wie bisher zwischen 0 und 3 m.
- **Mengen für Preise.** Jede Menge hat eine dauerhafte Kennung, Einheit und Baustoff, etwa `HA-01/dach/flaeche`. Preise schließen dort später an.
- **Neue Geschossordnung.** Hallen und Tiefgaragen ziehen mit ihrem Geschoss um. Steht ein Bauteil im gelöschten Geschoss, lehnt das Programm die Änderung mit Grund ab.
- **IFC.** Jede Wandseite ist ein `IfcWall`, das Dach ein `IfcRoof`, zerlegt in `IfcPlate`, `IfcWall` oder `IfcSlab` je Platte. Stellplätze und Fahrgassen sind `IfcSpace`. Was vereinfacht ist, steht in [Schemata.md](../IFC-09/Schemata.md).
- **KI-Agent.** Zwei Fachaufträge, „Hallen“ und „Tiefgaragen“, nutzen dieselbe Fachoperation wie Formular und Kontextmenü. Fehlende Maße benennen sie. Quellen verlassen den Rechner nicht.
- **Dateien.** Projekte ohne Hallen und Tiefgaragen bleiben unverändert.

## Handrechnung

Alle Maße sind frei gewählt. Die Sollwerte standen vor dem ersten Programmlauf fest.

### Halle 30 × 15 m

Sechs Rahmen im Abstand von 6,00 m, Stützen 0,40 × 0,40 × 6,00 m, Binder 0,30 × 0,90 m, drei Giebelfelder. Wand aus Sandwichpaneelen 12 cm, liegend, Baubreite 1,00 m, Länge bis 6,50 m. Dach aus Trapezblech, Baubreite 1,00 m, Länge bis 12,50 m, Überdeckung 0,20 m. Tor 4,00 × 4,50 m in Giebel 2, 5,70 m vom Rand.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Außenmaß | 30,00 + 0,40 + 0,24 und 15,00 + 0,40 + 0,24 | 30,64 × 15,64 m |
| Wandhöhe | 6,00 + 0,90 | 6,90 m |
| Längswände | 2 · 30,64 · 6,90 | 422,832 m² |
| Giebel | 2 · 15,40 · 6,90 | 212,520 m² |
| Wandfläche ohne Tor | 422,832 + 212,520 − 18,00 | 617,352 m² |
| Wandplatten | 2 · 5 · 7 + 3 · 7 + 25 | 116 Stück |
| davon Regel, Passstück, Ausschnitt | 91 + 24 + 1 | 116 Stück |
| Längsfugen der Wand | 2 · 183,84 + 92,40 + 76,40 | 536,48 m |
| Stöße der Wand | 8 · 6,90 + 4 · 6,90 | 82,80 m |
| Dachfläche | 30,64 · 15,64 | 479,2096 m² |
| Dachbleche | 16 · 3 | 48 Stück |
| Lieferfläche Dach | 479,2096 + 2 · 15,64 · 0,20 | 485,4656 m² |
| Fugen im Dach | 15 · 30,64 und 2 · 15,64 | 459,60 m und 31,28 m |
| Beton der Rahmenstützen | 12 · 0,16 · 6,00 | 11,52 m³ |
| Beton der Giebelstützen | 4 · 0,16 · 6,00 | 3,84 m³ |
| Beton der Binder | 6 · 0,27 · 15,00 | 24,30 m³ |

**Rahmenabstand 5,00 m.** Länge 25,00 m, außen 25,64 m. Wand 2 · 25,64 · 6,90 + 212,52 − 18,00 = 548,352 m², Dach 25,64 · 15,64 = 401,0096 m². Die Stückzahlen bleiben 116 und 48.

### Variante aus Stahlbetonfertigteilen

Wandtafeln 20 cm, stehend, Raster 2,50 m, Fuge 2 cm. Hohldielen 20 cm, Raster 1,20 m, Fuge 2 cm, Länge bis 6,50 m, Hohlraumanteil 45 % als Prüfwert. Außen 30,80 × 15,80 m, ohne Tor.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Wandtafeln | 2 · 13 + 2 · 7 | 40 Stück |
| Fläche der Wandtafeln | 2 · 30,56 · 6,90 + 2 · 15,28 · 6,90 | 632,592 m² |
| Beton der Wandtafeln | 632,592 · 0,20 | 126,5184 m³ |
| Hohldielen | 14 · 5 | 70 Stück |
| Fläche der Hohldielen | 30,72 · 15,54 | 477,3888 m² |
| Beton der Hohldielen | 477,3888 · 0,20 · 0,55 | 52,5128 m³ |
| Fugen im Dach | 13 · 30,80 und 4 · 15,80 | 400,40 m und 63,20 m |

### Tiefgarage

Vier Reihen mit je fünf Stellplätzen 2,50 × 5,00 m beidseits einer 6,00 m breiten Fahrgasse, Untergeschoss 25,30 × 16,00 m im Lichten, Geschoss 2,60 m hoch.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Stellplätze | 4 · 5 | 20 mit 250,00 m² |
| Fahrgasse | 25,30 · 6,00 | 151,80 m² |
| Stellplatz 3 mit Stütze 0,30 m, Mitte 0,15 m vom Rand | 2,50 − 0,30 | 2,20 m frei |
| Fahrgasse mit Stütze zwischen 0,25 und 0,55 m | 6,00 − 0,55 | 5,45 m frei |
| Lichte Höhe unter dem Unterzug | 2,60 − 0,40 | 2,20 m |
| mit 0,10 m für Leitungen | 2,20 − 0,10 | 2,10 m |

Die Stützenreihe zwischen den Stellplatzreihen berührt keinen Platz und erzeugt keine Meldung.

## Abnahme

1. **Halle.** Anlegen, Flächen und Stückzahlen vergleichen, Rahmenabstand auf 5,00 m ändern, zurücknehmen, wiederholen, speichern und erneut öffnen.
2. **Tiefgarage.** 20 Stellplätze ohne Meldung anlegen, dann die Stütze an Stellplatz 3 setzen. Erwartet wird genau eine Meldung: „Stellplatz 3 wird durch S-03 zu schmal, es bleiben 2,20 m. Geplant sind 2,50 m, die Mindestbreite ist noch offen. Hindernis um 0,30 m versetzen oder den Stellplatz verschieben“.

Die Tests liegen in [`src/halle/tests.rs`](../../src/halle/tests.rs), dazu [Bedienung](../../src/halle/tests/bedienung.rs) mit echten Eingabeereignissen in vier Fenstergrößen und [Fachaufträge](../../src/halle/tests/agent.rs) ohne Sprachmodell.

## Prüfstand

Im ersten gemeinsamen Prüflauf vom 28. Dezember 2026 bestanden 31 von 32 Tests zu diesem Paket, darunter alle mit Handrechnung.

`jede_operation_mit_fehlender_angabe` schlug fehl. Der Test legte eine zweite Tiefgarage genau auf TG-01, PLAN lehnte die doppelten Stützen zu Recht ab. Die zweite Garage liegt im Test jetzt im Erdgeschoss. Programm und Sollwerte sind unverändert. Die Wiederholung im nächsten gemeinsamen Prüflauf steht aus.

Die Fensterprobe enthält acht neue Bilder: Übersicht, Formular der Halle, Engstelle, Formular der Tiefgarage, Grundriss der Halle, Grundriss der Tiefgarage, Schnitt und 3D. Sie sind vorbereitet und noch nicht angesehen.

## Offen

- **Dachform.** Das Dach ist flach. Gefälle, Attika, Rinne und Dachöffnungen fehlen.
- **Hülle als Gebäude.** Hallenwände bilden noch keinen Raum. Energie, Räume und Türen kennen sie nicht, Tore sind Öffnungen ohne Bauteil.
- **Hallenrahmen in der Ansicht.** Die Ansicht zeigt die Platten. Eine Halle ohne Wandaufbau bleibt dort leer, weil die Ansicht Stützen und Träger generell nicht zeichnet.
- **Fertigteile.** Konsolen, Auflager, Transportanker und Bewehrung fehlen. Die Binderlänge zählt von Achse zu Achse.
- **Trapezblech.** Schnitt, 3D und IFC zeigen einen glatten Körper in Profilhöhe.
- **Stellplätze.** Schräge Aufstellung zur Gasse, Stellplätze mit besonderen Anforderungen und Schleppkurven fehlen.
- **Zufahrt.** Die Rampe wird zugeordnet und auf das Geschoss geprüft. Ihr Anschluss an die Fahrgasse und die Höhe über der Rampe fehlen.
- **Bodenplatte und Fundamente.** Sie entstehen mit den vorhandenen Werkzeugen und folgen der Halle nicht.
- **Gebäudeachsen.** Die Bindung folgt nach BIM-33.
- **DXF.** Platten und Stellplätze fehlen in der Ausgabe.
- **Abnahme.** Fachliche Prüfung und Praxistest mit einem echten Projekt stehen aus.
