# STR-13 · Eingaben, Nachweise und Freigabe des Tragwerks im PLAN-Projekt

Stand 25. Dezember 2026 · Paket STR-13 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Die Typprüfung von `tragwerk` und `kionov-plan` einschließlich der Tests läuft ohne Fehler durch. Die fünf Warnungen in `kionov-plan` betreffen andere Dateien.

## Umfang

- PLAN speichert den Tragwerksstand im Projekt: Eingaben aller Fächer, den Modellstand, zu dem sie gehören, und die Freigaben. Rechenergebnisse gehören nicht dazu. Sie entstehen aus den bestätigten Eingaben neu.
- Nach einer Änderung am Modell nennt der Abgleich je Bauteil und je Fach, was unverändert gilt, was veraltet ist, was fehlt und was neu ist.
- Jedes Fach hat einen eigenen Prüfwert und eine eigene Freigabe mit Name, Datum, Umfang, Fassung und geprüftem Modellstand.
- Entwürfe aus STRUCT, REBAR und TIMBER (`.json`) lassen sich nach einer Vorschau übernehmen.
- Der Arbeitsbereich „Tragwerk“ öffnet den Stand aus dem Projekt, gleicht ihn mit dem Modell ab und gibt ihn beim Speichern zurück.
- Übernommene Eingaben des KI-Agenten ohne Beleg liegen dauerhaft im Projekt und bleiben als Annahmen erkennbar.
- Bewehrung und Holzwerk lesen das offene Modell. Der Abgleich trennt dabei den gelesenen vom fachlich gültigen Stand.

Rechenverfahren und Zahlenwerte sind unverändert.

## Bedienung

1. **Öffnen.** Liegt ein Stand im Projekt, lädt ihn der Bereich mit dem Modell. Passt das Modell nicht mehr, folgt der Abgleich sofort und „Nicht gesichert“ erscheint. Das Projekt ändert sich dadurch nicht.
2. **Speichern.** Strg+S nimmt offene Eingaben als einen Schritt „Tragwerksstand“ ins Projekt und schreibt die Datei. Lassen sie sich nicht übernehmen, wird das übrige Projekt trotzdem gespeichert. PLAN meldet das und schließt das Projekt nicht.
3. **Modell geändert.** „Neu einlesen“ führt eigene Eingaben auf das neue Modell fort. Hat niemand etwas eingegeben, gilt wieder der Stand aus dem Projekt. Nach einer Rücknahme im Plan passt damit auch die frühere Bestätigung.
4. **Strg+Z im Plan oder Import.** Der Bereich lädt den Stand aus dem Projekt neu. Gibt es ungesicherte Eingaben, fragt er: „Eigene Eingaben behalten“ oder „Stand aus dem Projekt laden“.
5. **Freigaben und Import** steht im Projektmenü des Tragwerks. Dort sind auch die Eingaben des KI-Agenten aufgeführt. Hat sich ein Bauteil geändert, steht es dabei.

Ein Stand, den diese Fassung von PLAN nicht lesen kann, bleibt unverändert im Projekt. Der Bereich öffnet sich dann nicht und kann ihn nicht überschreiben.

`Arbeitsplatz::bewehrung()` liefert Stäbe und Stahlliste. Ohne Bestätigung des Gesamtsystems bleibt sie leer und nennt den Grund.

## Entscheidungen

**Was ein Nachweis als Modell sieht.** Der Prüfwert umfasst nur Teile, die das Tragwerk betreffen. Eine neue Maßkette, ein Gespräch oder ein neuer Revisionsname machen keinen Nachweis ungültig. Räume zählen, sobald der Lastmanager sie nutzt, Zeichenhilfen, sobald eine Eingabe sie nennt. Tragwerksstand und Freigaben sind vom Modellabbild ausgenommen. Sichern ändert den Prüfwert daher nicht.

**Gelesener und gültiger Bezug.** Betrifft eine Änderung das Tragwerk nicht, bleibt der bisherige Bezug gültig. `Plan::gelesen` hält fest, welcher Stand wirklich gelesen wurde. Bewehrung und Holzwerk vergleichen das Modell streng mit diesem Stand. Nur der Abgleich setzt ihn, nachdem er denselben Prüfwert festgestellt hat. Ein gesicherter Stand ohne passendes Modell gibt keine Fachdaten heraus. Früher hätte das Holzwerk dann mit einem leeren Modell gearbeitet.

**Nichts geht still verloren.** Eingaben zu entfernten Bauteilen und eigene Maße, die nicht mehr passen, bleiben als Vorfassung im Stand. Kommt das Bauteil zurück, sind sie wieder da. Eine Bewehrung oder Werkplanung, die sich nicht zuordnen lässt, liegt vollständig im Facharchiv.

**Freigabe.** Sie entsteht nur über einen Klick in der Oberfläche. Der KI-Agent, ein Auftragstext und der Import haben keinen Weg dorthin. Ob sie gilt, wird nie gespeichert, sondern jedes Mal aus den Prüfwerten bestimmt. Nach einer Änderung bleibt sie mit Grund im Verlauf stehen. Führt eine Rücknahme genau zum geprüften Stand zurück, gilt sie wieder. Ein Fach mit offenen Punkten lässt sich nicht freigeben.

**Rücknahme.** PLAN führt das Sichern des Tragwerksstands als einen Schritt „Tragwerksstand“. Die feinen Schritte während der Bearbeitung bleiben im Verlauf des Arbeitsplatzes. Dieser gilt für einen Modellstand und wird geleert, wenn sich das Tragwerk ändert. Freigaben sind ein Protokoll und nehmen an der Rücknahme nicht teil.

**Annahmen des KI-Agenten.** Sie liegen im Feld `annahmen` neben der Fassung, nicht in ihren Daten. Belegte Tragangaben und Annahmen gehen in einem Schritt ins Projekt, die Rücknahme läuft über den gewöhnlichen Verlauf. „Zurücknehmen“ auf der Karte wirkt auch bei offenem Tragwerk auf das Projekt. Annahmen ändern keine Freigabe, weil das Tragwerk sie noch nicht verwendet.

**Alte Deckenkennungen.** Beim Einlesen wird `lokal/<Projekt>/decke/…` zu `decke/…`, in allen Fächern und nur für das eigene Projekt. Die Vorschau weist darauf hin. Ein so umgesetzter Entwurf gilt nie als bereits bestätigt.

**Import.** Entwürfe nennen nur Projekt und Revision, nicht das damalige Modell. Verglichen wird deshalb jede Geometrie mit dem aktuellen Modell. Abweichungen bleiben erhalten und gelten als veraltet. Bestätigungen gehen nicht mit über. Ein Entwurf aus STRUCT ersetzt den vorhandenen Stand, die Vorschau nennt die betroffenen Fächer. Bewehrung und Holzwerk kommen zum vorhandenen Stand hinzu, ein bisheriger Entwurf geht ins Archiv. Projektfremde Dateien und Beispiele werden abgelehnt.

## Grenzen

- Die automatische Arbeitskopie enthält Eingaben im Tragwerk erst nach dem Speichern oder nach „Arbeitsstand lokal behalten“. Bei einem Absturz fehlt, was danach eingegeben wurde.
- Laden und Abgleich laufen im Oberflächen-Thread. Nur das Modell wird im Hintergrund gelesen.
- Name und Datum einer Freigabe sind Angaben im Projekt, keine elektronische Signatur. Wer die Projektdatei von Hand bearbeitet, kann sie verändern.
- Der Tragwerksstand darf 64 MiB groß sein, der Projektkopf insgesamt 128 MiB. Größere Stände lehnt PLAN mit einer Meldung ab.
- Eine Änderung am tragenden Modell macht alle Fächer veraltet, die am gemeinsamen Rechenlauf hängen. Ausgenommen ist die Werkplanung, wenn ihre Bauteile gleich geblieben sind.
- `Arbeitsplatz::bewehrung` und `Modellpruefung` rechnen Prüfwerte bei jedem neuen Projektstand. An großen Projekten ist die Dauer nicht gemessen.

## Geänderte fremde Dateien

| Datei | Änderung |
| --- | --- |
| `Tragwerk/src/app.rs` | Modul `sicherung`, Feld `projektsprung` |
| `Tragwerk/src/app/einbau.rs` | `Gelesen` kopierbar, `app` für `sicherung` sichtbar, Abfragen `bewehrung` und `projektsprung` |
| `Tragwerk/src/app/eingebettet.rs`, `app/module.rs` | Menüeintrag „Freigaben und Import“, Texte zum Speichern, `eisen` und `holz` für Tests sichtbar |
| `Tragwerk/src/lib.rs` | `sicherung` und `bewehrung` öffentlich |
| `Tragwerk/src/plan.rs`, `plan/haus.rs`, `plan/raumdaten.rs` | Feld `gelesen`, Serde-Ableitungen, `Geschoss` in der Bibliothek sichtbar |
| `src/tragwerksbereich.rs`, `tragwerksbereich/tests.rs` (STR-12) | Laden, Abgleich, Sichern, Nachfrage bei zwei Ständen, Fenster für Freigaben. Die Übersetzung zwischen zwei Abbildern entfällt. Der Test, der die Ablehnung erwartete, prüft jetzt die Fortführung |
| `src/agent/tragwerk.rs`, `speicher.rs`, `fachauftrag.rs`, `tests.rs` (STR-17) | Annahmen im Projekt, eigene Rücknahme entfällt |
| `src/interaktion/agent/fach.rs` | neuer Ort der Annahmen im Test |
| `src/rahmen/agent/fach/entscheidung.rs`, `src/app.rs` | `projektschritt`: Rücknahme im Projekt auch bei offenem Tragwerk |
| `src/dateien.rs` | Speichern und Projektwechsel nehmen das Tragwerk mit |
| `src/main.rs`, `src/detail.rs`, `src/fachmodelle.rs` | Modul und Projektfeld eingetragen |
| `Tragwerk/src/entwurf.rs`, `Tragwerk/src/module.rs` | Vorfassungen im Entwurf, Lesen aus dem Speicher, gelesener und gültiger Bezug |
| `src/journal/ausstattung.rs` | Schritt „Tragwerksstand“ für Stand und Annahmen |
| `src/modellkern.rs`, Funktion `tragwerksabbild` | Tragwerksstand ausgenommen |
| `src/tragwerkslauf.rs`, `tragwerkslauf/tests.rs` | Referenzhaus für Tests sichtbar |

Der Zweig enthält den Integrationsstand `05dee35` mit STR-11, STR-12, STR-14 bis STR-17 und der Bemessungsschnittstelle aus STR-18.

## Offene Punkte

- Testlauf, Blick auf die Fläche im echten Fenster und Praxistest mit einem Bauingenieur.
- Das Tragwerk verwendet die Annahmen des KI-Agenten noch nicht als Vorbelegung. Dabei `Uebernommen::gilt` prüfen und Annahmen sichtbar lassen.
- `Test/STR-12/Arbeitsbereich.md`: Die Grenzen 1 und 2 sind erledigt. `Test/STR-17/Agent.md`: Die Anschlussstelle „Annahmen speichern“ ist erledigt. Beide Berichte sind hier unverändert.
- `Roadmap.md` und `Roadmap.html`: Stand von STR-13 nach dem Testlauf nachtragen. `Cargo.toml`, `Cargo.lock` und `LIZENZEN.md` brauchen keine Änderung.
