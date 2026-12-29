# BIM-16 Treppenwerkzeug

Stand 2026-12-19, Nachträge 3D, Schnitt, Mengen, Mindestauftritt und Teilgeschoss · Paket BIM-16 Vertikale Erschließung · Arbeitsweise laut Koordination direkt auf `main`, nicht gepusht.

Rampen, Schächte und Aufzüge stehen seit dem 26. Dezember 2026 im Bericht [Erschliessung.md](Erschliessung.md).

## Was neu ist

Die Palette „Treppe“ (Taste G) startet ein echtes Zeichenwerkzeug im Grundriss. Alle Änderungen laufen über eine Fachoperation, die auch ein Agent als JSON schicken kann. Der Code liegt unter [`src/treppe.rs`](../../src/treppe.rs) und [`src/treppe/`](../../src/treppe/).

- **Zeichnen.** Die Lauflinie wird vom Antritt zum Austritt gezogen. Am Zeiger lassen sich Länge, Breite und Steigungszahl eintippen, Tab wechselt das Feld und Enter übernimmt. Steigung und Auftritt folgen aus der Geschosshöhe und der Schrittmaßregel 2h + a ≈ 63 cm. Die Regel ist einstellbar, Zielsteigung 17,5 cm. In der Nähe der Regellänge rastet der Zug auf diese Länge ein, mit einem Fangbereich von 15 cm. Die Infoleiste zeigt Steigungen, Steigung, Auftritt, Schrittmaß und Kopfhöhe live an. Ein Rechtsklick beendet den laufenden Zug, Esc beendet das Werkzeug.
- **Formen.** Gerade, L mit Podest, U mit Podest, viertel- und halbgewendelt. Die Form wird in der Infoleiste oder mit der Leertaste gewählt. Bei Formen mit Knick werden Antritt, Knickpunkt und Austrittsrichtung geklickt. Die Lauflinie ist ein rechtwinkliger Polygonzug, die Wangen sind Gehrungsversätze davon. Ein Podest zählt als ein Auftritt. Wendelstufen sind Keile von der inneren Ecke zur äußeren Wange.
- **Deckenöffnung.** Die Öffnung in der Decke darüber entsteht automatisch über die öffentliche Deckenschnittstelle `platte::decke::Auftrag::{Oeffnung, OeffnungEntfernen}`. Sie heißt „Treppe EG → OG“. `oeffnung::einpassen` verlängert die überdeckte Lauflänge, bis die Kopfhöhe von 2,10 m unter Platte und Decken erreicht ist. Ändert sich eine Decke, prüft `treppen_nachpruefen` alle Treppen neu und meldet unterschrittene Kopfhöhen und fehlende Öffnungen. Das Rechtsklickmenü bietet dafür „Öffnung nachführen“ an.
- **Geländer.** Wählbar sind kein, ein- oder beidseitiges Geländer mit einer Höhe von 0,3 bis 2,0 m. Seiten, an denen eine Wandfläche anliegt (Toleranz 6 cm), bleiben frei. Einseitig bedeutet die freie Außenseite.
- **Rechtsklickmenü** auf einer Treppe mit den Einträgen Form, Breite, Lauf umkehren, Geländer, Bauart und Öffnung nachführen.
- **Typwahl.** Die drei Treppentypen sind Massiv (Laufplatte 18 cm), Holz (Wange 5 cm) und Stahl mit Belag (4 cm). Sie stehen als Typleiste im Treppenwerkzeug zur Verfügung, die Bauart lässt sich auch nachträglich im Menü ändern.
- **Grundriss nach DIN 1356-1.** Die Stufen werden als Polygone gezeichnet, das Podest farbig abgesetzt. Die Schnittlinie liegt als Zickzack bei etwa 1,0 m über dem Antritt, die Stufen darüber sind gestrichelt. Die Lauflinie beginnt mit einem Kreis am Antritt und endet mit einem Pfeil am Austritt. Dazu kommen Geländerlinien und die Öffnungskontur.
- **Mengen.** `Stair::mengen(h)` liefert Steigungen, Auftritte, Podeste, Lauflinienlänge, Tritt- und Podestfläche, Geländerlänge und das Volumen (Laufplatte und Stufenkeile bei Massivtreppen, sonst Wangen und Stufen). Die Mengenliste hat dafür die Tabelle „Treppen“ mit einer Zeile je Treppe: Ebene, Form und Bauart, Steigungen × Steigung / Auftritt in mm, Auftritte / Podeste, Lauflinie, Tritt- und Podestfläche, Geländer und Volumen. Ohne Treppe entfällt die Tabelle, die übrigen Listen bleiben unverändert.
- **3D für Formtreppen.** L-, U- und gewendelte Treppen folgen der echten Lauflinie ([`raum.rs`](../../src/raum.rs) `form_stairs`). Trittflächen und Podest sind Prismen über den Stufenflächen, das Podest mit der Plattendicke der Bauart. Setzstufen stehen an jeder Vorderkante, die letzte reicht bis zur Oberkante des Austritts. Die Wangen laufen beidseits entlang der Seitenzüge und steigen je Auftritt um eine Steigung, die Unterkante wird am Fußboden abgeschnitten. Gewendelte Treppen haben in der Innenecke einen Pfosten, weil sich die Keilstufen dort treffen. Gerade Treppen und alte Projekte laufen unverändert durch den bisherigen Code.
- **Mindestauftritt nach DIN 18065.** Für viertel- und halbgewendelte Treppen wird der Auftritt an der schmalsten Stelle der Innenseite geprüft (`Stair::innenauftritt`, `auftritt_unterschritten`). Der Grenzwert folgt der Gebäudeart (`form::Nutzung`): 5 cm in Wohngebäuden mit höchstens zwei Wohnungen, sonst 10 cm. Die Typleiste des Werkzeugs zeigt „innen … cm“, rot bei Unterschreitung. Die Treppenbefunde führen das Feld `innenauftritt_mm`, die Meldung nach jedem Treppenauftrag nennt den Wert und den Weg „Rechtsklick › Stufen verziehen“.
- **Verzogene Stufen.** „Stufen verziehen“ (Rechtsklick, Typleiste oder Auftrag `verziehen`) verteilt die Stufenkanten im Wendelbereich gleichmäßig über die Innenwange, statt sie in der Innenecke zusammenlaufen zu lassen. Die Lauflinie behält ihr Auftrittsmaß. Der verzogene Bereich wächst, bis Mindestauftritt plus 3 cm erreicht sind oder ein Lauf endet. Bei halbgewendelten Treppen umfasst er beide Wendungen und das Auge. Die Gebäudeart wählt man im Menü „Mindestauftritt“ oder mit dem Auftrag `nutzung`. Ein Wechsel auf eine Podestform setzt das Verziehen zurück.
- **Podestwange waagrecht.** In 3D läuft die Wange am Podest waagrecht, eine Steigung über dem Podest, und schließt am nächsten Lauf an.
- **Treppe endet auf einem Teilgeschoss (BIM-11).** `Art::ziel` (`form::Ziel { teil, hoehe }`) hält Halbebene und Steighöhe. `Stair::height` liefert dann diese Höhe, 3D und Schnitt bauen bis dorthin. Gesetzt wird das Ziel über den Auftrag `ziel` oder Rechtsklick › „Endet auf“. Die Schnittstelle `teilgeschoss::treppenziel` liefert Höhe und Kontur, der Austritt muss in der Kontur liegen. Die Steigungszahl folgt der neuen Höhe bei einer Zielsteigung von 17,5 cm. Ändert sich die Halbebene oder fehlt sie, melden die Treppenbefunde das, Rechtsklick › „Ziel nachführen“ übernimmt die neue Höhe.
- **Werkzeugstart.** `treppe_starten` beendet die anderen Werkzeuge nicht mehr selbst. Das macht seit UX-05 `Plan::tool()` über `pan_werkzeuge_beenden()`, jetzt auch für die Stütze.
- **Schnitt durch Formtreppen.** [`schnittbild.rs`](../../src/schnittbild.rs) `form_steps` verschneidet jede Stufenfläche, auch Keilstufen, mit der Schnittlinie. Die Lage im Auftritt ergibt sich aus den Abständen zu Vorder- und Hinterkante. Läufe zeigen Laufplatte und Setzstufe wie bei der geraden Treppe. Das Podest erscheint als waagrechte Platte mit Belag. Gerade Treppen bleiben unverändert.
- **Läufe hinter der Schnittebene.** [`treppenansicht.rs`](../../src/schnittbild/treppenansicht.rs) zeichnet Stufen, Podeste und Laufplatten hinter der Schnittlinie in hellerer Farbe und dünnerer Linie. Jede Stufe wird an jeder Stelle mit Wänden, Schachtwänden, Geschossplatten und mehrschichtigen Decken verglichen, die näher an der Schnittebene liegen. Was sie verdecken, entfällt. Über eine niedrige Wand oder durch eine Deckenöffnung bleibt der übrige Teil sichtbar. Türen und Fenster gelten wie bisher als geschlossen. Gespeichert wird nichts, Fachoperationen und Dateien ändern sich nicht.

### Handrechnung zur Ansicht

Frei erfundenes Prüfhaus mit 3,00 m Geschosshöhe und 0,30 m Decke. Gerade Treppe mit 18 Steigungen, Auftritt 0,24 m, Beginn bei x 3,00. Die Laufplatte liegt 0,10 m unter der Stufenlinie.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Sichtfläche einer Stufe | 0,24 · (0,16667 / 2 + 0,10) | 0,044 m² |
| Erste Stufe, Laufplatte endet am Boden | 0,24 · (0,16667 + 0,10) / 2 | 0,032 m² |
| Letzte Stufe unter der Decke bei 2,70 m | 0,8 · 0,24 · 0,13333 / 2 | 0,0128 m² |
| Ganzer Lauf | 0,032 + 15 · 0,044 + 0,0128 | 0,7048 m² |
| Stufe 5 neben einer Wand ab x 4,00, davon 4 cm frei | 0,24 · 0,0421296 | 0,0101 m² |
| Stufe 13 neben derselben Wand bis x 6,00, davon 12 cm frei | 0,24 · (0,13333 − 0,0625) | 0,017 m² |
| Stufe 7 über einer 1,00 m hohen Brüstung | 0,24 · (0,6 · 0,16667 + 0,4 · 0,13333) | 0,0368 m² |
| Sichtbares Ende des Laufs unter der Decke | 3,00 + (16 + 0,8) · 0,24 | x 7,032 |
| U-Treppe, letzte Stufe über einer 2,70 m hohen Wand im Treppenauge | 0,28 · (15 · 0,1875 − 2,70) − 0,28 / 15 · 0,0125 / 2 | 0,0314 m² |
| U-Treppe, dieselbe Wand 3,00 m hoch | 2,8125 < 3,00 | nichts sichtbar |

Korrektur vom 29. Dezember 2026 nach dem ersten gemeinsamen Testlauf. Zwei Sollwerte waren falsch gerechnet:

- **Ende des Laufs.** Bisher galt x 7,08, das Ende der letzten Stufe. Die Decke bei 2,70 m verdeckt aber deren letzte 0,2 Auftritte. Die Fläche von 0,0128 m² war schon mit 0,8 Auftritten gerechnet, nur das Ende nicht.
- **U-Treppe.** Bisher galt der zweite Lauf hinter einer 2,70 m hohen Wand als ganz verdeckt. Seine letzte Stufe reicht bis 2,8125 m und steht in der Deckenöffnung. Der Streifen über der Wand bleibt deshalb sichtbar.

### Fachoperation

```rust
crate::treppe::auftrag::Auftrag::{
    Setzen { treppe }, Entfernen { geschoss }, Form { geschoss, form, links },
    Breite { geschoss, breite }, Umkehren { geschoss },
    Gelaender { geschoss, gelaender }, Bauart { geschoss, bauart },
    Oeffnung { geschoss, kopfhoehe },        // Standard 2,10 m
}
Auftrag::anwenden(&Book, &Doc) -> Result<(Book, String)>   // rein, prüft den Endstand
Auftrag::ausfuehren(&mut Plan)                              // ein Verlaufsschritt, Strg+Z
```

Das JSON ist nach `auftrag` getaggt, etwa `{"auftrag":"Form","geschoss":0,"form":"LPodest","links":false}`.

### Dateiformat

`Stair` hat ein neues optionales Feld `art` mit Form, Knickpunkten, Geländer und Bauart. Eine gerade Treppe ohne Geländer in Massivbauweise schreibt das Feld nicht. Bestehende H1-Projekte bleiben damit lesbar und werden byte-gleich gespeichert. Der Test `gerade_treppe_bleibt_unveraendert_und_byte_gleich` prüft das.

## Abnahmefälle

Beispielhaus mit 2,80 m Geschosshöhe, synthetische Daten.

| Prüfung | Ergebnis |
|---|---|
| L-Treppe mit Podest über ein Geschoss | Gültig, ein Podest, Steigungssumme gleich Geschosshöhe, Schrittmaß in der Regel |
| U-Treppe, Rechts- und Linkswendung | Beide Wendungen gültig, Austritt gegenläufig zum Antritt |
| Gewendelte Treppen | Keilstufen ohne Lücke, Summe der Stufenflächen gleich der Laufläche |
| Kopfhöhe nach Deckenänderung | Neue Decke tiefer gelegt, Befund meldet weniger als 2,10 m. „Öffnung nachführen“ verlängert die Öffnung, danach mindestens 2,10 m |
| Form und Breite wechseln | Antritt bleibt, Öffnung folgt |
| Geländer | Nur an freien Seiten, einseitig auf der freien Außenseite |
| Rücknahme | Jede Fachoperation ist ein Verlaufsschritt, Strg+Z stellt Treppe und Deckenöffnung wieder her |
| Speichern und Wiederöffnen | L-Treppe mit Geländer und Holzbauart unverändert nach dem Laden |
| Ungültige Formen | Schräger Knick, falsche Knickzahl und zu kurzer zweiter Lauf werden abgelehnt |
| Gerade Bestandstreppe | Datei byte-gleich, alle Treppentests unverändert grün |
| 3D je Form (L, U, viertel-, halbgewendelt) | Trittflächen je Stufe gleich der Stufenfläche und auf Stufenhöhe, letzte Setzstufe auf 2,80 m am Austritt, Wangen bis 2,80 m, keine Fläche unter dem Fußboden |
| 3D Podest | Podest auf seiner Stufenhöhe, eben, Platte 18 cm bei Massivbauart, in der Wendung |
| 3D gewendelt | Pfosten in jeder Innenecke, dort kein Wangenzug |
| 3D gerade Treppe | Bisheriger Aufbau mit einem Brett und einer Setzstufe je Steigung |
| Schnitt längs des ersten Laufs | Alle Formen beginnen am Antritt mit Setzstufe und steigen stetig. L und U enden mit dem Podest auf Podesthöhe, gewendelte schneiden die Keilstufen |
| Schnitt quer durch das U-Podest | Ein waagrechter Abschnitt über zwei Laufbreiten und das Auge |
| Schnittbild im Haus | Alle vier Formen werden ohne Fehler gezeichnet |
| Mengentabelle | Tabelle „Treppen“ mit der L-Treppe, Werte gleich `Stair::mengen`. Ohne Treppe keine Tabelle |
| Innenauftritt | Viertel- und halbgewendelt melden 0 cm, Podest- und gerade Treppen keinen Wert |
| Stufen verziehen | Viertel- und halbgewendelt: vorher Befund und Meldung „unter 5 cm“, nach „Stufen verziehen“ mindestens 5 cm und kein Befund. Gleiche Gesamtfläche und Auftrittsmaß, Speichern und Laden, zurück zu Keilstufen meldet wieder |
| Gebäudeart | „Andere Gebäude“ meldet „unter 10 cm“, verzogen mindestens 10 cm. Podesttreppen lassen sich nicht verziehen |
| Podestwange | L und U: Wangenteile am Podest waagrecht, Unterkante eben, Läufe steigen weiter |
| Werkzeugstart | Treppe beendet die Stütze über `Plan::tool()`, die Stütze beendet die Treppe |
| Ziel Teilgeschoss | Steighöhe und Steigungszahl folgen der Halbebene, Befund bei verschobener oder entfernter Halbebene, Nachführen, zurück aufs Geschoss, Ablehnung bei Halbebene im selben Geschoss und Austritt neben der Kontur |

### Bedientest mit echter Eingabe

[`src/treppe/bedientest.rs`](../../src/treppe/bedientest.rs) steuert das echte Fenster (1440 × 900) über egui-Ereignisse:

1. G drücken, Lauflinie ziehen. Der Zug rastet auf die Regellänge ein. Geprüft werden Steigungen, Schrittmaß, Kopfhöhe ≥ 2,10 m und die Öffnung im Obergeschoss.
2. Strg+Z. Die Treppe und die Öffnung sind weg.
3. Klicken, „4“ tippen, Enter ergibt eine Lauflänge von 4,00 m. Danach wieder Strg+Z.
4. G, Leertaste (L mit Podest), Tab, „1,1“, Tab ergibt eine Breite von 1,10 m. Drei Klicks erzeugen eine L-Treppe mit Rechtswendung und einem Podest.
5. Bauart über die Fachoperation ändern, zweimal Strg+Z zurück zum Ausgangsstand.
6. Rechtsklick auf die Treppe öffnet das Treppenmenü. Ein Rechtsklick während des Zugs beendet den Zug, Esc beendet das Werkzeug.

## Prüflauf

2026-12-18, Windows, GNU-Toolchain, Debug-Profil, kein Gesamtlauf:

- `cargo test --locked --offline -- treppe stair`: 50 bestanden, 0 fehlgeschlagen. Enthalten sind die 10 Formtests, 3 Bedientests, alle 8 Tests in `treppentest.rs` sowie die Treppenfälle aus Mengen, Schnitt, 3D, IFC, Export, Raumdaten und Baukörper.
- Vorher: `cargo test -- treppe treppentest stair palette typwahl kontext interaktion infoleiste rahmen turn` mit 105 bestandenen und 0 fehlgeschlagenen Tests.
- Keine Fensterprobe. Die übernimmt die Koordination mit dem Gesamttest.

Nachtrag 2026-12-18, Release-Profil über den Wrapper:

- `cargo test --release --locked --offline -- treppe`: 43 bestanden, 0 fehlgeschlagen, darunter 4 neue 3D-Tests, 3 Schnitttests und 2 Mengentests.
- `cargo test --release --locked --offline -- stair mengen schnittbild raum ausgabe giebel greifen gruendung wandform decke`: 306 bestanden, 2 fehlgeschlagen. Beide Fehlschläge liegen in fremder, nicht committeter Arbeit und hängen nicht von der Treppentabelle ab: `teilgeschoss::tests::luftraum_ueber_zwei_geschosse_zaehlt_nur_am_boden` (BIM-11, Raumtabelle) und `ausgabetest::wohnung_mit_nische_von_der_punktwolke_bis_zum_nachweis` (Scan-Dialog).

Nachtrag 2026-12-19, Release-Profil über den Wrapper:

- `cargo test --release --locked --offline -- treppe`: 49 bestanden, 0 fehlgeschlagen, darunter 5 neue Tests für Mindestauftritt, Verziehen, Gebäudeart, Werkzeugstart, Teilgeschoss und Podestwange.
- `cargo test --release --locked --offline -- stair mengen schnittbild raum teilgeschoss ausgabe decke kontext palette typwahl infoleiste werkzeug`: 315 bestanden, 1 fehlgeschlagen. Der Fehlschlag `interaktion::agent::schmale_infoleiste_zeigt_dass_sie_weiterlaeuft` liegt in fremder, nicht committeter Arbeit (Wandwerkzeug) und berührt die Treppe nicht.

Nachtrag 2026-12-28: Die Ansicht der Läufe hinter der Schnittebene ist umgesetzt, mit fünf Tests in [`treppenansicht/tests.rs`](../../src/schnittbild/treppenansicht/tests.rs). Der Testlauf und der Blick auf die Prüfbilder „Buero-Schnitt-Treppe“ und „Erschließung im Schnitt“ stehen aus.

## Offen

- **Ansicht im Schnitt.** Geländer, Handlauf und Wangenholz fehlen in der Ansicht, ebenso der Rand einer Deckenöffnung hinter der Schnittebene. Rampen, Stützen und Treppen eines Baukörperentwurfs verdecken die Läufe dort nicht.
- **Treppe auf eine Halbebene im selben Geschoss.** Das Ziel „Teilgeschoss“ geht nur, wenn die Halbebene zum Geschoss darüber gehört (Versatz nach unten). Liegt sie im unteren Geschoss (Versatz nach oben), führt die Treppe nicht durch die Decke. Dann dürfte `Stair::hole()` die Platte darüber nicht öffnen. Das betrifft rund 50 Aufrufer in fremden Modulen und ist deshalb noch abgelehnt, mit Hinweis im Auftrag.
- **Verzogene Stufen.** Die Stufenkanten werden linear über die Innenwange verteilt, ein gerundetes Treppenauge (Krümmling) gibt es nicht. Ausgelegt wird auf Mindestauftritt plus 3 cm. Bei sehr kurzen Läufen reicht der Platz nicht. Dann meldet die Treppe „Lauf zum Verziehen zu kurz“.
- **Schnitthöhe im Grundriss.** Die Schnittlinie wird mit einer Geschosshöhe von 2,80 m angenähert, nicht mit der tatsächlichen Schnittebene des Geschosses.
- **Typwahl.** Die Treppentypen erscheinen als Typleiste im Werkzeug, nicht als Eintrag im großen Typlistenfenster.
- **Deckenschnittstelle.** Die Deckenschnittstelle reicht aus, es fehlt nichts. Eine neue Decke über einer bestehenden Treppe bekommt die Öffnung aber nicht automatisch. Das wird gemeldet und per Menü nachgeführt.

## Berührungspunkte

- `src/raum.rs`, `src/schnittbild.rs`: eigener Zweig für Formtreppen und je ein eingebundenes Testmodul aus `src/treppe/`. Dazu je eine Zeile, die statt der Geschosshöhe `Stair::height` nutzt. `src/teilgeschoss.rs` wird nur gelesen (`treppenziel`, `innen`). `src/mengen.rs`: eine Zeile für die Tabelle „Treppen“.
- `src/stufen.rs`, `src/treppen_ui.rs`: Werkzeugzustand und Befunde im Treppenzustand, Grundrissdarstellung nach Norm.
- `src/flaeche.rs`: Treppeneingabe, Vorschau, kein Ziehen und keine Hand-Zeiger im aktiven Treppenwerkzeug.
- `src/app.rs` (`tool()`): beendet das Treppenwerkzeug.
- `src/kontext.rs`: Treppenbefehle im Zweig `Ziel::Treppe`.
- `src/rahmen/infoleiste.rs`, `src/rahmen/palette.rs`: Treppenzweig für Werkzeuganzeige, Typleiste und Hinweis.
- `src/typwahl/liste.rs`: ein Aufruf `treppe::werkzeug::typleiste`.
- `src/flaeche/teilung/lauf.rs`: „Treppe zeichnen“ startet das neue Werkzeug. `src/flaeche/teilung.rs`: der Test setzt das alte Linienwerkzeug direkt.
- `src/moebel/planung/wohnhaus.rs`, `src/baukoerper/ausbau.rs`: `art: Default::default()` in den `Stair`-Literalen. Den Teil in `ausbau.rs` hat BIM-13 selbst committet.
- Decken (BIM-12): ausschließlich über `platte::decke::Auftrag`.
