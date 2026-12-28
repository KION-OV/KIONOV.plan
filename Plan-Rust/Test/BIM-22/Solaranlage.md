# BIM-22 · Solaranlage auf dem Dach

Stand 27. Dezember 2026

## Plan

### Umfang

- Modulfelder auf einer Dachfläche des Dachmodells ([BIM-13](../BIM-13/Dach.md)). Photovoltaik und Solarthermie sind eigene Arten.
- Auf geneigten Dächern liegen die Module parallel zur Dachfläche. Auf Flachdächern bis 5° stehen sie aufgeständert, entweder in Reihen nach einer Seite oder als Ost-West-Doppelreihen Rücken an Rücken. Bei Reihen nach einer Seite folgt der Abstand aus dem eingegebenen Sonnenhöhenwinkel und dem Gefälle des Dachs, bei Doppelreihen aus der eingegebenen Gasse.
- Dachrand, Attika, First, Grat, Kehle, Ortgang, Gauben und Abläufe bleiben mit den eingetragenen Abständen frei.
- Ergebnisse je Feld sind Modulzahl, Modulfläche, belegte Dachfläche, Neigung, Ausrichtung, installierte Leistung und Eigenlast. Leistung und Eigenlast erscheinen nur mit belegten Moduldaten.
- Dachaufsicht, 3D, Mengen und die Angaben für das Tragwerk zeigen denselben Stand.
- Schatten und Stränge werden geprüft, IFC, Tragwerk und BUILDINGPHYSICS erhalten die Anlage.

Nicht enthalten sind Ertrag, Leitungen, Schutzorgane, Einspeisung und Nachweise. Den Ertrag rechnet KIONOV.buildingphysics, die Tragfähigkeit das Tragwerk.

### Datenmodell

| Angabe | Inhalt | Quelle |
|---|---|---|
| Modul | Name, Art, Breite, Länge, Dicke, Leistung, Masse, Aperturfläche, elektrische Kennwerte | Pflicht, ein Datenblatt je Modul. Alles außer Name, Art, Breite und Länge darf offen bleiben. |
| Feld | Dach, Dachfläche, Modul, Hoch- oder Querformat, Fuge, Aufstellung | Entwurfsangaben ohne Quelle |
| Abstände | Abstand zum Rand der Dachfläche und zu Hindernissen | Pflicht |
| Brandschutz | Abstand zur gewählten Dachkante | Ohne Angabe steht der Brandschutzabstand als offen da |
| Unterkonstruktion | Masse je Modul | Ohne Angabe bleibt die Eigenlast des Aufbaus offen |
| Wechselrichter | Spannungs- und Stromgrenzen je MPP-Eingang | Pflicht, ein Datenblatt je Gerät |
| Strang | Feld, Blickrichtung, Module in Reihe, parallele Stränge, Eingang | Entwurfsangaben ohne Quelle |
| Zelltemperaturen | Niedrigste und höchste für die Auslegung | Pflicht. Ohne sie bleibt die Strangprüfung offen |
| Belegung | Nullpunkt des Rasters und besetzte Plätze | Vom Programm berechnet |

Die Belegung wird gespeichert und bei jeder Änderung gegen das aktuelle Dach geprüft. So bleibt ein Feld nach geänderter Neigung oder verschobener Gaube stehen und zeigt, welche Module dort nicht mehr gehen. Neu verlegt wird nur auf Wunsch.

Jede Änderung ist ein Vorgang. Bedienung und KI-Agent verwenden denselben. Er wird zuerst geprüft und dann als ein Schritt übernommen, Strg+Z nimmt ihn zurück. Projekte ohne Solaranlage bleiben in der Datei unverändert.

### Abnahme

1. Satteldach mit Gaube und Flachdach mit Attika, Modulzahl, Flächen und Reihenabstand von Hand gerechnet.
2. Kein Modul ragt in eine Sperrfläche oder über den Rand. Ein zweiter Rechenweg prüft das mit Punkten im Modul.
3. Geänderte Neigung und verschobene Gaube machen betroffene Module sofort ungültig, mit Grund.
4. Bedienung am echten Einstieg in vier Fenstergrößen, Handbedienung und Fachauftrag mit gleichem Ergebnis, jede Änderung rücknehmbar.
5. Alte Projekte öffnen unverändert.
6. Prüfbilder aus dem echten Fenster, selbst angesehen.
7. Ost-West-Aufstellung, Sonnenstand, Reihenschatten und Strangspannungen von Hand gerechnet.
8. Die Übergaben an Tragwerk, IFC und BUILDINGPHYSICS erhalten Summe, Anzahl und Lage der gültigen Module.

## Umsetzung

Der Code liegt in [`src/solar.rs`](../../src/solar.rs) mit [Dachfläche und Sperrflächen](../../src/solar/flaeche.rs), [Belegung und Auswertung](../../src/solar/belegung.rs), [Fachoperation](../../src/solar/vorgang.rs), [Darstellung, Mengen und Lastangaben](../../src/solar/ansicht.rs), [Arbeitsbereich](../../src/solar/fenster.rs) und [Fachauftrag](../../src/solar/fachauftrag.rs). Dazu kommen [Schatten](../../src/solar/schatten.rs), [Stränge](../../src/solar/strang.rs), [Lastübergabe](../../src/solar/last.rs), [Übergabe an BUILDINGPHYSICS](../../src/solar/uebergabe.rs), [IFC](../../src/ifc/solar.rs) und der [Schritt im Lastansatz](../../Tragwerk/src/lastansatz/solar.rs).

- **Einstieg.** Befehl „Solaranlage“ in der Suche, Zeile „Solaranlage …“ im Projektbrowser und Rechtsklick auf das Dach. Der Rechtsklick wählt gleich die getroffene Dachfläche.
- **Belegung.** Das Programm legt ein durchgehendes Raster über die Dachfläche und vergleicht neun Lagen: je Achse unten bündig, mittig und oben bündig. Die Lage mit den meisten Modulen gilt, bei Gleichstand die mittige. Einzelne Module lassen sich in der Aufsicht wählen und weglassen.
- **Abstände.** Sie werden in der geneigten Dachfläche gemessen, auf Dächern bis 5° im Grundriss. Der Brandschutzabstand zählt waagerecht ab der Außenwandflucht der gewählten Dachkante.
- **Reihenabstand.** Für die Modullänge L, die Modulneigung β, die Sonnenhöhe γ und den Anstieg a des Dachs hinter dem Modul gilt: Abstand = (L · sin β + L · cos β · tan γ) / (tan γ + a).
- **Ost-West.** Zwei Reihen stehen Rücken an Rücken, beide Seiten gleich geneigt. Eingegeben werden der Abstand der Oberkanten und die Gasse. Für die Modultiefe t im Grundriss, den Abstand s der Oberkanten und die Gasse g wiederholt sich die Doppelreihe nach 2t + s + g. Halbe Paare entstehen beim Verlegen nicht. Anzahl und Azimut stehen je Seite.
- **Höhere Dächer.** Liegt ein anderes Dach mit höherer Traufe über der Dachfläche, sperrt sein Umriss die Fläche darunter.
- **Schatten.** Geprüft werden drei Tage in Schritten von 15 Minuten: Wintersonnenwende, Tagundnachtgleiche, Sommersonnenwende. Schatten werfen Attika, Gauben, andere Dachflächen, höhere Dächer samt Geschoss darunter, aufgeständerte Reihen aller Felder und die Umgebung im Standortmodell. Je Modul zählen fünf Punkte, sobald die Sonne mindestens 5° hoch und vor dem Modul steht. Die Spalte nennt Module und Stunden mit Schatten und was ihn wirft. Breitengrad und Nordrichtung müssen in der Sonnenanalyse belegt sein, sonst bleibt die Prüfung offen.
- **Stränge.** Leerlaufspannung bei der niedrigsten Zelltemperatur gegen die höchste Eingangsspannung, MPP-Spannung bei Hitze und Kälte gegen den MPP-Bereich, Betriebs- und Kurzschlussstrom je Eingang. Ungleiche Stränge am selben Eingang und Module ohne Strang werden gemeldet. Ab drei parallelen Strängen verweist ein Hinweis auf Rückstrom und Strangsicherung.
- **Prüfung.** Jede Dachänderung nennt in ihrer Meldung Felder, die danach nicht mehr passen. Ungültige Module sind in Aufsicht und 3D rot und zählen in keiner Summe mit.
- **Tragwerk.** Der Lastansatz übernimmt die Eigenlast in den ständigen Lastfall, je lückenloser Modulreihe als Streckenlast auf der tragenden Dachfläche. Sie steht als Herkunft „Solaranlage“ in der Vorschau und gilt wie jeder Lastansatz erst nach der Bestätigung. Fehlt eine Masse, ist die Dachfläche nicht tragend oder ragt eine Reihe über sie hinaus, bleibt das ganze Feld als offener Punkt stehen. Die Liste der Tragwerksangaben zeigt die Werte weiterhin zum Ablesen.
- **IFC.** Jedes gültige Modul ist ein `IfcSolarDevice` in seiner Lage. Je Feld fasst ein `IfcDistributionSystem` Anzahl, Maße, Massen, Leistung oder Aperturfläche und die Quelle zusammen.
- **BUILDINGPHYSICS.** Die Projektion des gespeicherten Plans enthält je Feld und Blickrichtung Anzahl, Neigung, Azimut, Leistung, Moduldaten mit Quelle und die Module als rechteckige Blöcke. BUILDINGPHYSICS liest diesen Teil noch nicht ein.
- **Mengen.** Modulfelder und Stränge erscheinen als Tabellen in vier Sprachen.
- **KI-Agent.** Der Fachauftrag „Solaranlage“ nutzt dieselbe Fachoperation. Fehlende Werte und Quellen benennt er. Ein neuer Wert braucht eine neue Quelle. Vorhandene Quellen verlassen den Rechner nicht.

## Handrechnung

Frei erfundene Prüfwerte: Modul 1000 × 1700 mm, 400 W, 22 kg, Fuge 20 mm. Alle Zahlen sind zusätzlich außerhalb des Programms nachgerechnet.

Satteldach 10 × 8 m, Neigung 3 : 4, Überstand 0,5 m. Eine Dachfläche misst 11 × 5,625 m. Rand 0,30 m, Hindernis 0,20 m. Die Schleppgaube ist 2 m breit und belegt waagerecht 1 bis 3 m ab Außenwand.

| Fall | Sollwert |
|---|---|
| Ohne Gaube, Hochformat | 10 Spalten × 2 Reihen = 20 Module, 34 m² |
| Ohne Gaube, Querformat | 6 × 4 = 24 Module |
| Gaube in der Mitte, Hochformat | 12 Module, 20,4 m², 4,8 kWp, 264 kg = 2,59 kN |
| Mit Unterkonstruktion 4 kg je Modul | 3,06 kN, 0,150 kN/m² |
| Gaube um 3 m verschoben | 6 von 12 Modulen ungültig |
| Ohne Gaube, Neigung auf 15° geändert | Obere Reihe mit 10 Modulen näher als 0,30 m am First |

Flachdach 12 × 8 m mit 2 % Gefälle und Attika, innen 11,28 × 7,28 m. Rand 0,50 m, Querformat, Modulneigung 15°, Sonnenhöhe 20°.

| Fall | Reihenabstand | Module |
|---|---|---|
| Waagerechtes Dach | 1,677 m | nur Formel geprüft |
| Dach steigt hinter den Modulen um 2 % | 1,590 m | 5 × 4 = 20, 34 m², im Grundriss 32,84 m² |
| Dach fällt hinter den Modulen um 2 % | 1,775 m | 5 × 3 = 15 |

Ost-West auf demselben Flachdach: Neigung 10°, Oberkanten 40 mm auseinander, Gasse 0,60 m, Blick nach Ost und West.

| Größe | Sollwert |
|---|---|
| Modultiefe im Grundriss | 1,0 m · cos 10° = 0,985 m |
| Wiederholung der Doppelreihe | 2 · 0,985 + 0,04 + 0,60 = 2,610 m |
| Module | 4 Doppelreihen zu 3 Spalten = 24, je Seite 12 |

Sonnenstand auf 46,5° Nord, mittags: 90° − 46,5° − 23,44° = 20,06° im Winter, 43,5° zur Tagundnachtgleiche, 66,94° im Sommer. Im Winter steht die Sonne bis zum Stundenwinkel 53,5° über 5°, das sind 29 Schritte oder 7,25 h.

Reihenschatten am 21. Dezember für Reihen mit 20° Sonnenhöhe und Blick nach Süden: Der unterste Prüfpunkt liegt 2,5 % über der Vorderkante und wird unter 19,07° verschattet. In der Ebene quer zur Reihe ist das ab dem Stundenwinkel 18,75° der Fall. Vormittags und nachmittags sind es je 10 Schritte, zusammen 5,0 h.

Gaubenschatten auf demselben Satteldach mit 12 Modulen, 46,5° Nord, Blick nach Süden: Ein zweiter Rechenweg vergleicht die Höhe des Sonnenstrahls über der Dachebene mit der Gaube, ohne Dreiecke. Die nächsten Module liegen 1,05 m daneben. Am 21. Dezember trifft kein Schatten einen Prüfpunkt, zur Tagundnachtgleiche sind es 12 Module mit bis zu 2,0 h. Am 21. Juni sind es ebenfalls 12 Module mit 1,75 bis 2,0 h, dort entscheidet ein Zentimeter über den letzten Schritt.

Strang aus 12 Modulen mit 37,0 V Leerlauf und 31,0 V MPP, Temperaturkoeffizienten −0,28 und −0,35 % je K, Zelltemperaturen −10 und 70 °C:

| Größe | Sollwert |
|---|---|
| Leerlauf bei −10 °C | 12 · 37,0 · (1 + 0,0028 · 35) = 487,5 V |
| MPP bei 70 °C | 12 · 31,0 · (1 − 0,0035 · 45) = 313,4 V |
| MPP bei −10 °C | 12 · 31,0 · (1 + 0,0035 · 35) = 417,6 V |

Lastübergabe: 20 Module zu 22 kg mit 4 kg Unterkonstruktion ergeben 20 · 26 · 9,81 / 1000 = 5,10 kN, verteilt auf zwei Streckenlasten von 10,18 m.

## Prüfstand

Stand 27. Dezember 2026, Release-Bau auf diesem Zweig:

| Lauf | Bestanden | Gescheitert | Übersprungen |
|---|---|---|---|
| PLAN | 2.391 | 0 | 71 |
| Tragwerk | 431 | 0 | 13 |
| Tragwerk, Referenzhaus | 5 | 0 | 0 |

Belegt sind damit:

- Modulzahl, Flächen, Leistung und Last am Satteldach mit und ohne Gaube, Reihenabstand, Flachdach mit Attika in drei Ausrichtungen, Ost-West-Aufstellung.
- Zweiter Rechenweg mit 441 Punkten je Modul gegen Rand und Gaube, vier Fälle.
- Sonnenstand, Schatten von Gaube, Modulreihe und höherem Dach. Ein großes Dach bleibt schnell genug für die Bedienung.
- Strangspannungen und Ströme, fehlende Angaben bleiben offen.
- Lastübergabe mit gleicher Summe und Lage. Im Tragwerk landet sie im ständigen Lastfall.
- IFC mit jedem gültigen Modul, nach verschobener Gaube nur noch mit den passenden.
- Übergabe an BUILDINGPHYSICS auf der Seite von PLAN.
- Verschobene Gaube, flachere Neigung und fehlendes Dach in der Fachrechnung.
- Pflicht zur Quelle, offene Werte, Himmelsrichtung nur mit belegter Nordrichtung, Dateiformat und Projekte ohne Solaranlage.
- Fachauftrag: alle Vorgänge mit fehlender Angabe, abgelehnt, veraltet, übernommen und zurückgenommen. Handbedienung und Agent liefern dasselbe Ergebnis. Es lief kein Sprachmodell.

Im ersten Lauf scheiterten vier Tests. Zwei hatten einen falschen Prüfaufbau. In der [IFC-Übersicht](../IFC-09/Schemata.md) fehlten die neuen Zählwerte. Das Antwortschema des Fachauftrags war mit 6.308 Bytes zu groß und liegt jetzt bei 5.558 von 6.000. Der Sollwert für den Gaubenschatten im Winter war geschätzt und ist jetzt nachgerechnet.

### Prüfbilder

Alle 13 Bilder aus [solarbild.rs](../../src/fensterprobe/solarbild.rs) entstanden im echten Fenster bei 1440, 1280, 1024 und 720 px. Aufruf: `kionov-plan.exe --fensterprobe=1440 --pruefab=278`.

Zu sehen sind die Aufsicht mit Gaube und Kollektoren, die Ost-West-Aufstellung mit Doppelreihen, die Schattenstunden je Modul, Stränge mit einer verletzten Grenze, beide Formulare, der erste Schritt ohne Module, die verschobene Gaube mit zwei ungültigen Modulen und drei Ansichten in 3D.

Beim Durchsehen fielen Mängel auf, die behoben sind:

- Der Raumstempel verdeckte die Beschriftung der Kollektoren.
- Der Hinweis auf rote Module stand auch da, wenn es keine gab.
- Der Name der Gaube ragte bei schmalem Fenster über ihren Umriss.
- Der Hinweis zu Schattenzahlen stand auch da, wenn die Module für Zahlen zu klein waren.
- Maß- und Bezugslinien liefen durch die Hinweiszeile unter der Zeichnung.

Bei 720 px bleibt die Aufsicht klein. Zum Arbeiten am Raster braucht es dort den Zoom.

### Belegte Dachflächen

Module halten den Abstand zu Hindernissen auch zu Durchdringungen des Gründachs, Dachfenstern, Lichtkuppeln, Lüftern und Kaminen ein. Wartungswege und der Freiraum um Anschlagpunkte bleiben frei, ohne weiteren Abstand. Kommt ein Einbau oder Weg später dazu, sind betroffene Module ungültig und die Meldung verweist auf die Solaranlage.

## Offen

- Praxistest durch den Nutzer und ein Test mit echtem Sprachmodell stehen aus.
- BUILDINGPHYSICS liest die übergebene Solaranlage noch nicht ein. Das gehört in das dortige Repository. KlimaHaus kennt je Anlage nur eine Ausrichtung, Ost-West braucht dort zwei Anlagen.
- Wind- und Schneelast an der Anlage und der Nachweis der Unterkonstruktion fehlen. Übernommen wird nur die Eigenlast.
- Der Schatten wird an fünf Punkten je Modul und alle 15 Minuten geprüft. Sehr schmale Randschatten können dabei durchfallen. Einen Ertragsverlust nennt das Programm nicht.
- Die Strangprüfung ersetzt keine Elektroplanung. Leitungen, Schutzorgane und Rückstrom sind nicht ausgelegt.
- Das Raster ist je Feld durchgehend. Links und rechts einer Gaube kann es sich nicht getrennt ausrichten, die gefundene Modulzahl ist deshalb nicht immer die größtmögliche.
- Brandschutzabstand nur zu Dachkanten, noch nicht zu Brandwänden innerhalb des Dachs.
- Der Arbeitsbereich ist wie alle Fachbereiche von PLAN nur deutsch, eine Sprachwahl für die Oberfläche gibt es dort nicht. Mengen gibt es in vier Sprachen.
- Die fachliche Gegenprüfung durch Elektro- und Tragwerksplanung steht aus.

## Berührungspunkte

Einhängezeilen außerhalb von `solar`, mit „BIM-22“ markiert: `agent/fachauftraege.rs`, `analyse.rs`, `analyse/bauphysik.rs`, `app.rs`, `arbeitsplatz.rs`, `baukoerper/dach.rs`, `baukoerper/dach/vorgang.rs`, `bedienung.rs`, `dateien.rs`, `detail.rs`, `einstieg.rs`, `fensterprobe.rs`, `fensterprobe/fachbild.rs`, `flaeche.rs`, `ifc.rs`, `journal/ausstattung.rs`, `kontext.rs`, `main.rs`, `mengen.rs`, `modellkern.rs`, `rahmen/browser.rs`, `raum.rs`, `raum/fenster.rs`, `tragangaben/liste.rs`. Im Tragwerk: `lib.rs`, `lastansatz.rs`, `lastansatz/ablauf.rs`, `lastansatz/vorschau.rs`, `lauf.rs`, `plan.rs`.

Beim Zusammenführen zu beachten:

- `tragwerk::Abbild` hat das neue Feld `solar`. Jede Stelle, die ein `Abbild` von Hand anlegt, braucht `solar: vec![]`.
- `fensterprobe.rs`: Die Solarbilder sind die letzten vor „Erststart“. Neue Bilder eines anderen Pakets verschieben die Konstante `SOLARBILD`.
- `ifc_schema/inhalt.rs`, `ifc_schema/tabelle.rs` und [Schemata.md](../IFC-09/Schemata.md) gehören zusammen. Die Summen in der Übersicht zählen mit.
- Bekommt `Ablauf` ein weiteres Feld, etwa den Durchmesser aus BIM-23, muss `ablauf()` in `solar/tests/nachtrag.rs` es ebenfalls setzen.
- Ein Gründach unter Modulen ist hier nicht enthalten. Beim gemeinsamen Dach die Lasten beider Pakete zusammen prüfen: Begrünung als Flächenlast, Module als Streckenlast.
