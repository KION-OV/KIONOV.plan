# UX-03 · CAD-Arbeitsoberfläche

Stand 18. Dezember 2026 · Paket neu, in der Roadmap noch nicht angelegt · Umsetzung im Code, Fensterprobe und Gesamttest durch die Koordination offen

## Ausgangslage

Dietmars Urteil: Die Oberfläche von KIONOV.plan ist noch kein Layout für eine BIM/CAD-Software. Sie ist zu kompliziert und zu umständlich, und es fehlen Funktionen. Vorbilder sind Archicad, Revit und Vectorworks, nur einfacher und im KIONOV-Design.

## Vorher

Im Grundriss lagen über der Zeichenfläche drei waagerechte Leisten übereinander.

| Bereich | Inhalt vorher |
|---|---|
| Kopf (60 px) | Menüschalter, Marke, Suche, Projekttitel, Revision, Speichern, Datei-Menü, KI und Konto |
| Ansichtsleiste (46 px) | Geschosswahl, „Haus aufbauen“, Grundriss / 3D / Schnitt, Teilen, drei Fachmenüs **Bauteil**, **Ändern**, **Bibliothek**, Eigenschaften, Aufgaben, Schnittlinie A–A |
| Werkzeugleiste (56 px) | Elf gleichrangige Knöpfe in einer Reihe: Auswahl, Wand, Raum, Tür, Fenster, Linie, Kreis, Maß, Leuchte, Luft, Hand. Dazu Rückgängig, Wiederholen, Raumflächen |
| Links | Bereichsnavigation, bei 1440 px aufgeklappt (224 px) |
| Rechts | Eigenschaften. Beim Zeichnen wiederholten sich hier Stärke, Höhe und Breite. |

Probleme: Decke, Dach und Treppe waren nur über das Menü „Bauteil“ erreichbar, Stütze und Text fehlten. Dieselben Befehle standen in Fachmenü, Rechtsklick und Befehlssuche. Die Werkzeugparameter erschienen erst rechts und dort doppelt. Bei 1440 × 900 blieben über der Zeichnung rund 160 px für Leisten.

## Nachher

| Bereich | Inhalt nachher |
|---|---|
| Kopf (60 px) | unverändert nach KIONOV-Standard |
| Links außen | Bereichsnavigation. Im Grundriss startet sie als Symbolleiste (72 px) und klappt per Klick auf (224 px). In den anderen Bereichen gilt wie bisher der Standard. |
| Links, CAD-Spalte (200 px oder 64 px mit Rand) | **Werkzeugpalette** in vier Gruppen mit Symbol, Name und Kurzbefehl. Darunter der **Projektbrowser**. Die breite Spalte erscheint, wenn neben Navigation, Spalte und Eigenschaften (340 px) mindestens die halbe Fensterbreite für die Zeichnung bleibt: bei 1280 × 720 und bei 1440 × 900 mit eingeklappter Navigation, ab etwa 1530 px auch mit aufgeklappter Navigation. Sonst steht die Palette als Symbolleiste mit Kurzbefehlen da. Bleiben neben der Navigation weniger als 860 px, entfällt die Spalte, damit Ansichtsleiste und Eigenschaften vollständig bleiben. |
| Über der Zeichenfläche | **Ansichtsreiter** Grundriss · 3D · Schnitt mit Petrol-Unterstrich, daneben Teilen, rechts Eigenschaften, Aufgaben, A–A |
| Darunter, Infoleiste (42 px) | Aktives Werkzeug mit Symbol und Name, Typ, Referenzlinie und Oberkante aus der Typwahl (UX-04), Stärke oder Breite, Geometriemethode **Einzeln · Zug · Rechteck**. Rechts Rückgängig, Wiederholen, Raumflächen. |
| Rechts | Eigenschaften der Auswahl. Beim Zeichnen nur noch der nächste Schritt, Live-Maße und „Zug beenden / schließen“. |
| Unten | Statuszeile unverändert, KI-Auftragszeile unverändert |

Die Leisten über der Zeichnung sind von 102 px auf 88 px gesunken. Die drei Fachmenüs entfallen.

### Werkzeugpalette

| Gruppe | Werkzeug | Taste | Fachoperation |
|---|---|---|---|
| Auswahl | Auswahl | V | `Tool::Select` |
| Bauteile | Wand | W | `Tool::Draw(Wall)` |
| | Tür | T | `Tool::Draw(Door)` |
| | Fenster | F | `Tool::Draw(Window)` |
| | Decke | N (neu) | Editor „Platten und Dächer“ (`Action::Volumes`) |
| | Dach | U (neu) | derselbe Editor |
| | Treppe | G | `Action::Stairs`, gerade Treppe im Grundriss |
| | Stütze | – | noch nicht umgesetzt, sichtbar und gesperrt |
| | Raum | R | `Tool::Box`, vier Wände über zwei Ecken |
| Dokumentation | Bemaßung | M | `Tool::Draw(Dim)` |
| | Text | – | noch nicht umgesetzt, sichtbar und gesperrt |
| | Schnitt | S | Schnittfläche neben dem Grundriss (`split_section`) |
| Zeichnen | Linie | L | `Tool::Draw(Line)` |
| | Kreis | K | `Tool::Draw(Circle)` |

Alle bisherigen Kurzbefehle bleiben gültig, auch E (Leuchte), A (Luftauslass), H (Hand), Z, O, B, J, D und P. Leuchte, Luftauslass und Hand stehen nicht mehr in der Palette, sondern in der Befehlssuche und am Rechtsklick. Bei schmaler Spalte zeigt die Palette nur Symbol und Taste, bei niedriger Spalte (unter 820 px) Kacheln zu je vier.

### Projektbrowser

| Gruppe | Einträge |
|---|---|
| GESCHOSSE | Alle Geschosse von oben nach unten mit Höhenlage, Klick wechselt das Geschoss. „Anordnen …“ und „Haus aufbauen“. Ohne Gebäude „Gebäude anlegen“. |
| ANSICHTEN | Perspektive und Rendering …, Detail der Auswahl |
| SCHNITTE | Gespeicherte Schnittlinien. Klick zeigt die Schnittfläche mit dieser Linie. |
| PLÄNE | Planbuch …, PDF, IFC und Listen … |
| LISTEN | Raumbuch … mit Markierung bei offener Zuordnung, Bauteiltypen … |

Gruppen lassen sich zuklappen. Grundriss, 3D und Schnitt stehen bewusst nur als Reiter über der Zeichenfläche.

### Weniger Menüs, keine doppelten Wege

| Früher im Fachmenü | Jetzt |
|---|---|
| Gerade Treppe, Platten und Dächer | Palette |
| L- und U-Treppe, Gründung, Profile, Körper aus Profil, Möbel | Befehlssuche (Strg+K), Treppe zusätzlich am Rechtsklick |
| Am Bauteil ändern, Umformen, Versatz, Trimmen, Körper verschneiden, Maßbindungen | Rechtsklick und Eigenschaften der Auswahl, alles in der Befehlssuche |
| Bauteiltypen, Raumbuch | Projektbrowser |
| Bauteilbibliothek, Fensterfamilien, Bürovorlagen | Befehlssuche |
| Stärke, Höhe, Breite in den Eigenschaften | nur noch Infoleiste |
| Geschosswahl und Haus aufbauen in der Ansichtsleiste | Projektbrowser. Ohne breite Spalte bleiben sie in der Ansichtsleiste. |

### Kettenzeichnen

„Zug“ setzt wie bisher den Endpunkt als Anfang der nächsten Wand oder Linie. „Einzeln“ beendet den Zug nach jedem Segment. Die Umschaltung greift nach dem Platzieren und ändert keine Fachoperation. „Rechteck“ wechselt zum Raumwerkzeug.

## Weiterverwendet, nicht neu erfunden

Fachoperationen über `Plan::tool` und `run_entry_action`, Rücknahme über `history`, Arbeitsbereiche (`bereich.rs`, die Spalte blendet sich bei offenem Bereich aus), Rechtsklickmenüs (`kontext.rs`), Maßeingabe am Zeiger (`masszahl.rs`, `feldeingabe.rs`) und die Typwahl aus UX-04 (`typwahl::leiste`).

## Geänderte Dateien

- neu `src/rahmen.rs`, `src/rahmen/palette.rs`, `src/rahmen/infoleiste.rs`, `src/rahmen/browser.rs`, `src/rahmen/symbole.rs`
- `src/arbeitsplatz.rs` · CAD-Spalte, Ansichtsreiter, Fachmenüs entfernt
- `src/bedienung.rs` · Infoleiste statt Werkzeugreihe, Tasten N und U, Kettenzeichnen
- `src/menue.rs` · Fachmenüs entfernt, Statuszeile unverändert
- `src/inspektor/zeichnen.rs` · doppelte Maßfelder entfernt, Typwahl in die Infoleiste verlegt
- `src/app.rs` · Zustand `rahmen`
- `src/main.rs` · Modulzeile

## Eigene Tests

- `rahmen::tests::spalte_wird_im_schmalen_fenster_zur_symbolleiste`
- `rahmen::tests::einzelsegmente_beenden_nur_begonnene_zuege`
- `rahmen::palette::tests::palette_enthaelt_alle_cad_werkzeuge_mit_eindeutigen_tasten`
- `rahmen::palette::tests::zeichenwerkzeuge_entsprechen_den_bisherigen_tasten`
- `rahmen::browser::tests::geschosse_stehen_von_oben_nach_unten`

Ergebnis siehe Abschnitt Prüfstand.

## Prüfstand

Stand 18. Dezember 2026, GNU-Toolchain mit Zig-Adapter, `--locked --offline`:

- `cargo check -p kionov-plan --tests`: fehlerfrei. Zwei Warnungen stammen aus der gemeinsamen Bibliothek (`anschluesse.rs`), keine aus UX-03.
- Eigene Tests (Filter `rahmen`): 10 bestanden, davon 5 aus UX-03 und 5 weitere mit „rahmen“ im Namen.
- Angrenzende Oberflächentests nach Filter: `teilung` 14, `ausgabe` 80, `typwahl` 8, `bedienung` 1, `inspektor` 4, `einstieg` 20, `ebenen` 3, `menue` 2, `kontext` 7. Alle bestanden.
- Zwei Prüfungen schlugen zunächst fehl und führten zu Korrekturen:
  - `einstieg::…::bereiche_und_auswahl_bleiben_auch_schmal_bedienbar` verlangt die aufgeklappte Navigation bei 1440 px, eine größere Zeichenfläche beim Einklappen und „Eigenschaften“ bei 720 px. Deshalb gilt jetzt die Platzregel für die Spalte, die Spaltenbreite ist 184 px plus Rand, und unter 860 px neben der Navigation entfällt die Spalte.
  - `ausgabetest::design_workshop_navigation_at_laptop_and_desktop_widths` fand bei 1024 px „Mehr“ in den Eigenschaften nicht. Die Spalte verringert die Schwelle für den Inspektor nicht mehr.
- Nachtrag aus dem Release-Gesamtlauf der Koordination: `moebel::tests::moebel_handzeichnung` schlug fehl. Ursache war die CAD-Spalte im Möbeleditor. Der Editor zeichnet die Möbel in seinem eigenen Rahmen, während die Raumbeschriftungen mit der schmaleren Zeichenfläche wanderten. Ein Klick auf „Wohnen“ setzte den Sessel deshalb 1,7 m weiter rechts ab. Die Spalte bleibt jetzt im Möbeleditor aus, der Test ist unverändert. Danach `moebel` 81 bestanden (1 ignoriert), `rahmen` 10, `einstieg` 20 und `design_workshop_navigation` 1.
- Nachtrag aus der Fensterprobe 720 px: Mit dem Wandwerkzeug war der Grundriss nur ein Punkt am unteren Rand. Die Typwahl in der Infoleiste brach in der schmalen Leiste mehrzeilig um. Das Panel wuchs dadurch um rund 280 px, und die Einpassung lief auf eine nur etwa 130 px hohe Zeichenfläche. Die Typwahl steht jetzt einzeilig in der waagerecht scrollenden Leiste. Neuer Test `rahmen::tests::gebaeude_bleibt_im_kleinen_fenster_eingepasst` (720 × 640, 1024 × 620, 1440 × 900). Danach waren alle angrenzenden Testgruppen grün. In der Fensterprobe `--fensterprobe=720 --pruefab=197` mit dem Release-Build zeigen „Masseingabe“ und „Wandmenue“ den eingepassten Grundriss.
- Keinen Gesamtlauf, die Fensterprobe nur bei 720 px. Beides übernimmt die Koordination.

## Offene Abweichungen

1. **Stütze und Text** sind in der Palette sichtbar, aber gesperrt. Es gibt dafür noch keine Fachoperation und kein Bauteil im Kern.
2. **Decke und Dach** öffnen denselben Editor „Platten und Dächer“. Ein eigenes Deckenwerkzeug im Grundriss sollte BIM-12 liefern. Einstieg dafür ist `Plan::werkzeug` in `rahmen/palette.rs`.
3. **3D, großer Schnitt, Treppe, Detail, Technik und Ausgabe** behalten ihr bisheriges Layout ohne CAD-Spalte. Archicad zeigt die Werkzeugpalette auch dort.
4. **Schnitt-Werkzeug** zeigt die Schnittfläche. Die Schnittlinie setzt man wie bisher mit „Schnittlinie“ in der Fläche. Ein direktes Zeichnen über die Palette braucht eine Freigabe von `LineTool` in `flaeche/teilung.rs`.
5. **Pläne im Browser** führen ins Planbuch. Einzelne Blätter lassen sich noch nicht direkt öffnen, weil die Blattliste in `planbuch.rs` privat ist.
6. **Navigation im Grundriss eingeklappt (erledigt, Entscheidung Dietmar vom 18.12.2026: „Ja, eingeklappt“)**: Im Grundriss mit CAD-Spalte startet die Navigation als Symbolleiste. Bei 1440 × 900 sind Werkzeugpalette und Projektbrowser damit sofort sichtbar. Der erste Klick auf den Navigationsschalter klappt die Navigation auf und speichert die Wahl. Danach gilt der bisherige Wechsel Aufgeklappt, Symbole, Aus. 3D, Schnitt und die anderen Arbeitsbereiche starten weiter nach Standard aufgeklappt. Das ist eine dokumentierte Ausnahme vom Standard, Abschnitt Links. Umsetzung in `Plan::grundriss_eingeklappt` (`arbeitsplatz.rs`). Angepasst sind `einstieg::…::bereiche_und_auswahl_bleiben_auch_schmal_bedienbar` (aufgeklappte Navigation in 3D, eingeklappt im Grundriss, Wechsel von Hand) und `navigation_merkt_sich_ihren_zustand_ohne_projektinhalt` (der erste Klick klappt auf). Fensterprobe `--pruefab=197` bei 1440 und 1024 mit dem Release-Build angesehen: Grundriss eingepasst, bei 1440 Navigation eingeklappt mit Projektbrowser.
7. **Fensterprobe** bei 1440 × 900, 1280 × 720 und 720 px Arbeitsbereich steht aus. Sie erfolgt mit dem Gesamttest der Koordination.
8. **Kleines Fenster (720 px)**: Ohne CAD-Spalte wählt man Werkzeuge über Kurzbefehle, die Befehlssuche und den Rechtsklick. Die Infoleiste zeigt weiterhin das aktive Werkzeug. Ein aufklappbares Werkzeugmenü über dem Inhalt nach Standard fehlt noch.
9. Die Infoleiste scrollt bei sehr langen Typangaben waagerecht, statt umzubrechen.
