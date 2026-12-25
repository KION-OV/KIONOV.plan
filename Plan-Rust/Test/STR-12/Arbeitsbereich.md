# STR-12 · Arbeitsbereich „Tragwerk“ in PLAN

Stand 24. Dezember 2026 · Paket STR-12 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Die Typprüfung von `tragwerk` und `kionov-plan` einschließlich der Tests läuft ohne Fehler durch. Die fünf Warnungen in `kionov-plan` betreffen andere Dateien. Die Fensterprobe zeigt den Bereich in vier Breiten. Durchgesehen sind die breiteste und die schmalste. Ein Praxistest steht aus.

## Umfang

**Eine Oberfläche.** „Tragwerk“ steht in der linken Leiste unter „Planung“ und in der Befehlssuche. Kopfzeile, Navigation, Speichern und Statuszeile bleiben die von PLAN. Darunter zeichnet die Bibliothek `tragwerk` ihre Fläche.

**Schalter „eingebettet“.** `App` in `Tragwerk/src/app.rs` kennt zwei Betriebsarten. Eingebettet entfallen Kopfzeile, Logo, Statuszeile, dunkle Navigation, Datei öffnen, Beispiel, Entwurf sichern, KI-Konto, Ablegen von Dateien und die Abfrage beim Schließen. Persönliche Einstellungen von STRUCT werden nicht gelesen. `tragwerk-pruefung` verwendet weiter `App::neu` mit dem bisherigen Ablauf.

**Fachbereiche.** Tragwerk, Massivbau, Bewehrung, Holzbau, Stahlbau, Geotechnik, Ausführung und Dokumentation stehen ab 1180 px freier Breite als Reiter, darunter in einem Menü. Lastmanager, FEM, Ergebnisse und Nachweisplan erreichst du über Palette, „Fachgebiete“ und die Suche im Tragwerk (Strg+F). Projektstand, PLAN-Modell, Verlauf und Hilfe sind ebenfalls da.

**Einlesen.** Das Modell kommt aus dem offenen Projekt und wird im Hintergrund gelesen, mit „Abbrechen“. Der Aufbau der Fläche läuft im Oberflächen-Thread.

**Modell geändert.** Ändert sich der Plan, erscheint oben „Modell geändert“ mit „Neu einlesen“. Verglichen wird die Revision der Sitzung, nach dem Einlesen der Prüfwert des Inhalts. Ohne eigene Eingaben entsteht die Fläche neu, Fachbereich und Auswahl bleiben. Mit eigenen Eingaben bleibt der bisherige Stand vollständig stehen, der Hinweis bleibt sichtbar.

**Auswahl.** „Im Tragwerk zeigen“ steht bei der Wand in den Eigenschaften und für Wände, Öffnungen, Stützen, Träger und Decken in der Befehlssuche. „Im Plan zeigen“ wählt das Bauteil im Grundriss, auch in einem anderen Geschoss.

**Stil und Tasten.** PLAN und STRUCT unterschieden sich in der Zeilenhöhe (26 und 36) und in der Animation. Die Fläche setzt ihren Stil nur für das eigene Bild und stellt danach den von PLAN wieder her. Schriften werden nicht neu geladen.

| Taste | im Bereich „Tragwerk“ |
|---|---|
| Strg+K, Strg+S, Strg+Umschalt+S, Strg+N, Strg+O, F1 | PLAN |
| Strg+F, Strg+J, Strg+Z, Strg+Y, Esc, Einzeltasten | Tragwerk |

Liegt in PLAN ein Dialog oder ein anderer Bereich vorne, nimmt das Tragwerk keine Kürzel an. Von den gleichnamigen Fensterteilen war nur die Statuszeile betroffen, sie entfällt eingebettet.

## Anschlüsse für andere Pakete

- **STR-13:** `Bereich::uebernehmen` in `src/tragwerksbereich.rs`, mit `STR-13` gekennzeichnet. Dort schließen `abgleichen`, `laden` und `stand` an. Bisher wird keine dieser Funktionen aufgerufen.
- **STR-14:** `abbild()` in derselben Datei übersetzt zwischen `tragwerkskern::Abbild` und `tragwerk::Abbild`.
- **STR-17:** Eingebettet arbeitet der Agent mit lokalen Regeln. Die Anzeige in `App::seitenleiste` ist gekennzeichnet.

## Tests

- `Tragwerk/src/app/eingebettet/tests.rs`: entfallene Rahmenteile, alle Fachbereiche in 1440, 1280, 1024 und 720 px Breite, Stil, Kürzel, Auswahl, neuer Stand, Rücknahme.
- `src/tragwerksbereich/tests.rs`: Bedienung über Klicks und Tasten vom Öffnen bis zum Verlassen, Knopf bei der Wand, Öffnung in einem anderen Geschoss, geändertes Modell, erhaltene Eingaben, Abbruch, Kürzel, Projektwechsel, vier Fensterbreiten.
- Fensterprobe: neues Fachbild „Tragwerksbereich“ hinter „Tragwerkslauf“. Die Nummern der folgenden Bilder verschieben sich um eins.

## Grenzen und offene Punkte

1. **Eingaben werden noch nicht gespeichert.** Bis STR-13 gelten sie bis zum Projektwechsel oder Schließen. Die Leiste zeigt „Nicht gesichert“. Beim Wechsel und beim Schließen fragt PLAN nach und nennt den Verlust.
2. **Mit eigenen Eingaben lässt sich ein geändertes Modell noch nicht übernehmen.** Der Weg führt bis STR-13 über Rückgängig.
3. **`pfad` als Kennzeichen für PLAN.** Mehrere Stellen der Bibliothek prüfen `Plan::pfad`, der eingebettet leer ist. Das betrifft Gebäudelasten, PLAN-Auftrag, die Y-Richtung im Lastgrundriss und in der 3D-Szene, Planpunkte, den Rücklauf für Stützen sowie Bewehrung und Holzwerk. Diese Funktionen sind deshalb im Bereich noch nicht verlässlich nutzbar. Die Stellen liegen in `gebaeude.rs`, `arbeit.rs`, `system.rs`, `planpunkt.rs`, `lastmanager/`, `raum/szene.rs`, `raum/rebar.rs`, `druckglied/korbwechsel.rs` und `module.rs`. Sie gehören nicht zu diesem Paket und sind hier unverändert. Auf dem Zweig von STR-11 ist die Prüfung in `gebaeude.rs` bereits ersetzt.
4. **Bauteile ohne Zeile im Abbild** meldet das Tragwerk als nicht enthalten. Die Erweiterung gehört zu STR-11.
5. In den Fenstern für Stützen und Decken fehlt ein eigener Knopf „Im Tragwerk zeigen“. Die Befehlssuche deckt sie ab.

### Nachtrag vom 25. Dezember 2026

Die Punkte oben beschreiben den Stand dieses Pakets. Nach dem Zusammenführen in `feature/str-11-umzug-struct` gilt:

- Punkte 1 und 2 sind mit STR-13 umgesetzt. Eingaben kommen beim Speichern in die Projektdatei, „Neu einlesen“ gleicht sie mit dem geänderten Modell ab. Einzelheiten im [Bericht zu STR-13](../STR-13/Tragwerksstand.md).
- Punkte 3 und 4 sind mit STR-11 umgesetzt. `Plan::aus_plan()` ersetzt die Prüfung auf den Dateipfad. Einzelheiten im [Bericht zu STR-11](../STR-11/Modelluebergabe.md).
- Weiter offen sind Punkt 5 und die Verbindung des KI-Agenten von PLAN mit der eingebetteten Fläche. Für Testlauf, Fensterprobe und Praxistest liegt in diesem Paket noch kein Ergebnis vor.

## Änderungen außerhalb der eigenen Dateien

Alle sind mit `STR-12` gekennzeichnet.

| Datei | Änderung |
|---|---|
| `Tragwerk/src/lib.rs` | `Gelesen` zusätzlich ausgegeben |
| `src/arbeitsplatz.rs` | Eintrag und Zeichen in der Leiste, Zeilenhöhe 38 bereits unter 760 px Fensterhöhe |
| `src/dateien.rs` | Abfrage beim Projektwechsel nennt Eingaben im Tragwerk |
| `src/gruppe.rs`, `src/menue.rs` | „Tragwerk“ zählt wie „Gebäudetechnik“ als eigener Bereich |

`Cargo.toml`, `Cargo.lock`, `Roadmap` und `LIZENZEN.md` brauchen keine Änderung.
