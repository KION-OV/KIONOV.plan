# STR-15 · Bewehrungsplanung in PLAN

> Ergänzung vom 1. Januar 2027 · Für die neuen Rechenwege, Eingaben und verbleibenden Grenzen gilt die [Fachprüfung DE und AT](../STR-18/Fachpruefung-DE-AT.md). Der folgende Bericht dokumentiert den bisherigen Stand.

Stand 24. Dezember 2026 · Paket STR-15 · nur synthetische Daten

**Prüfstand:** Die Typprüfung läuft für `struct-bewehrung` und `tragwerk` samt Tests ohne Fehler und ohne Warnung aus dem Modul. Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Die Oberfläche wurde nicht am laufenden Programm geprüft. Rechenverfahren und Zahlenwerte sind unverändert.

## Ergebnis

- Das Modul enthält den gesamten Fachcode von REBAR. Aus dem öffentlichen Stand war nichts nachzutragen.
- Das Modell kommt aus dem Speicher von PLAN. Eine Projektdatei lesen nur noch Tests und Prüfwerkzeug.
- PLAN kann Stäbe und Stahlliste je Bauteil abfragen.
- **Noch nicht durchgängig:** `Tragwerk/src/module.rs` muss das Modell weiterreichen. Bis dahin meldet die Bewehrung bei einem offenen PLAN-Stand einen Fehler. Die Änderung steht unter „Anschluss in der Bibliothek“.

## Vergleich mit REBAR

Verglichen wurde `KION-OV/rebar`, `origin/main`, Commit `eb9f9d8`, Datei für Datei mit dem Modul aus STRUCT `278eefb`. Von 158 gemeinsamen Quelldateien unterscheiden sich 52.

| Unterschied | Dateien | Entscheidung |
| --- | --- | --- |
| In STRUCT weiterentwickelt | Kraftverlauf im Schalendreieck: `flaechenstahl`, `flaechen` samt `import` und `daten/paket`, `plattenschub`, `plattenverformung`, `wandabgleich` | STRUCT-Stand behalten |
| In STRUCT weiterentwickelt | Einbettung in ein Projekt: Ausgabesperre, Gesamtlauf, Übertrag auf eine neue Revision, 3D-Stäbe | STRUCT-Stand behalten |
| In STRUCT weiterentwickelt | `astra.rs` heißt `agent.rs` und nutzt den gemeinsamen Anbieterzugang | STRUCT-Stand behalten |
| In REBAR neuer | keine | – |
| Nur Rahmen der eigenen Anwendung | `app.rs`, `auswertung.rs`, Startprogramm, eigene 3D-Ansicht | nicht übernommen |

**Rechenergebnisse.** Ein Widerspruch wurde beim Lesen des Codes nicht gefunden. Ein Unterschied ist beabsichtigt: Enthält ein Lauf den Verlauf der Kräfte im Element (`feld`), rechnet STRUCT an mehr Stellen als REBAR. REBAR kennt nur den Wert im Schwerpunkt. Der Bedarf kann dadurch abweichen. Ohne `feld` sind die Formeln gleich. Eine Gegenrechnung beider Programme gab es in diesem Paket nicht.

**Tests.** REBAR hat 119 Tests. Alle Fachtests stehen auch im Modul. Es fehlen fünf Fenstertests der eigenen Anwendung und `gruppierung_mit_leerem_geschoss`. Dieser prüft eine Liste der Wände je Geschoss ohne Bewehrung, dafür hat PLAN eigene Bauteillisten. Das Modul hatte 114 Tests und hat jetzt 125.

**Fachdokumente.** REBAR beschreibt Verfahren und Grenzen in `docs/`, zum Beispiel `Durchstanzen.md` oder `Zugband.md`. Diese Texte fehlen in `Tragwerk/docs`. Sie sollten mit umziehen, sonst verliert PLAN die Beschreibung der Grenzen.

## Modellübernahme

| Datei | Vorher | Jetzt |
| --- | --- | --- |
| `plan.rs` | liest nur über eine Datei | `Plan::lesen` nimmt den Stand aus dem Speicher. Datei und Speicher laufen durch dieselben Prüfungen |
| `planauftrag.rs` | wortgleiche Kopie der Bibliothek | Kopie gelöscht, beide nutzen `Tragwerk/src/planauftrag.rs` |
| `kplan.rs` | Dateileser für alle Wege | nur noch Tests und Prüfwerkzeug |

Weitere geschlossene Lücken:

- Rechenläufe, Pfahlköpfe, Spannstahl, Zugbänder, Stützen und Plattenanschlüsse setzten eine Datei voraus. Sie nehmen jetzt auch den offenen Stand an.
- Ein Pfahlkopf verlangte einen Auftrag aus einem Register. Den gibt es im gemeinsamen Projekt nicht. Es genügt jetzt der Bezug im Nachweis selbst, geprüft auf Projekt, Modell, Revision, Momentaufnahme, Lauf, Land, Region und Normgeneration.
- Neue PLAN-Klassen sperren das Projekt nicht mehr. Sie erscheinen als „Unbekannt“ und lassen sich nicht bewehren.
- Ein Träger aus einer alten Auftragsdatei wird im offenen Projekt mit klarer Meldung abgelehnt.
- „Aus PLAN ergänzen“ nimmt neben Linien auch Träger und belegt deren Querschnitt vor.

## Dateidialoge

Alle Dialoge liegen in `dateiwahl.rs`. Stahlliste, Biegeliste, Plan und Prüfprotokoll bleiben als Export. Den Fachstand speichert das Projekt. Die Auswahl eines Berichts aus einer Datei ist im offenen Projekt ausgeblendet, dort steht ein Hinweis auf die Gesamtberechnung. Zugbänder lassen sich dem Wandanschluss direkt aus dem Projekt zuordnen.

## Schnittstelle für PLAN

```rust
let b = stand.bewehrung(&plan, lauf);   // bewehrung::Bewehrung
b.bauteil("item/12");                   // Stäbe nach PLAN-Kennung
b.stahlliste(Some("item/12"));          // Positionen, ohne Kennung für alles
b.hinweise_zu("item/12");               // was fehlt oder offen ist
b.gilt_fuer(&plan, lauf);               // darf ein Zwischenstand weiter gelten?
```

Jeder Stab hat Position, Lage, Durchmesser, Form, Stahl, Achse im Modell in Metern, Länge und Masse. Die Werte kommen aus der Verlegung der Fachteile. Regeln:

- **Veraltet heißt leer.** Passt der Fachstand nicht zu Modell oder Rechenlauf, gibt es keine Stäbe, sondern einen Hinweis.
- **Offen heißt nicht null.** Fehlt eine Länge oder Masse, bleibt auch die Summe offen.
- **Bestätigt ist nicht freigegeben.** `bestaetigt` sagt nur, dass die Eingaben für diesen Stand bestätigt sind.
- **Vorschauen fehlen.** Es zählt der übernommene Entwurf. Auf eine offene Vorschau weist ein Hinweis hin.
- **Ohne Ort trotzdem in der Liste.** Fehlt die Lage der Achse im Trägerschnitt, bleiben Stückzahl, Längen und Massen erhalten. Nur `achsen_m` ist leer, ein Hinweis nennt den Grund.
- **Anschlussstäbe** erscheinen bei Platte und Wand, stehen aber nur in der Liste der Platte.
- **Spannglieder** führen den Durchmesser des Hüllrohrs.

Die 3D-Ansicht nutzt dieselben Stäbe. Sie zeigt nun auch Steckbügel, Haken und Eckstäbe des Wandanschlusses, die bisher fehlten.

## Fachteile

Alle Teile gelten für die erste Generation des Eurocode 2. Nationale Werte für Österreich sind Projekteingaben mit Beleg. „Mit Referenz“ sind Tests, die Berichte aus einem Ordner brauchen. Ohne diesen Ordner enden sie sofort ohne Prüfung oder sind als `ignore` markiert.

| Fachteil | Tests | davon mit Referenz | Offene Grenze |
| --- | --- | --- | --- |
| Träger: Bügel, Längsstahl, Verankerung, Kollision | 22 | 7 | gerader Rechteckträger, nationale Mindestwerte teils Eingabe |
| Betondeckung | 15 | 0 | Betonspezifikation gesondert nachweisen |
| Ermüdung | 2 | 0 | ohne Spannstahl, Torsion, Stöße und Schweißdetails |
| Schubfuge | 4 | 1 | ohne Querfugen, Teilbreiten, Gitterträger und Bauzustand |
| Stoßbereich | 3 | 0 | Lage außerhalb hoch beanspruchter Bereiche von Hand prüfen |
| Platten und Wände: Flächenstahl, Randstahl, Verlegung | 24 | 5 | lineare Schalenrechnung, Auflagerstreifen gesondert |
| Durchstanzen | 4 | 0 | keine Wandenden, Fundamente, Schrägstäbe oder Vorspannung |
| Plattenschub | 2 | 1 | keine Mittelung an Spitzen, Lastpfade von Hand prüfen |
| Plattenverformung | 6 | 0 | Streifen statt Gesamtplatte, ohne Schubverformung |
| Wandabgleich | 3 | 0 | lotrechte, ebene Wände mit rechteckigen Öffnungen |
| Wandanschluss | 1 | 0 | gestützte Kanten im Nachbarbauteil fortsetzen |
| Plattenanschluss | 2 | 1 | D-Bereiche und fehlende Lastwege gesondert |
| Stützen: Korb, Querkraft und Torsion | 9 | 2 | Rechteckquerschnitt, Stöße ohne Rückabgleich mit STRUCT |
| Fundamente | 8 | 1 | rechteckige Einzelfundamente, keine Geotechnik |
| Pfahlkopf | 4 | 1 | Kennung der Gruppe stammt aus STRUCT |
| Spannstahl | 2 | 1 | gerader Rechteckträger, Zulassung des Systems gesondert |
| Zugband | 2 | 1 | lokale Bündelung gesondert |

Die übrigen 12 Tests prüfen Schnittstelle, Modellübernahme, Rechenlauf, Projektstand und Agent. Endauflager und Dauerhaftigkeit am Träger haben nur Tests mit Referenz und sind im normalen Lauf ungeprüft.

## Neue Tests

- derselbe Stand aus Datei und Speicher, dazu doppelte Kennung, fehlender Prüfwert, Abbruch und unbekannte Klasse (erweitert `echtes_format_nur_lesen`)
- Rechenlauf am offenen Stand (erweitert `bericht_auf_planachse`)
- Bezug eines Pfahlkopfs mit und ohne Registerauftrag, je Feld ein falscher Wert
- Stäbe und Stahlliste für Träger, Platte, Stütze, Fundament und Pfahlkopf gegen die Verlegung des Fachteils
- veralteter Lauf, geändertes Modell, offene Vorschau, fehlende Bestätigung
- Spannstahl und Zugband sind nur in den Tests mit Referenz ergänzt

## Erster Testlauf der Koordination

112 Tests bestanden, 3 schlugen fehl. Zwei Ursachen, beide behoben. Der erneute Lauf ist offen.

- **Fehler im Code:** Dem Beispielträger fehlt die Lage der PLAN-Achse im Schnitt. Dadurch gingen alle Stäbe samt Stahlliste verloren. Jetzt bleibt die Liste erhalten. Der neue Test `ohne_lage_im_schnitt_bleibt_die_stahlliste` hält das fest.
- **Falsche Annahme im Test:** `F-1` gibt es im Beispielmodell als Dachstab. Der fehlende Hinweis war richtig. Der Test prüft jetzt eine bekannte und eine fremde Kennung.

## Anschluss in der Bibliothek

Fremde Dateien wurden nicht geändert. Nötig sind drei Stellen:

1. `Tragwerk/src/plan.rs`: Feld `bild: Option<Arc<crate::Abbild>>`, gesetzt in `Plan::lesen`. STR-16 schlägt dasselbe Feld vor.
2. `Tragwerk/src/module.rs`, `Eisen::plan`: vor dem Weg über die Datei

   ```rust
   let b = if let Some(q) = p.bild.as_ref().filter(|_| p.pfad.is_none()) {
       bewehrung::Plan::lesen(
           &q.project,
           q.rows.iter().map(|(token, r)| bewehrung::Zeile {
               token,
               geschoss: r.floor,
               lokal: r.local,
               klasse: &r.class,
               wand: r.host.as_deref(),
               daten: &r.payload,
           }),
           q.nummer,
           &q.digest,
           &AtomicBool::new(false),
       )?
   } else if let Some(datei) = &p.pfad {
       // unverändert weiter
   ```

   Die Prüfungen danach bleiben. Der Ausschnitt ist nicht typgeprüft, weil das Feld noch fehlt.
3. `Tragwerk/src/lib.rs`: `pub use bewehrung;` und am `Arbeitsplatz` eine Abfrage, die `daten.bewehrung(&eisen.plan(&p)?, &lauf)` weiterreicht. `module` ist privat, PLAN kommt sonst nicht an den Fachstand.

`Cargo.toml` und `Cargo.lock` brauchen keine Änderung.

## Offene Punkte

- Die drei Stellen in der Bibliothek übernehmen, danach den Weg vom offenen Modell bis zur Stahlliste am Programm prüfen.
- Tests laufen lassen, auch die mit Referenz.
- Pfahlgruppen einem PLAN-Bauteil zuordnen. Fehlt die Kennung im Modell, nennt die Schnittstelle das.
- Ein Tragwerk ohne PLAN-Modell liefert keinen Bezug für Pfahlköpfe. Die Übernahme bleibt dort gesperrt.
- Fachdokumente aus REBAR übernehmen.
- Grundriss, Schnitt und Planbuch an die Schnittstelle anschließen.
