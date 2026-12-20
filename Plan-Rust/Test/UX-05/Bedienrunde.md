# UX-05 · Bedienrunde CAD

Stand 2026-12-18. Ein kleines Haus wird vollständig von Hand gezeichnet, mit echten Eingaben über `Plan::ui`. Der Ablauf steht als automatisierter Bedientest in `src/interaktion/handhaus.rs`, Test `haus_von_hand_zeichnen_speichern_und_wieder_oeffnen`.

Der Test löst die Werkzeuge über Kurzbefehle aus, nicht über Klickpositionen im Rahmen. So übersteht er den Umbau von Palette, Infoleiste und Browser durch UX-06.

## Ablauf

| Schritt | Eingabe | Ergebnis |
|---|---|---|
| 1 Leeres Blatt | Strg+N | Leeres Projekt mit den Typen „Außenwand 36“ und „Innenwand 12“, gilt nicht als geändert |
| 2 Hülle | R, Leertaste, `außen`, Enter, Klick, Tab, Tab, `2,8`, Enter, `8`, Tab, `6`, Enter | Vier Außenwände 36 cm, Höhe 2,80 m, an den Typ gebunden |
| 3 Innenwand | W, Leertaste, `innen`, Enter, Klick auf die Nordwand, Richtung zeigen, `6`, Enter, Esc | Innenwand 12 cm von Wand zu Wand |
| 4 Tür und Fenster | T, Klick auf die Südwand · F, Klick auf die Westwand | Öffnungen in den Außenwänden |
| 5 Decke | N, zwei Ecken | Decke 8 × 6 m |
| 6 Obergeschoss | (kein Kurzbefehl, siehe Offen) | Zweites Geschoss als Kopie |
| 7 Treppe | G, Antritt, Richtung zeigen, `4`, Enter | Gerade Treppe 4 m, Deckenöffnung |
| 8 Dach | U, Klick ins Gebäude | Dach über dem Obergeschoss |
| 9 Stützen und Träger | C, Leertaste, `bsh`, Pfeil ab, Enter, zwei Klicks · Modus Träger, zwei Klicks | Zwei Stützen Holz BSH 20 × 20, Träger von Stütze zu Stütze |
| 10 Beschriftung | X, Klick, `Wohnen`, Enter | Text im Grundriss |
| 11 Speichern | Speichern und Laden der KPLAN-Datei | Zeichnung und Projektbuch unverändert |

## Behoben

1. **Zentrales Zurücksetzen.** `Plan::tool()` ruft `pan_werkzeuge_beenden()` auf (`app.rs`). Das beendet Decke, Dach, Treppe, Stütze und Text gemeinsam. Vorher blieb nach U und dann C das Dach intern aktiv, beide Werkzeuge hatten `Tool::Pan`. Stütze und Treppe mussten andere Werkzeuge einzeln beenden. Die Startfunktion der Stütze setzt jetzt nur noch ihr eigenes Werkzeug.
2. **Leeres Blatt ohne Typen.** Nach Strg+N war die Typliste beim ersten Wandzug leer („Im Projekt gibt es noch keine Typen dieser Klasse“). Ein neues Blatt bringt jetzt „Außenwand 36“ (mit Schichtaufbau) und „Innenwand 12“ mit (`typen/grundtypen.rs`).
3. **Beispielwände „Ohne Typ“.** „Haus am Hof“ über „Beispiel öffnen“ bindet jetzt jede Wand an einen Grundtyp je Dicke. Wände über 25 cm werden zur Außenwand mit Schichtaufbau, dünnere zur Innenwand. Das Beispiel gilt danach nicht als geändert. Gespeicherte Projekte bleiben unverändert, denn das geschieht nur beim Öffnen des Beispiels und auf dem leeren Blatt.
4. **Höhe am Zeiger.** Wand und Raum haben nach dem ersten Punkt ein drittes Feld „Höhe“. Tab wechselt Länge (Breite), Winkel (Tiefe) und Höhe, Umschalt+Tab geht zurück. Die getippte Höhe gilt sofort als „Feste Höhe“ des Wandwerkzeugs, wie die Auswahl in der Infoleiste. Sie bleibt für weitere Wände. Enter mit nur der Höhe übernimmt sie, der Zug läuft weiter. Ein Klick setzt den Punkt trotz getippter Höhe.
5. **Stützen und Träger in der Typliste.** Beim Stützenwerkzeug öffnet die Leertaste die Stützentypen, im Modus Träger die Trägertypen. Die Liste bietet Suche, Pfeiltasten, Enter, Klick und Esc wie bei Wand, Tür und Fenster (`typwahl/tragwerk.rs`).
6. **Typsuche.** Die Suche „innen“ fand zuerst die Außenwand, weil deren Schicht „Innenputz“ heißt, und Enter wählte sie. Treffer im Namen stehen jetzt vor Treffern in den Schichten.

## Zweiter Lauf (2026-12-19)

Die offenen Punkte des ersten Laufs sind umgesetzt. Der Bedientest kommt jetzt ohne direkte Funktionsaufrufe aus.

| Was | Bedienung |
|---|---|
| Startzustand | „Haus am Hof“ hinter dem Einstieg trägt dieselben Typen wie „Beispiel öffnen“ (Außenwand 36, Innenwand 12). Das Beispiel gilt nicht als geändert |
| Geschoss darüber anlegen | Umschalt+Bild auf. Legt ohne Gebäude zuerst das Gebäude an, kopiert das oberste Geschoss mit Typen und bleibt im Grundriss |
| Geschoss wechseln | Bild auf und Bild ab. Am obersten bzw. untersten Geschoss erklärt eine Meldung, was geht |
| Befehlssuche | Strg+K kennt „Geschoss darüber anlegen“, „Geschoss darüber“ und „Geschoss darunter“ mit Kurzbefehl |
| Modus Decke | N bei aktiver Decke schaltet Rechteck → Polygon → Raum → Wände. In einer Deckenöffnung nur Rechteck und Polygon |
| Modus Stütze | C bei aktiver Stütze schaltet Stütze → Raster → Träger |
| Höhe vor dem ersten Punkt | Bei Wand und Raum öffnet Tab vor dem ersten Klick das Höhenfeld am Zeiger. Tippen, Enter übernimmt die Höhe, das Werkzeug bleibt aktiv. Der Zeigerhinweis nennt „Tab Höhe“ |
| Typwahl bei Tür und Fenster | Die Leertaste bleibt beim Anschlag (BIM-14). T, T bzw. F, F öffnet die Typliste. BIM-14 ist informiert |
| Esc in der Typliste | schließt nur die Liste. Vorher beendete dieselbe Taste auch das Werkzeug |

## Offen

- **Freistehender Raum.** Ein Raum mit R frei im Haus führt beim Anlegen des Gebäudes zu „Mehrere Hüllen oder ein Berührpunkt zwischen Gebäuden. Zeichne pro Hülle eine eigene Platte.“ Die Meldung erklärt nicht, welche Wände gemeint sind.
- **Doppelklick in der Testumgebung.** Wie bei CAD-13 gemeldet, erkennt `TestUi` nach schnellen Klicks Mehrfachklicks. Vor dem Textklick wartet der Test deshalb 1 s.
- **Treppe.** `treppe_starten` beendet Decke, Dach und Text noch selbst. Das ist überflüssig, liegt aber bei BIM-16.
- **Startzustand in Tests.** Nur der echte Start (`main.rs`) und die Fensterprobe binden die Typen. `Plan::new` in Tests bleibt ohne Typen, damit die Detail- und Rechentests am Startzustand unverändert bleiben.
- **Infoleiste.** Die neuen Tasten (N, C, Tab, Bild auf/ab) stehen noch nicht als Hinweis in der Infoleiste. Das gehört zum Rahmen (UX-06).

## Für UX-06

- Bei 720 px Breite gibt es keine Werkzeugpalette (`rahmen::spaltenbreite` liefert unter 860 px `None`). Vorschlag: einspaltige Palette mit Symbol und Taste, Knopfhöhe an die Fensterhöhe angepasst. Oder ein Werkzeugknopf in der Infoleiste.
- Projektbrowser: Ein Eintrag „Geschoss darüber“ kann `Plan::geschoss_darueber()` aufrufen (`geschosstasten.rs`), der Befehl bleibt im Grundriss.
- Infoleiste: Moduswahl von Decke und Stütze mit Tastenhinweis „N“ bzw. „C“ ergänzen.

## Prüfung

- Zweiter Lauf: Gesamttest `cargo test --workspace --locked --release` auf `a4cfd22` mit den UX-05-Änderungen in einem eigenen Worktree: 1443 bestanden, 68 ignoriert, 0 fehlgeschlagen. `interaktion::handhaus` prüft alle neuen Wege über Tasten und Strg+K.
- Gesamttest `cargo test --workspace --locked --release` auf `5765b15` mit den UX-05-Änderungen: 1413 bestanden, 68 ignoriert, 0 fehlgeschlagen. Neu: `interaktion::handhaus` und `typen::grundtypen`.
- Der gemeinsame Arbeitsbaum kompilierte während der Arbeit nicht (fremde, laufende Änderungen in `oeffnung`, `rahmen/agent.rs`, `inspektor.rs`, `teilgeschoss`). Geprüft wurde deshalb in einem eigenen Worktree auf `5765b15` mit ausschließlich den UX-05-Änderungen.
- Fensterprobe `--fensterprobe=1440|1024|720 --pruefab=197` mit dem Release-Build dieses Stands: alle drei Läufe beendet. „Zeichenfelder“ zeigt bei 1440 und 720 px die drei Felder Länge, Winkel, Höhe vollständig. Bei 720 px fehlt weiter die Palette, und die Infoleiste bricht nach „OK“ ab (Für UX-06). Die Bilder sind nicht eingecheckt.
