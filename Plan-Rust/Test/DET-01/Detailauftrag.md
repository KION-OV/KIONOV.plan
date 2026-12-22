# DET-01 · Detailauftrag nach Änderung

Stand 20. Dezember 2026 · Paket DET-01 · Sitzung im parallelen Lauf auf `main` · Voraussetzungen KER-06 und BIM-14

## Worum es geht

Ändert sich eine Wand, ein Fenster, ein Wandaufbau oder die Geschossplatte, erkennt KIONOV.plan, welche Anschlüsse davon betroffen sind, und meldet sie als offenen Detailauftrag. Das Modell ändert dabei kein Detail selbst. Wer den Auftrag bearbeitet, sieht den Ausgangsstand, den aktuellen Stand und die geänderten Merkmale. Ein Vorschlag, egal ob von Hand oder vom Agenten, gilt nur für genau den Stand, aus dem er entstanden ist.

Damit steht die Grundlage für DET-02 (Laibung, Sturz und Sohlbank aus Fenstertyp, Wandaufbau und Einbaulage) und KI-10 (Konstruktionsagent).

## Umsetzung

| Teil | Datei | Aufgabe |
| --- | --- | --- |
| Register und Erkennung | [`src/detailauftrag.rs`](../../src/detailauftrag.rs) | `Register` im Projektbuch, `nachfuehren` nach jeder Modelländerung, Fachoperation `Befehl` |
| Anzeige | [`src/detailauftrag/anzeige.rs`](../../src/detailauftrag/anzeige.rs) | Abschnitt „Nach Änderung prüfen“ in den Detailaufträgen und am geöffneten Bauteil |
| Fensterprobe | [`src/detailauftrag/probe.rs`](../../src/detailauftrag/probe.rs) | Vier Bilder am Wohnhaus, schließen an die Bedienbilder an |
| Abnahmefälle | [`src/detailauftrag/tests.rs`](../../src/detailauftrag/tests.rs) | Zehn Rust-Tests |

Einhängepunkte in gemeinsamen Dateien, jeweils mit `DET-01` markiert: `main.rs` (Modul), `detail.rs` (Feld `detailauftraege` im Projektbuch und Prüfung beim Laden), `journal.rs` (`Clock::next`, `Step::detailauftraege`), `journal/ausstattung.rs` (Feld im Verlauf und Zusatz für den Öffnungs-Schnellweg), `app.rs` (`install_state` und `replace_opening`), `detail_ui.rs` (Liste, Bauteilaufträge, Zähler im Schalter), `fensterprobe.rs` (Schritte nach den Bedienbildern).

### Welche Anschlüsse ein Bauteil hat

Es gelten dieselben Anschlüsse wie in der Detailansicht:

| Bauteil | Anschlüsse |
| --- | --- |
| Fenster | Fensterbank (D 01), Laibung (D 02), Sturz (D 03) |
| Massive Wand ab 16,5 cm im EG | Sockel (D 04) |
| Massive Wand ab 16,5 cm im OG und darüber | Deckenrand (D 05) |
| Dünnere Innenwände, Türen | keine eigenen Anschlüsse (gleiche Grenze wie bei der automatischen Detailausarbeitung) |

### Merkmale je Anschluss

Jeder Anschluss hat eine Liste lesbarer Merkmale, gerundet auf die Zeichengenauigkeit. Nur was den Schnitt bestimmt, zählt. Die Lage eines Fensters in der Wand gehört nicht dazu.

| Anschluss | Merkmale |
| --- | --- |
| alle | Wanddicke, Tragschicht, Dämmung, Innen- und Außenputz |
| Fensteranschlüsse | Rahmentiefe, Einbautiefe, Montagefuge, Überdämmung |
| Fensterbank | Fensterbreite, Brüstungshöhe, Auskragung und Neigung der Fensterbank |
| Laibung | Fensterhöhe |
| Sturz | Fensterbreite, Sturzhöhe, Wandhöhe, Sturzmaß |
| Sockel und Deckenrand | Wandhöhe, Rohdecke, Estrich, Trittschall, Belag. Beim Sockel zusätzlich Perimeterdämmung, Bodenplatte und Wandfuß |

### Ablauf

1. Jede Übernahme ins Modell (`install_state`) und der schnelle Weg für eine einzelne Öffnung (`replace_opening`) rufen `Register::nachfuehren` auf, bevor der Verlaufsschritt entsteht.
2. Nur Geschosse mit geänderten Bauteilen, Aufbauten, Wandfüßen oder Platten werden gelesen. Kandidaten sind geänderte Wände und Fenster sowie alle Fenster einer geänderten Wand.
3. Unterscheiden sich die Merkmale eines Anschlusses vor und nach der Änderung, entsteht ein Auftrag mit dem alten Stand als Ausgang. Gibt es schon einen, wird nur der aktuelle Stand fortgeschrieben.
4. Stimmt der aktuelle Stand wieder mit dem Ausgang überein, entfällt der Auftrag. Entfällt das Bauteil, entfallen seine Aufträge.
5. Ein in der Detailansicht übernommenes Detail (neuer Eintrag im Detailverlauf) erledigt die Aufträge dieses Bauteils.
6. Das Register gehört zum Projektbuch. Es wird gespeichert, geladen, beim Laden geprüft und über den Verlauf zurückgenommen. Ein Projekt ohne Aufträge schreibt keinen Eintrag.

### Fachoperation für Hand und Agent

`Befehl` gibt es in drei Formen. Die Schaltflächen der Anzeige und der Agent nutzen denselben Weg `Plan::detailauftrag`, der über `commit_identified` und damit über das Journal läuft.

```json
{"befehl":"erledigt","teil":19,"anschluss":"sturz","durch":"hand"}
{"befehl":"bauteil_erledigt","teil":19,"durch":"agent"}
{"befehl":"vorschlag","teil":19,"anschluss":"sturz","stand":"3f33f02b…","text":"Sturz verlängern","durch":"agent"}
```

- **Erledigt** macht den aktuellen Stand zum neuen Ausgang. Am Detail ändert sich nichts. Das Register merkt sich die letzten 64 Abschlüsse mit Stand, Revision und Herkunft.
- **Vorschlag** wird nur angenommen, wenn `stand` dem aktuellen Stand entspricht. Eine verspätete Antwort zu einem älteren Stand wird abgewiesen und ändert nichts. Ändert sich das Bauteil nach dem Vorschlag, wird der Vorschlag verworfen und als „veraltet“ gezählt.

Daraus folgt die Abnahme der Roadmap: Je Anschluss gibt es höchstens einen Auftrag und höchstens einen aktuellen Vorschlag.

## Tests

Zehn Rust-Tests unter `detailauftrag::tests`, alle bestanden:

| Test | Belegt |
| --- | --- |
| `breiteres_fenster_meldet_fensterbank_und_sturz` | Breite 1,20 → 1,40 m meldet genau Fensterbank und Sturz, nicht die Laibung. Grund lesbar, Ausgangsrevision gebunden |
| `unbeteiligte_aenderungen_loesen_keinen_auftrag_aus` | Fenster in der Wand verschieben und 10-cm-Trennwand verschieben erzeugen keinen Auftrag |
| `hoeheres_fenster_betrifft_laibung_und_sturz_aber_nicht_das_andere_fenster` | Höhe 1,30 → 1,50 m meldet Laibung und Sturz, das zweite Fenster bleibt unberührt |
| `zwei_rasche_aenderungen_und_ruecknahme_liefern_hoechstens_einen_auftrag` | Zwei Änderungen ergeben einen Auftrag mit zwei Änderungen und dem Grund 1,20 → 1,60 m. Rückkehr auf 1,20 m löscht ihn. Rückgängig und Wiederholen stellen das Register mit zurück |
| `geaenderter_wandaufbau_betrifft_wand_und_ihre_fenster` | Dämmung +20 mm meldet Sockel der Wand und alle drei Anschlüsse des Fensters in dieser Wand, nicht das Fenster in der Gegenwand |
| `neue_wand_wird_vorgemerkt_und_beim_loeschen_entfernt` | Neu gezeichnete Wand erhält einen Auftrag „Neu gezeichnet“, Löschen entfernt ihn |
| `hand_und_agent_verwenden_dieselbe_fachoperation` | Gleiches Ergebnis von Hand und aus JSON, Herkunft unterschieden, Rücknahme möglich, unbekannter Anschluss ändert nichts |
| `vorschlag_bleibt_an_seinen_stand_gebunden` | Vorschlag zum aktuellen Stand gilt, nach weiterer Änderung verworfen, verspätete Antwort abgewiesen, danach genau ein aktueller Vorschlag |
| `register_wird_gespeichert_und_geladen` | Speichern und Laden erhalten das Register. Leeres Register erscheint nicht in der Datei |
| `uebernommenes_detail_erledigt_die_auftraege_des_bauteils` | Ein neuer Eintrag im Detailverlauf schließt die Aufträge des Fensters ab |

Gesamtlauf `cargo test --workspace --locked --offline --release` im gemeinsamen Arbeitsbaum: Hilfsbibliotheken 46, 18 und 50 bestanden. Anwendung 1.372 bestanden, 1 fehlgeschlagen, 68 ignoriert. Der Fehler `schnittbild::ausbau::tests::innenausbau_im_schnitt` („Aufbau 2.91 m“) liegt in der noch unversionierten BIM-17-Arbeit (`src/schnittbild/ausbau.rs`) und berührt das Register nicht. Ein erster Gesamtlauf brach während paralleler Builds mit Code 253 ohne Ergebniszeile ab. Die Wiederholung lief vollständig durch.

## Bilder aus der Fensterprobe

`target\release\kionov-plan.exe --fensterprobe=<Breite> --pruefab=226` am Wohnhaus „Wohnhaus mit Anbau“. Fenster 19 im EG wird zweimal um 20 cm verbreitert, der Agent hinterlegt einen Sturzvorschlag, danach wird das Fenster von Hand um 10 cm schmaler. Der Startschritt 226 ergibt sich aus den 29 Bedienbildern zum Zeitpunkt der Probe. Kommen dort Bilder hinzu, verschiebt er sich.

| Schritt | 1440 × 900 | 720 × 640 |
| --- | --- | --- |
| Liste nach zwei Änderungen | ![Liste 1440](Liste-1440.png) | ![Liste 720](Liste-720.png) |
| Detail Sturz mit den Aufträgen des Fensters | ![Detail 1440](Detail-1440.png) | ![Detail 720](Detail-720.png) |
| Agentenvorschlag am aktuellen Stand | ![Vorschlag 1440](Vorschlag-1440.png) | ![Vorschlag 720](Vorschlag-720.png) |
| Nach weiterer Handänderung veraltet | ![Veraltet 1440](Veraltet-1440.png) | ![Veraltet 720](Veraltet-720.png) |

Die Bilder liegen hier im Ordner. Die Läufe mit 1280 × 720 und 1024 × 620 liegen lokal unter `Test/Fenster/0.9.9/` (nicht versioniert). Geprüfte Programmdatei SHA-256 `DCADC922F669C8A2CDF7C07528FD8AA50B7D66CD44CE59523D010C0D7ED3ED4F`, Arbeitsbaum mit parallelen Änderungen anderer Pakete.

### Abgleich mit dem KIONOV-App-Standard

- Einstieg: Schalter „2 zu prüfen“ oben rechts im Arbeitsbereich, auch in der Detailansicht. Er öffnet die vorhandene Leiste „Detailaufträge“ rechts.
- Rechts erscheinen Bauteil, Anschluss, Geschoss, Grund, Stand und Revision. Die Folgeaktion „Detail öffnen“ ist hervorgehoben, „Geprüft“ ist die zweite Handlung. In der Detailansicht heißt die Hauptaktion „Anschluss zeigen“.
- Ein gültiger Vorschlag ist grün und mit Text beschriftet, ein verworfener in Warnfarbe mit Text. Keine Aussage nur über Farbe.
- 720 px: Die Leiste bleibt bedienbar, die Liste scrollt innerhalb von 260 px. In der Detailansicht schieben zwei Aufträge die Aufbaufelder nach unten. Sie bleiben über die Leiste erreichbar.
- Nicht von DET-01: Bei 720 px überlagern sich unter dem Detail „Maße in mm“ und „Entwurfsstudie“.

## Zweiter Durchgang: Agentenkanal und Hintergrundbearbeitung

**Agentenkanal.** Fragt der Agent ein Detail an, enthält seine Anfrage die vorgemerkten Anschlüsse des Bauteils mit Name, Stand und Grund (`Register::fuer_agent`). Seine Antwort läuft über dieselbe Fachoperation wie eine Handeingabe: Je offenem Anschluss entsteht ein `Befehl::Vorschlag` mit dem Stand, den Bauteil und Aufbau beim Start der Anfrage hatten (`stand_fuer`). Der Vorschlag wird nur hinterlegt. Modell, Aufbau und Detailverlauf bleiben unverändert, bis jemand ihn in der Detailprüfung übernimmt.

**Ausgangsstand.** Kommt die Antwort erst nach einer weiteren Änderung zurück, gilt sie als veraltet. Bei einem automatisch vorgemerkten Bauteil wird sie verworfen und das Bauteil neu vorgemerkt. Bei einer ausdrücklichen Anfrage bleibt der Entwurf sichtbar, trägt aber den Hinweis „Der Vorschlag gehört zu einem älteren Modellstand“ und ist nicht freigabefähig.

**Hintergrundbearbeitung.** „Beim Zeichnen mitarbeiten“ liest jetzt das Register statt eines eigenen Bauteilvergleichs. Vorgemerkt wird nur ein Bauteil mit neuem oder geändertem Auftrag. Ein Fenster verdrängt den automatischen Eintrag seiner Wand. Rückgängig, ein geprüfter Anschluss oder eine Rücknahme der Änderung entfernen automatische Einträge ohne offenen Auftrag. Ausdrückliche Anfragen bleiben erhalten. Die Leiste zeigt je Auftrag, ob der Agent gerade daran arbeitet, ob er vorgemerkt ist oder ob ein Entwurf in der Detailprüfung wartet.

**Kein Journalschritt im Hintergrund.** Ein Vorschlag aus dem Hintergrund wird direkt im Register hinterlegt und nicht als eigener Schritt ins Journal geschrieben. Sonst würde eine Agentenantwort die Handschritte der Person aus Rückgängig und Wiederholen verdrängen. Die Handaktionen „Geprüft“ und „Übernehmen“ bleiben Journalschritte.

**Fensterprobe.** Jeder Probeschritt setzt Agentenpanel, offenen Vorschlag, Warteschlange und Hintergrundbearbeitung selbst zurück und baut den benötigten Zustand bei Bedarf neu auf. Die Probe hängt damit nicht mehr davon ab, dass ein vorheriger Bildschritt (BIM-17, UX-06) aufräumt. Ein Test lässt die Probe von jedem Startschritt aus laufen.

Neue Tests in `src/detailauftrag/tests.rs`:

| Test | Prüft |
| --- | --- |
| `hintergrund_plant_nur_geaenderte_anschluesse` | Nur das geänderte Fenster wird vorgemerkt, nicht seine Wand und nicht das andere Fenster |
| `hintergrund_folgt_rueckgaengig_und_geprueftem_anschluss` | Rückgängig und „Geprüft“ entfernen den automatischen Eintrag |
| `ausdruecklicher_auftrag_bleibt_bei_ruecknahme_erhalten` | Eine ausdrückliche Anfrage bleibt bei einer Rücknahme in der Warteschlange |
| `agent_sieht_die_vorgemerkten_anschluesse` | Die Anfrage nennt Anschluss, Stand und Grund |
| `agentenvorschlag_wird_an_den_ausgangsstand_gebunden_und_nicht_uebernommen` | Vorschlag mit Ausgangsstand hinterlegt, Modell, Aufbau und Journal unverändert |
| `veralteter_agentenvorschlag_wird_verworfen_und_neu_vorgemerkt` | Verspätete automatische Antwort wird verworfen, das Bauteil neu vorgemerkt |
| `veralteter_ausdruecklicher_auftrag_ist_nicht_freigabefaehig` | Verspätete ausdrückliche Antwort trägt den Veraltet-Hinweis |
| `bildprobe_haengt_nicht_vom_vorigen_schritt_ab` | Probe läuft von jedem Startschritt aus, auch mit offenem Agentenzustand |

**Einbaulage.** Fensteranschlüsse tragen zusätzlich die Merkmale „Wand“ und „Versatz zur Wandachse“. Ein Wechsel der Wand oder ein Versatz quer zur Wand ändert den Schnitt und erzeugt einen Auftrag. Ein Verschieben entlang der Wand bleibt wie im ersten Durchgang ohne Auftrag.

Der Test `linked_changes_auto_schedule` in `studio.rs` prüfte die alte bauteilweise Vormerkung und ist durch diese Tests ersetzt. Der Test `anschlussserie::tests::automatische_lageaenderung_uebergibt_delta_an_echten_auftragsweg` verschob ein Fenster nur entlang der Wand. Er hebt jetzt zusätzlich die Brüstung um 5 cm und prüft weiter, dass das Lagedelta „Δy +80.0“ im Auftrag des Agenten ankommt.

Gesamtlauf `cargo test --workspace --locked --offline --release` im gemeinsamen Arbeitsbaum am 20. Dezember: Hilfsbibliotheken 46, 18 und 50 bestanden. Anwendung 1.414 bestanden, 0 fehlgeschlagen, 68 ignoriert. DET-01 mit 18 Tests grün. Die Fensterbilder wurden in diesem Durchgang nicht neu aufgenommen. Die Bilder oben zeigen den Stand des ersten Durchgangs. Der Startschritt der Probe liegt nach dem neuen UX-06-Bild jetzt bei 227.

## Offene Punkte

- **Praxistest** mit einem Architekten steht aus. Deshalb „In Prüfung“.
- **Externer Agentenkanal**: Der lokale Detailagent ist angeschlossen. Ein externer Agent über JSON (`Befehl::aus_json`) ist getestet, aber noch nicht im Agentenpanel (UX-06) angebunden. Das gehört zu KI-10.
- **Fensterprobe UX-06**: Die Zeile `p.proposal = None` im ersten Probeschritt ist durch das neue Zurücksetzen überflüssig. Sie gehört zu UX-06 und bleibt bis zu deren Abstimmung stehen.
- **Weitere Auslöser**: Dach, Treppe, Innenausbau (BIM-17), Stützen und Verschattung lösen noch keine Detailaufträge aus. Bei Türen gibt es keine Anschlüsse. Die Merkmalsliste je Anschluss lässt sich dafür erweitern.
- **Stand-Kennung**: Die achtstellige Prüfsumme ist eindeutig, aber für Menschen wenig sprechend. Sie dient vor allem dem Agenten.
- **Planblätter**: Freigegebene Detailblätter werden nicht automatisch als geändert markiert. Das bleibt beim Planbuch (PLN-01) und den Revisionen.
