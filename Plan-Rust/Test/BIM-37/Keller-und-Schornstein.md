# BIM-37 · Keller und Schornstein

Stand 28. Dezember 2026

## Plan

### Umfang

- **Keller:** Bauwerksabdichtung an Bodenplatte und Wänden als zusammenhängende Fläche, mit Art, Anschluss Boden an Wand, Sockelhöhe, Durchdringungen und Schutzschicht. Dazu Drainage und Lichtschächte am Kellerfenster. Unterbrechungen werden gemeldet.
- **Schornstein:** ein durchgehender Zug vom Fuß bis über Dach mit Querschnitt, Schalen, Reinigungsöffnungen und Höhe über Dach. Decken, Dachplatte und Dachaufbau werden ausgespart.
- **Feuerstätte:** Ofen oder Kamin als Bauteil mit Rauchrohr zum Zug, ohne Heizrechnung.

Nicht enthalten sind Nachweise zu Abdichtung, Entwässerung, Brandschutz, Abgasführung, Wärme und Tragwerk.

### Datenmodell

Gespeichert werden nur Angaben. Lage, Höhen, Längen, Flächen und Öffnungen folgen aus dem Modell und laufen bei jeder Änderung mit.

| Angabe | Quelle |
|---|---|
| Wassereinwirkung aus dem Baugrund | Pflicht. Ohne sie bleibt die Eignung offen. |
| Sockelhöhe der Abdichtung über Gelände | Pflicht, sonst offen |
| Abstand des Zugs zu Holz | Pflicht, sonst offen |
| Maße von Lichtschacht, Zug, Schalen und Feuerstätte | Entwurfsangabe |
| Spalt zwischen Zug und massiver Decke | Entwurfsangabe |

Projekte ohne diese Bauteile bleiben in der Datei unverändert. Ein Kamin aus [BIM-24](../BIM-24/Dacheinbau.md) bleibt lesbar und ohne Zug wie bisher bearbeitbar.

### Abnahme

Keller 10 × 8 m am Hang mit zwei Lichtschächten und einem Schornstein durch zwei Decken und das Satteldach. Geprüft werden Abdichtungsfläche, Lichtschachtmaße, Zuglänge und Aussparungen gegen die Handrechnung, danach ein tieferer Keller, Zurücknehmen und erneutes Öffnen.

## Umsetzung

Der Keller liegt in [`src/keller.rs`](../../src/keller.rs), der Schornstein in [`src/schornstein.rs`](../../src/schornstein.rs). Beide haben eigene Dateien für Rechnung, Darstellung, Arbeitsbereich, Fachauftrag und Tests, dazu [IFC Keller](../../src/ifc/keller.rs) und [IFC Schornstein](../../src/ifc/schornstein.rs). Den Arbeitsbereich mit Grundriss, Maske und Vorschau teilen sie sich in [`src/werkbereich.rs`](../../src/werkbereich.rs).

- **Einstieg.** Suche und Projektbrowser öffnen die Arbeitsbereiche „Keller“ und „Schornstein“.
- **Hanggelände.** Je Wandstück rechnet das Programm, welcher Teil im Erdreich liegt. Vor einem Lichtschacht berührt die Wand kein Erdreich.
- **Deckenöffnungen.** Der Zug öffnet Geschossplatten, Dachplatte und mehrschichtige Decken. Die Öffnung ist Außenmaß und Spalt. Schneidet er eine Decke mit Holz, gilt der Abstand zu Holz.
- **Dachöffnung.** Der Zug führt eine Dachdurchdringung nach den Regeln aus BIM-24. Die Öffnung ist Außenmaß und Abstand zu Holz und schneidet alle Schichten des Dachaufbaus.
- **Vorhandener Kamin.** Steht am selben Ort ein Kamin aus BIM-24, übernimmt ihn der Zug. Am Dach ist er danach nur sichtbar. Wird der Zug entfernt, kommt der Kamin mit seinen alten Angaben zurück.
- **Oberkante.** Sie folgt der Dachfläche an der Zugmitte und der Höhe über Dach. Ohne Dachmodell endet der Zug über der Dachplatte und der Dachanschluss bleibt offen.
- **Meldungen.** Offene Angaben und Mängel stehen am Bauteil. Entsteht ein Mangel durch eine andere Änderung am Modell, erscheint er sofort als Meldung.
- **Mengen.** Zeilen je Bauteil und Schale mit dauerhafter Kennung wie `ZU-01-S2`, Einheit und Baustoff. Die Dachplatte wird netto gerechnet.
- **IFC.** Zug als IfcChimney, Feuerstätte mit Rauchrohr als IfcBuildingElementProxy, Öffnungen als IfcOpeningElement.
- **KI-Agent.** Je ein Fachauftrag für Keller und Schornstein mit derselben Fachoperation wie von Hand. Fehlende Werte und Quellen benennt er. Vorhandene Quellen verlassen den Rechner nicht.

## Handrechnung

Vor dem ersten Vergleich festgelegt, mit frei gewählten Prüfwerten: [Keller](Handrechnung-Keller.md) und [Schornstein](Handrechnung-Schornstein.md).

| Fall | Sollwert |
|---|---|
| Wandabdichtung ohne Fenster | 70,80 m² |
| Abdichtung mit Bodenplatte | 150,80 m² |
| Erdberührte Wandfläche netto | 58,26 m² |
| Lichtschacht | 1,20 × 0,60 m, 1,10 m tief |
| Drainage | 40,00 m, Tiefpunkt −3,05 m |
| Zuglänge | 9,075 m, von −2,600 bis 6,475 m |
| Öffnung je Decke | 0,2304 m² |
| Öffnung im Dach | 0,3645 m² in der Dachebene |
| Rauchrohr | 1,28 m |
| Keller 0,30 m tiefer | Wandabdichtung 81,60 m², Lichtschacht 1,40 m tief, Zug 9,375 m |
| Dach 0,50 m höher | Zug 9,575 m, Öffnungen unverändert |

## Prüfstand

Stand 28. Dezember 2026, Arbeitszweig mit dem gemeinsamen Stand e61e2c0.

- **Keller:** Tests und App ließen sich vor dem Zusammenführen übersetzen. Die Tests sind noch nicht ausgeführt.
- **Schornstein:** Noch nicht übersetzt und nicht ausgeführt. Das geschieht im gemeinsamen Prüflauf.
- **Zusammengeführter Stand:** Nur gelesen, noch nicht übersetzt.

Geschrieben sind 17 Tests zum Keller, 20 zum Schornstein, zwei zur gemeinsamen Maske und zwei zu den Prüfbildern. Sie decken Handrechnung, Speichern und Öffnen, Zurücknehmen, alte Projekte, Meldungen, Mengen, Schnitt, IFC in beiden Fassungen, Fachaufträge und die Bedienung mit der Maus in vier Fenstergrößen ab.

### Bilder

Die Prüfbilder sind vorbereitet, aber noch nicht aufgenommen und nicht angesehen.

| Bild | Zu sehen |
|---|---|
| Keller-Uebersicht | Arbeitsbereich mit allen Kellerbauteilen |
| Keller-Lichtschacht | Maske eines Lichtschachts |
| Keller-Unterbrechung | Gemeldete Unterbrechung der Abdichtung |
| Keller-Grundriss, Keller-Schnitt, Keller-3D | Dieselben Bauteile in den Ansichten |
| Keller-tiefer | Keller mit größerer lichter Höhe |
| Schornstein-Uebersicht | Zug und Ofen mit Kennwerten |
| Schornstein-Maske | Angaben des Zugs mit Vorschau |
| Schornstein-Mangel | Zug neben dem First ohne gültige Dachöffnung |
| Schornstein-Grundriss, Schornstein-Schnitt, Schornstein-3D | Zug durch zwei Decken und Dach |

## Offen

- Die Tests und Prüfbilder laufen erst im gemeinsamen Prüflauf. Bis dahin ist kein Sollwert mit dem Programm verglichen.
- Reicht der Zug über First, Kehle oder Dachrand, entsteht keine Dachöffnung. Das Programm meldet den Mangel. Diese Grenze stammt aus BIM-24.
- Einzelne Sparren und Wechsel sind nicht im Modell. Ausgespart wird der Dachaufbau mit seiner Sparrenlage.
- Mehrzügige Schornsteine, Formstücke, Abdeckung und Verwahrung fehlen.
- Der Zug verkleinert die Raumfläche noch nicht.
- Ein Haus mit Schornstein oder Feuerstätte lässt sich kopieren, aber nicht spiegeln. Die Kellerabdichtung fehlt im Spiegelbild und wird in der Vorschau genannt.
- Öffnungen in mehrschichtigen Decken fehlen in der IFC-Datei.
- Der Arbeitsbereich ist nur deutsch. Die Mengentabelle gibt es in vier Sprachen.
- Praxistest, Fachabnahme und das Öffnen der IFC-Dateien in einem anderen Programm stehen aus.

## Berührungspunkte

Einhängezeilen, mit „BIM-37“ markiert: `agent/fachauftraege.rs`, `app.rs`, `arbeitsplatz.rs`, `baukoerper/dach.rs`, `baukoerper/dach/auswechslung.rs`, `baukoerper/dach/umriss.rs`, `bedienung.rs`, `brandschutz/grenze.rs`, `dateien.rs`, `detail.rs`, `einstieg.rs`, `erschliessung.rs`, `fensterprobe.rs`, `fensterprobe/fachbild.rs`, `flaeche.rs`, `gelaende/erdarbeit.rs`, `gelaende/erdarbeit/profil.rs`, `hausgruppe/kopie.rs`, `ifc.rs`, `ifc/erschliessung.rs`, `ifc_schema/inhalt.rs`, `ifc_schema/tabelle.rs`, `journal/ausstattung.rs`, `main.rs`, `mengen.rs`, `planblatt.rs`, `platte/decke/auftrag.rs`, `rahmen/browser.rs`, `raum.rs`, `raum/fenster.rs`, `schnittbild.rs`, `stapel.rs`, `stufen.rs`, `teilgeschoss/platte.rs`.

Beim Zusammenführen zu beachten:

- `dacheinbau/pruefung.rs`: `auswerten`, `oeffnen`, `abzug` und `umrisse` kennen jetzt auch die Durchführungen der Schornsteine. `Stand.gefuehrt` kennzeichnet sie. Ob es Einbauten gibt, sagt `dacheinbau::leer`.
- `teilgeschoss/platte.rs`: `loecher` liefert auch Schornsteine. Die Zahl der Geschosse steht für die Dachplatte.
- `dacheinbau/platte.rs`: `ringe`, `strecken` und `abzug` enthalten eigene Einbauten und Schornsteine. 3D, Schnitt, Mengen, Umbauregister und IFC lesen nur diese Stelle. `loecher` nennt allein die eigenen Einbauten, ein geführter Kamin zählt damit einmal.
- `ifc.rs`: `inhalt` rechnet Keller und Schornstein je Haus neu.
- `agent/fachauftraege/tests.rs` zählt 45 Fachaufträge.
- `raum/fenster/tests.rs`: Die Liste der Szenenfelder hat 20 Einträge.
- `fensterprobe.rs`: Die Bilder von Keller und Schornstein stehen vor den Referenzgebäuden.
- `ifc_schema/inhalt.rs`, `ifc_schema/tabelle.rs` und `Test/IFC-09/Schemata.md` gehören zusammen.
