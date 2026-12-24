# STR-13 · Eingaben, Nachweise und Freigabe des Tragwerks im PLAN-Projekt

Stand 24. Dezember 2026 · Paket STR-13 · nur synthetische Daten

**Prüfstand:** Tests geschrieben, Lauf in der Koordination offen. PRUEFSTAND

## Umfang

- PLAN speichert den Tragwerksstand im Projekt: Eingaben aller Fächer, den Modellstand, zu dem sie gehören, und die Freigaben. Rechenergebnisse gehören nicht dazu. Sie entstehen aus den bestätigten Eingaben neu.
- Nach einer Änderung am Modell nennt der Abgleich je Bauteil und je Fach, was unverändert gilt, was veraltet ist, was fehlt und was neu ist.
- Jedes Fach hat einen eigenen Prüfwert und eine eigene Freigabe mit Name, Datum, Umfang, Fassung und geprüftem Modellstand.
- Entwürfe aus STRUCT, REBAR und TIMBER (`.json`) lassen sich nach einer Vorschau übernehmen.
- Bewehrung und Holzwerk lesen das offene Modell. Der Abgleich trennt dabei den gelesenen vom fachlich gültigen Stand.

Rechenverfahren und Zahlenwerte sind unverändert.

## Aufruf für den Arbeitsbereich (STR-12)

1. `Arbeitsplatz::neu` mit `modellkern::tragwerksmodell(&doc, &book)`.
2. Liegt ein Stand im Projekt: `laden(stand.daten())`, danach immer `abgleichen(&bild, &stop)`.
3. Zeigt `offen()` Änderungen: `Plan::tragwerksstand_sichern(arbeitsplatz.stand()?)`, danach `gesichert()`.
4. Ändert sich `Fassung::pruefwert()` ohne eigenes Sichern, etwa durch Strg+Z in PLAN: Stand neu laden und abgleichen.
5. `tragwerksstand::ansicht::Ansicht` zeigt Stand, Freigaben und Import. Sie ist noch nicht an ein Fenster angeschlossen.
6. `Arbeitsplatz::bewehrung()` liefert Stäbe und Stahlliste. Ohne Bestätigung des Gesamtsystems bleibt sie leer und nennt den Grund.

## Entscheidungen

**Was ein Nachweis als Modell sieht.** Der Prüfwert umfasst nur Teile, die das Tragwerk betreffen. Eine neue Maßkette, ein Gespräch oder ein neuer Revisionsname machen keinen Nachweis ungültig. Räume zählen, sobald der Lastmanager sie nutzt, Zeichenhilfen, sobald eine Eingabe sie nennt. Tragwerksstand und Freigaben sind vom Modellabbild ausgenommen. Sichern ändert den Prüfwert daher nicht.

**Gelesener und gültiger Bezug.** Betrifft eine Änderung das Tragwerk nicht, bleibt der bisherige Bezug gültig. `Plan::gelesen` hält fest, welcher Stand wirklich gelesen wurde. Bewehrung und Holzwerk vergleichen das Modell streng mit diesem Stand. Nur der Abgleich setzt ihn, nachdem er denselben Prüfwert festgestellt hat. Ein gesicherter Stand ohne passendes Modell gibt keine Fachdaten heraus. Früher hätte das Holzwerk dann mit einem leeren Modell gearbeitet.

**Nichts geht still verloren.** Eingaben zu entfernten Bauteilen und eigene Maße, die nicht mehr passen, bleiben als Vorfassung im Stand. Kommt das Bauteil zurück, sind sie wieder da. Eine Bewehrung oder Werkplanung, die sich nicht zuordnen lässt, liegt vollständig im Facharchiv.

**Freigabe.** Sie entsteht nur über einen Klick in der Oberfläche. Der KI-Agent, ein Auftragstext und der Import haben keinen Weg dorthin. Ob sie gilt, wird nie gespeichert, sondern jedes Mal aus den Prüfwerten bestimmt. Nach einer Änderung bleibt sie mit Grund im Verlauf stehen. Führt eine Rücknahme genau zum geprüften Stand zurück, gilt sie wieder. Ein Fach mit offenen Punkten lässt sich nicht freigeben.

**Rücknahme.** PLAN führt das Sichern des Tragwerksstands als einen Schritt „Tragwerksstand“. Die feinen Schritte während der Bearbeitung bleiben im Verlauf des Arbeitsplatzes. Dieser gilt für einen Modellstand und wird geleert, wenn sich das Tragwerk ändert. Freigaben sind ein Protokoll und nehmen an der Rücknahme nicht teil.

**Import.** Entwürfe nennen nur Projekt und Revision, nicht das damalige Modell. Verglichen wird deshalb jede Geometrie mit dem aktuellen Modell. Abweichungen bleiben erhalten und gelten als veraltet. Bestätigungen gehen nicht mit über. Ein Entwurf aus STRUCT ersetzt den vorhandenen Stand, die Vorschau nennt die betroffenen Fächer. Bewehrung und Holzwerk kommen zum vorhandenen Stand hinzu, ein bisheriger Entwurf geht ins Archiv. Projektfremde Dateien und Beispiele werden abgelehnt.

## Grenzen

- Name und Datum einer Freigabe sind Angaben im Projekt, keine elektronische Signatur. Wer die Projektdatei von Hand bearbeitet, kann sie verändern.
- Der Tragwerksstand darf 64 MiB groß sein, der Projektkopf insgesamt 128 MiB. Größere Stände lehnt PLAN mit einer Meldung ab.
- Eine Änderung am tragenden Modell macht alle Fächer veraltet, die am gemeinsamen Rechenlauf hängen. Ausgenommen ist die Werkplanung, wenn ihre Bauteile gleich geblieben sind.
- `Arbeitsplatz::bewehrung` und `Modellpruefung` rechnen Prüfwerte bei jedem neuen Projektstand. An großen Projekten ist die Dauer nicht gemessen.

## Geänderte fremde Dateien

| Datei | Änderung |
| --- | --- |
| `Tragwerk/src/app.rs` | Modul `sicherung` |
| `Tragwerk/src/app/einbau.rs` | `app` für `sicherung` sichtbar, Abfrage `bewehrung` |
| `Tragwerk/src/app/module.rs` | `eisen` und `holz` für den Test des Abgleichs sichtbar |
| `Tragwerk/src/lib.rs` | `sicherung` und `bewehrung` öffentlich |
| `Tragwerk/src/plan.rs`, `plan/haus.rs`, `plan/raumdaten.rs` | Feld `gelesen`, Serde-Ableitungen, `Geschoss` in der Bibliothek sichtbar |
| `src/main.rs`, `src/fachmodelle.rs` | Modul und Feld eingetragen |
| `src/journal/ausstattung.rs` | Schritt „Tragwerksstand“ |
| `src/modellkern.rs`, Funktion `tragwerksabbild` | eine Zeile: Tragwerksstand ausgenommen. STR-14 muss sie beim Umstellen behalten |
| `src/tragwerkslauf.rs`, `tragwerkslauf/tests.rs` | Referenzhaus für Tests sichtbar |

Der Zweig enthält den Integrationsstand `8076f61` mit STR-15, STR-16, dem Feld `bild` aus STR-11 und dem Anschluss beider Fachmodule.

## Offene Punkte

- Testlauf und Praxistest mit einem Bauingenieur.
- Anschluss der Fläche im Arbeitsbereich durch STR-12.
- STR-11 ändert die Kennung mehrschichtiger Decken von `lokal/{projekt}/decke/{id}` auf `decke/{id}`. Ältere STRUCT-Entwürfe mit solchen Decken erscheinen beim Einlesen als „Fehlt im Modell“, bis die Kennungen umgesetzt werden. Die Eingaben bleiben erhalten.
- STR-11 ergänzt Teile und Felder im gelesenen Modell. Nach dem Zusammenführen prüfen, ob `Grundlage` und `Umfang` sie erfassen müssen.
- `Roadmap.md` und `Roadmap.html`: Stand von STR-13 nach dem Testlauf nachtragen. `Cargo.toml`, `Cargo.lock` und `LIZENZEN.md` brauchen keine Änderung.
