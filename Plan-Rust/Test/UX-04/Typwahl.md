# UX-04 · Bauteiltyp beim Zeichnen

Stand 17. Dezember 2026 · Status **In Prüfung** · Gesamtlauf und Fensterprobe stehen aus (Koordination)

## Anlass

Beim Zeichnen einer Wand ließ sich kein Wand- oder Bauteiltyp wählen. Dicke und Höhe kamen nur aus den freien Werkzeugfeldern. Eine Typzuordnung war erst nachträglich im Dialog „Bauteiltypen“ möglich.

## Ergebnis

- **Typliste** für Wand (auch Raum über zwei Ecken), Tür und Fenster. Sie zeigt alle Bauteiltypen des Projekts mit Suche nach Name, Baustoff und Dicke, einer kleinen Schnittvorschau mit Schichten und der Gesamtdicke. Türen und Fenster zeigen Breite × Höhe und Brüstung als Umriss. Pfeiltasten und Enter wählen, Esc schließt. „Bauteiltypen bearbeiten …“ öffnet den vorhandenen Typdialog.
- **Öffnen** über die Typschaltfläche im Werkzeugbereich, mit der **Leertaste** bei aktivem Wand-, Raum-, Tür- oder Fensterwerkzeug und mit **T** bei begonnenem Wandzug. Ohne begonnenen Zug bleibt T das Türwerkzeug.
- **Zeichnen mit Typ**: Dicke bzw. Breite, Höhe und Brüstung kommen aus dem Typ. Das neue Bauteil ist sofort dem Typ zugeordnet, ein Wandaufbau wird übernommen. Abweichende Maße werden wie im Typdialog zu lokalen Ausnahmen („lokal Höhe“). Ein Klick bleibt ein Schritt im Verlauf.
- **Referenzlinie** für Wände: Achse, Außenkante oder Innenkante. Bei Außenkante liegt die Wand rechts der Zeichenrichtung, also innen bei einem Zug im Uhrzeigersinn. Ecken eines Wandzugs und eines Raums werden über den Schnitt der versetzten Achsen geschlossen. Beim Raum über zwei Ecken ist die Ziehrichtung egal.
- **Oberkante**: Geschosshöhe (wie bisher), Typhöhe, feste Höhe in mm oder Oberkante über einem **Bezugsgeschoss** mit Versatz. Die Unterkante liegt auf dem aktiven Geschoss und wird angezeigt.
- **Gespeichert**: Die letzte Wahl je Werkzeug liegt im Projekt unter den Bauteiltypen (`drawing`) und wird mit dem nächsten gezeichneten Bauteil als Teil desselben Schritts gespeichert. Nach dem Öffnen gilt sie wieder.
- **Typ wechseln** bei einem gezeichneten oder ausgewählten Bauteil über dieselbe Liste: Rechtsklick „Typ ändern …“ oder in der Leiste bei Auswahl. Der Wechsel läuft über die vorhandene Typvorschau (`Edit::trial`) einschließlich Aufbau, Möbelnachführung und Prüfungen und ist ein einzelner, zurücknehmbarer Schritt. „Ohne Typ“ löst die Zuordnung und behält die Maße. Die Wandachse bleibt beim Wechsel fest.
- Auch „Tür/Fenster hier einsetzen“ im Rechtsklickmenü nutzt den gewählten Typ.

## Schnittstelle

```rust
crate::typwahl::leiste(ui: &mut egui::Ui, plan: &mut Plan, werkzeug: Tool)
crate::typwahl::tasten(c: &egui::Context, plan: &mut Plan)   // je Bild vor den Kurzbefehlen
crate::typwahl::fenster(c: &egui::Context, plan: &mut Plan)  // zeichnet die Typliste
crate::typwahl::ausfuehren(plan: &mut Plan, ops: &[Op]) -> bool // ersetzt execute beim Platzieren
Plan::typ_wechseln(&mut self, id: u32, ziel: Option<u32>) -> Result<(), String>
```

Ohne gewählte Vorgabe verhält sich `ausfuehren` wie `Plan::execute`. UX-03 zeigt die Leiste in der neuen Infoleiste über der Zeichenfläche (`rahmen/infoleiste.rs`) für Wand, Raum, Tür und Fenster sowie bei Auswahl. Der vorläufige Aufruf im Inspektor ist entfallen. Die Haken in `bedienung.rs` (`tasten`, `fenster`) committet UX-03 mit.

## Dateien

Neu: `src/typwahl.rs`, `src/typwahl/liste.rs`, `src/typwahl/zeichnen.rs`, `src/typwahl/tests.rs`, `src/typen/zeichnen.rs`, `src/interaktion/typwahl.rs`.
Geändert: `src/typen.rs`, `src/typen/buero.rs`, `src/typen/herkunft.rs`, `src/typen/probe.rs`, `src/kontext.rs`, `src/interaktion.rs`.
Einzeilige Haken außerhalb des Bereichs: `src/main.rs` (Modul) und `src/flaeche.rs` (`place`), beide in diesem Paket committet. `src/bedienung.rs` (`tasten`, `fenster`) und die Leiste in `src/rahmen/infoleiste.rs` committet UX-03.

## Eigene Tests

| Test | Prüft |
|---|---|
| `typwahl::tests::typliste_zeigt_schichten_dicke_und_sucht` | Einträge, Schichten ergeben Gesamtdicke, Suche |
| `typwahl::tests::wand_mit_typ_zeichnen_wechseln_zuruecknehmen_speichern_oeffnen` | Typ wählen, Wand zeichnen, Dicke und Aufbau, Typwechsel als ein Schritt, Rücknahme und Wiederholung, Typ lösen, Speichern und Wiederöffnen mit erhaltener Vorgabe |
| `typwahl::tests::ohne_vorgabe_zeichnet_wie_bisher` | Unverändertes Verhalten ohne Wahl |
| `typwahl::tests::aussenkante_versetzt_den_zug_und_schliesst_die_ecke` | Außenkante, Eckschluss, Rücknahme der angepassten Vorgängerwand |
| `typwahl::tests::raum_mit_innenkante_in_beiden_ziehrichtungen` | Innenkante beim Raum, Ziehrichtung |
| `typwahl::tests::feste_hoehe_wird_lokale_ausnahme` | Feste Höhe, Typhöhe, ungültige Vorgabe |
| `typwahl::tests::tuer_und_fenster_mit_typ` | Tür- und Fenstertyp mit Breite, Höhe, Brüstung |
| `interaktion::typwahl::typliste_mit_leertaste_t_und_rechtsklick` | Echte Ereignisse: Leertaste, Suche, Enter, T im Zug, T als Türwerkzeug, Rechtsklick „Typ ändern …“, Zeile anklicken, Strg+Z |

## Lauf

17. Dezember 2026, Debug, `cargo test -p kionov-plan --locked --offline typwahl`: **8 bestanden, 0 fehlgeschlagen**. Zur Gegenprobe liefen die vorhandenen Tests mit den Filtern `typen`, `interaktion` und `kontext`: **58 bestanden, 0 fehlgeschlagen** (einschließlich der eigenen). Ein Gesamtlauf fand nicht statt.

## Offen

- **Wechsel von Schichtaufbau zu Typ ohne Aufbau**: Die vorhandene Typprüfung lehnt das ab („W-01 hat einen eigenen Schichtaufbau. Dicke lokal behalten oder zuerst im Detail ändern.“). Die Liste bleibt dann mit der Meldung offen. Ein Wechsel zwischen Typen mit Aufbau und zwischen Typen ohne Aufbau funktioniert. Ob der Wechsel den Aufbau verwerfen darf, ist eine fachliche Entscheidung.

- **Decke/Platte und Dach**: Es gibt im Grundriss noch kein Zeichenwerkzeug und keine Bauteiltypen dieser Klassen im Typbuch. Die Typliste ist darauf vorbereitet (`werkzeug_kind`), sobald BIM-12 ein Werkzeug anbietet.
- **Unterkante mit Versatz**: Das Modell kennt keine Basishöhe je Wand. Die Unterkante liegt daher fest auf dem aktiven Geschoss. Ein Versatz braucht eine Erweiterung der Wandgeometrie (BIM-10).
- **Werte am Zeiger**: Die Maßeingabe am Zeiger (Länge, Winkel per Tab) ist unverändert. Höhe und Versatz werden in der Leiste eingegeben. Eine dritte Tab-Stufe für die Höhe gehört in `masszahl.rs` und ist noch nicht umgesetzt.
- Die Gummiband-Vorschau zeigt beim Zeichnen die Typdicke, aber noch auf der Achse und nicht versetzt.
- Wird die Wahl auf „Ohne Typ“ zurückgesetzt, speichert das Projekt das mit dem nächsten gezeichneten Bauteil.
- Fensterfamilien als Typ sind in der Liste enthalten, aber nicht eigens getestet.
- Fensterprobe am Desktop und Gesamtlauf durch die Koordination.
