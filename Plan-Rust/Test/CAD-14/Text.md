# CAD-14 Text und Beschriftung im Plan

Stand 2026-12-18 · Paket CAD-14, fachlich Vorstufe zu PLN-07 · Arbeitsweise laut Koordination direkt auf `main`, nicht gepusht.

## Was neu ist

Texte sind eigene Planobjekte je Geschoss. Das Modul liegt unter [`src/text.rs`](../../src/text.rs) mit [Bedienung](../../src/text/bedienung.rs), [Zeichnen und Planausgabe](../../src/text/zeichnen.rs), [Infoleiste und Rechtsklickmenü](../../src/text/leiste.rs) und [Tests](../../src/text/tests.rs).

- **Datenmodell.** `Book.texte` hält alle Texte mit ID, Geschoss, Bezugspunkt, Drehung, mehrzeiligem Inhalt, Schriftgröße in Papier-mm, Ausrichtung (links, Mitte, rechts), Rahmen, Hinweislinie und optionalem Bauteilbezug. Ein leeres Verzeichnis wird nicht gespeichert, ältere Projekte lesen sich daher unverändert. Unicode bleibt erhalten, auch ä ö ü ß und italienische Akzente.
- **Papiergröße.** Die Schriftgröße gilt auf dem gedruckten Blatt. Im Modell ist ein Text daher `Größe × Maßstab` groß, bei 3,5 mm und 1:50 also 17,5 cm, bei 1:100 35 cm. Maßgebend ist der Planmaßstab des Projekts (`meta.scale`). Bildschirm, Treffer und PDF verwenden dieselbe Geometrie. Für Zeilenbreiten gelten die Helvetica-Maße der PDF-Ausgabe.
- **Werkzeug.** Palette „Text“ ist freigeschaltet, Kurzbefehl **X**. Das war die einzige freie, naheliegende Taste: T gehört der Tür, A dem Luftauslass. Die Infoleiste zeigt die Modi Text, Hinweis und Beschriftung sowie Größe, Ausrichtung, Rahmen und bei Beschriftungen die Hinweislinie.
  - *Text*: Klick setzt den Text und öffnet ein Eingabefeld direkt im Plan. Enter oder Strg+Enter bestätigt, Umschalt+Enter beginnt eine neue Zeile, Esc verwirft. Ein Klick neben das Feld bestätigt ebenfalls. Ein Klick auf einen vorhandenen Text bearbeitet ihn.
  - *Hinweis*: erst Zielpunkt, dann Textposition. Die Linie endet am Textrahmen, der Pfeil sitzt am Ziel.
  - *Beschriftung*: Wand, Tür, Fenster oder Raum anklicken, dann die Lage. Die Beschriftung hängt mit einem Versatz am Anker des Bauteils. Wände zeigen Typ und Dicke, Öffnungen Typ und Breite × Höhe, Räume Nummer, Name und Fläche. Ändert sich das Bauteil, ändert sich der Text. Wird es verschoben, wandern Beschriftung und Hinweislinie mit, die versetzte Lage bleibt. Fehlt das Bauteil, bleibt der letzte Inhalt mit „(?)“ in Rot stehen.
- **Bearbeiten im Auswahlwerkzeug.** Klick wählt einen Text, Ziehen verschiebt ihn, Doppelklick oder Enter bearbeitet ihn inline, Entf löscht ihn. Die Infoleiste ändert Größe, Ausrichtung, Rahmen, Hinweislinie und Drehung. Das Rechtsklickmenü bietet Bearbeiten, Größe, Rahmen, Hinweislinie, Um 90° drehen, Kopieren und Löschen.
- **Eine Fachoperation.** `text::Auftrag` mit Setzen, Ändern, Verschieben, Drehen, Kopieren und Löschen. `anwenden` prüft den Endstand, `ausfuehren` übernimmt ihn über `Plan::install_ready` als einen Verlaufsschritt. Strg+Z nimmt ihn zurück. Ein Agent schickt denselben Auftrag als JSON, zum Beispiel `{"op":"setzen","text":{"ebene":0,"pos":{"x":1,"y":2},"inhalt":"Abstellraum","groesse":5}}`. Der Journalabschnitt „Texte“ ist eingetragen.
- **Planausgabe.** `planblatt::grundriss` übernimmt Texte, Rahmen, Hinweislinien und Pfeile in Papier-mm. Gedrehte Texte nutzen die vorhandene Drehung der PDF-Marken. Zeichen außerhalb der PDF-Schrift (WinAnsi) werden durch „?“ ersetzt, statt den ganzen Druck abzubrechen.

## Berührungspunkte in gemeinsamen Dateien

Jeweils nur wenige Zeilen, unmittelbar vor der Änderung neu gelesen.

| Datei | Änderung |
|---|---|
| `src/main.rs` | `mod text;` |
| `src/app.rs` | Feld `text: crate::text::Werkzeug`, Startwert, `Plan::tool` beendet das Textwerkzeug |
| `src/detail.rs` | `Book.texte` mit `default` und `skip_serializing_if` |
| `src/journal/ausstattung.rs` | Abschnitt `Texte` für Rücknahme und Verlauf |
| `src/flaeche.rs` | `text_vorrang` vor der Rahmenauswahl, Aufruf `text_eingabe` nach Dach und Decke, `!text` an drei Bedingungen, `texte_zeichnen` nach dem Dach, Fadenkreuz statt Hand |
| `src/kontext.rs` | `Ziel::Text(u32)` und Menüaufruf |
| `src/rahmen/palette.rs` | Texteintrag mit Taste X, Freischaltung, Start und Aktiv-Anzeige |
| `src/rahmen/infoleiste.rs` | Werkzeugtitel und zwei Zweige für die Textleiste |
| `src/bedienung.rs` | Taste X neben N und U |
| `src/planblatt.rs` | `width` und `literal` crateweit sichtbar, Textausgabe in `grundriss` |

Das Textwerkzeug nutzt wie Decke, Dach, Stütze und Treppe intern `Tool::Pan`. Alle starten über `Plan::tool`, das jetzt auch `text.aktiv` zurücksetzt. So beendet jedes andere Werkzeug den Textmodus. Im Auswahlwerkzeug hat ein Zug, der auf einem Text beginnt, Vorrang vor der Rahmenauswahl (`text_vorrang`).

Bedienhinweise aus den Tests: Der Inline-Editor erscheint ein Bild nach dem Klick, sonst zählt das Loslassen der Maus als Klick daneben. Er fordert den Fokus an, bis er ihn hält, und setzt die Schreibmarke ans Textende. Ein Klick daneben bestätigt erst, wenn das Feld den Fokus hat. So schließt das Loslassen des öffnenden Doppelklicks den Editor nicht wieder.

## Tests

`cargo test -p kionov-plan text::` (über den gemeinsamen Wrapper)

Ergebnis am 18. Dezember: 9 bestanden, 0 fehlgeschlagen. Zusätzlich gelaufen: `rahmen::` (6), `planblatt::` (4), `journal::` (10), alle bestanden.

| Test | Prüft |
|---|---|
| `text_setzen_aendern_mit_umlauten_und_akzenten` | Setzen, Ändern, zweizeiliger Satz, Umlaute und Akzente im PDF-Zeichensatz, Ablehnung leerer Texte und unzulässiger Größen ohne Änderung |
| `papiergroesse_bleibt_in_zwei_massstaeben_gleich` | 3,5 mm bei 1:50 und 1:100 in der Planausgabe, 17,5 cm und 35 cm im Modell, PDF mit Umlauten |
| `etikett_folgt_wanddicke_und_lage` | Beschriftung zeigt 30 cm, nach Dickenänderung 36,5 cm, Versatz bleibt beim Verschieben der Wand, gelöschte Wand wird markiert |
| `raumbeschriftung_zeigt_flaeche` | Raum über Punkt, Fläche in m², kein Raum außerhalb |
| `verschieben_drehen_kopieren_loeschen_und_ruecknahme` | alle Aufträge, Treffer im gedrehten Rahmen, fünfmal Strg+Z und Wiederholen |
| `agent_nutzt_dieselben_auftraege` | JSON-Auftrag, unbekannte Felder abgelehnt |
| `speichern_und_wiederoeffnen` | KPLAN speichern und laden mit Drehung, Hinweis und Beschriftung, leeres Verzeichnis nicht gespeichert |
| `bedientest_taste_klick_tippen_enter_doppelklick_ziehen_ruecknahme` | echte Eingaben durch `Plan::ui`: X, Klick, Tippen, Umschalt+Enter, Enter, Esc, V, Doppelklick, Strg+Ende, Strg+Enter, Ziehen, Strg+Z, Klick, Entf |
| `bedientest_hinweis_und_beschriftung` | Hinweis mit zwei Klicks, Beschriftung an der Wand, Rechtsklick öffnet das Textmenü |

## Offen

- Fachliche Abnahme am Desktop mit H1 und einer echten Planausgabe auf Papier. Eine Fensterprobe mit eigenen Bildern habe ich nicht gemacht.
- In `flaeche.rs` ordnet eine andere Sitzung die Werkzeugabfragen gerade neu (Dach zuletzt). Im committeten Stand prüft der Text nach Dach und Decke, in der Arbeitskopie vor Stütze, Treppe und Dach. Beides schließt sich über `Plan::tool` aus.
- Texte hängen wie die mehrschichtigen Decken am Geschossindex. Beim Einfügen oder Entfernen eines Geschosses werden sie noch nicht umnummeriert.
- Bildschirmschrift ist Inter, das PDF nutzt Helvetica. Zeilenbreiten können am Bildschirm leicht abweichen, die Lage des Bezugspunkts stimmt. Sehr große Schriften begrenzt der Bildschirm auf 160 px.
- Während der Inline-Bearbeitung steht das Eingabefeld waagerecht, auch bei gedrehten Texten.
- Schnitt, Ansichten und 3D zeigen noch keine Texte. Texte in Planblättern (PLN-07) und Beschriftungsstile im Bürostandard folgen.
- Mehrfachauswahl von Texten und Kopieren per Ziehen mit Zusatztaste fehlen.
