# ELT-09 · Stromlaufplan

Bericht vom 26. Dezember 2026. Das Paket baut auf [ELT-04](../ELT-04/Verteilung.md), [ELT-05](../ELT-05/Verlegeweg.md) und [ELT-08](../ELT-08/Schutzkonzept.md) auf. Alle Daten sind synthetisch.

**Alle 16 Tests dieses Pakets bestanden am 26. Dezember 2026 im Release-Build.** Einzelheiten stehen unter [Prüflauf](#prüflauf). Eine fachliche Gegenprobe steht aus.

## Umfang

Der Stromlaufplan entsteht aus den vorhandenen Verteilern, Stromkreisen, Leitungen und Schutzgeräten. Er wird nie gespeichert und kann deshalb nicht vom Modell abweichen.

- **Schema.** Je Verteiler Einspeisung, Schienen, Fehlerstromschutz, Überstromschutz, Klemmen, Leitung und Verbraucher auf A3. Sieben Abgänge passen auf ein Blatt, weitere stehen auf Folgeblättern.
- **Kennzeichen.** Sie folgen aus Einbauort und Nummer, siehe [Kennzeichen](#kennzeichen). Ein Wechsel des Verteilers ändert nur die Kennzeichen des betroffenen Stromkreises.
- **Klemmenliste.** Klemme, Leiter, Anschluss innen, Stromkreis, Leitung, Querschnitt und Ziel.
- **Betriebsmittelliste.** Jede Angabe mit Quelle und Stand.
- **Offene Punkte.** Fehlende Angaben stehen als „offen“ in Schema und Listen. Widersprüche sind rot. Geschätzt wird nichts.
- **Planstand.** „Stand festhalten“ merkt Prüfsummen des Plans je Verteiler und Stromkreis. Jede spätere Abweichung kennzeichnet ihn sofort als veraltet und nennt die geänderten Teile. Ein Widerspruch verhindert das Festhalten. Der Planstand ist keine Freigabe.
- **Ausgabe.** Das Projektpaket enthält `Stromlaufplan.pdf`, `Klemmenliste.csv` und `Betriebsmittel.csv`. Auf jedem Blatt und in jeder Zeile steht „Planungsunterlage ohne fachliche Freigabe“.

## Neue Angaben im Modell

Drei Zuordnungen fehlten bisher und sind im vorhandenen Modell ergänzt. Ältere Projekte bleiben lesbar.

| Angabe | Ort |
|---|---|
| Gemeinsames Fehlerstrom-Schutzgerät mit Quelle | Verteiler, Zuordnung am Stromkreis |
| Klemmenleiste und Klemme je Leiter | Stromkreis |
| Festgehaltener Planstand | Elektroverteilung |

Der Bemessungsfehlerstrom bleibt wie in ELT-08 am Stromkreis. Für das gemeinsame Gerät gilt er nur, wenn alle seine Stromkreise denselben Wert nennen.

## Kennzeichen

| Kennzeichen | Bedeutung |
|---|---|
| `+V2`, `+NA` | Verteiler 2, Netzanschluss |
| `-FC03` | Überstromschutz von Stromkreis E-03 |
| `-FC1002` | Schutzorgan der Zuleitung zu Verteiler 2, im vorgelagerten Verteiler |
| `-FB1` | Fehlerstrom-Schutzgerät 1 des Verteilers |
| `-XD1:4` | Klemme 4 der Leiste 1 |
| `-WD03`, `-WD1002` | Leitung von E-03, Zuleitung zu Verteiler 2 |

Das ist eine feste Regel dieses Programms. Ob sie einer Norm oder den Vorgaben eines Auftraggebers genügt, ist nicht geprüft.

## Verteilerwechsel

- Schutzorgan und Leitung behalten ihre Nummer und bekommen den neuen Einbauort.
- Die Zuordnung zum bisherigen Fehlerstrom-Schutzgerät entfällt. Mit ihr entfällt der Bemessungsfehlerstrom, weil er zum bisherigen Gerät gehörte.
- Vergebene Klemmen werden im neuen Verteiler nach der höchsten belegten Nummer neu vergeben. Im alten Verteiler bleibt die Lücke, damit sich keine andere Klemme verschiebt.
- Die Meldung nennt jede dieser Folgen. Alles zusammen ist ein Schritt und lässt sich mit Strg+Z zurücknehmen.

## Handprüfung

Zwei Verteiler, +V1 speist +V2. E-01 (L1) und E-02 (L2) hängen an FB1 von +V1 mit je 30 mA, E-03 (L3) hat kein Schutzorgan, E-04 (Drehstrom) liegt in +V2. Die erwarteten Listen sind von Hand aufgestellt und stehen so im Test.

| Stromkreis | vorher | E-02 nach +V2 |
|---|---|---|
| E-01 | +V1-XD1:1 bis 3 | unverändert |
| E-02 | +V1-FC02, +V1-WD02, +V1-XD1:4 bis 6, FB1 | +V2-FC02, +V2-WD02, +V2-XD1:6 bis 8, Fehlerstromschutz offen |
| E-03 | +V1-XD1:7 bis 9 | unverändert |
| E-04 | +V2-XD1:1 bis 5 | unverändert |

Grenzfälle dazu:

- **Ohne Schutzgerät.** E-03 zeigt „Gerät offen“ mit gestricheltem Rahmen. Die Liste nennt Schutzorgan, Nennstrom, Fehlerstromschutz, Leitungstyp und Querschnitt als offen.
- **Mehrere Stromkreise an einem Fehlerstrom-Schutzgerät.** E-01 mit 30 mA und E-02 mit 300 mA an FB1 ergeben einen Widerspruch, der Wert am Gerät bleibt offen.
- **Doppelte Klemme.** N von E-03 auf Klemme 5 kollidiert mit N von E-02. Beide Zeilen heißen „mehrfach belegt“, der Stand lässt sich nicht festhalten.

Eine Gegenprobe durch eine Elektrofachkraft steht aus.

## Prüffälle

16 Tests in [`src/elektro/stromlauftests.rs`](../../src/elektro/stromlauftests.rs), dazu ein übersprungener, der die Blätter zur Sichtprüfung schreibt.

| Fall | Erwartung |
|---|---|
| Verteilerwechsel | Schema, Kennzeichen, Klemmenliste und Betriebsmittel wie von Hand, andere Stromkreise unverändert |
| Wechsel über „Verteilung“ und über „Stromlaufplan“ | gleicher Stand |
| Drei Grenzfälle der Handprüfung | offen oder Widerspruch, sonst nichts |
| Phase geändert | Klemme folgt dem Außenleiter, bei Drehstrom sind L2 und L3 offen |
| Kennzeichen | eindeutig über alle Verteiler |
| Festgehalten, dann Wechsel, Organ, Nennstrom, Querschnitt, neues Gerät, gelöschte Leuchte | jeweils veraltet mit den geänderten Teilen, bei gleichem Inhalt wieder aktuell |
| 23 Stromkreise in einem Verteiler | vier Blätter, jeder Stromkreis genau einmal |
| Unzulässige Eingaben | abgelehnt, Stand unverändert |
| Speichern, Laden, Datei aus ELT-08 | gleicher Inhalt |
| Dateien im Projektpaket | Stand, Status und offene Angaben enthalten |
| Agent | jeder Vorgang mit Ablehnung, veraltetem Vorschlag, Übernahme und Rücknahme |
| Echte Klicks | Festhalten, Klick in die Zeichnung, Verteilerwechsel, Übernahme, zweimal Rückgängig |
| Änderung bei offener Ansicht | Plan folgt sofort, eine begonnene Vorschau gilt als veraltet |
| Fenster 1440, 1280, 1024 und 720 | Umschalter und erste Klemme sichtbar |

## Bedienung

„Verbraucher und Verteilung“ hat den neuen Reiter „Stromlaufplan“. Links stehen Schema, Klemmen, Betriebsmittel und offene Punkte. Ein Klick auf einen Strompfad wählt den Stromkreis, rechts lassen sich Verteiler, Phase, Fehlerstrom-Schutzgerät und Klemmen ändern. Jede Änderung erscheint zuerst als Vorschau.

Der KI-Agent hat den Fachauftrag „Stromlaufplan“ ([fachauftrag.rs](../../src/elektro/fachauftrag.rs)) und führt dieselben Vorgänge aus: `verteiler_wechseln`, `organ_setzen`, `fehlerstromschutz_setzen`, `fehlerstromschutz_zuordnen`, `klemmen_vergeben`, `klemmen_setzen` und `plan_festhalten`. Mit einem echten Sprachmodell wurde nicht geprüft.

## Grenzen

- Planungsunterlage. Sie ersetzt keine Ausführungsunterlage und keine Prüfung durch eine Elektrofachkraft.
- Nicht im Modell und auf dem Blatt als offen genannt: Netzform, Zähler, Überspannungsschutz, Schaltgeräte sowie Leitung und Klemmen der Zuleitungen.
- Die Schaltbilder zeigen die Funktion. Polzahl und Bauform eines Geräts gehen nur aus seiner Bezeichnung hervor.
- Steuerstromkreise, Querverweise zwischen Blättern und Brücken an Klemmen gibt es nicht.
- Verbraucher tragen ihre Bezeichnung aus dem Modell, kein eigenes Betriebsmittelkennzeichen.
- Oberfläche und Blätter gibt es nur auf Deutsch, wie im übrigen Elektrobereich.
- Ein veralteter Planstand ist nur im Elektrobereich und in den Dateien sichtbar, nicht im allgemeinen Prüflauf des Projekts.

## Änderungen an gemeinsamen Dateien

- `src/ausgabe.rs`, `src/agent/fachauftraege.rs`: je eine Zeile.
- `src/agent/fachauftraege/tests.rs`: Anzahl der Fachaufträge.
- `src/fensterprobe/technikbild.rs` und `fachbild.rs`: drei Bilder mit synthetischem Fall.

## Prüflauf

Release-Build vom 26. Dezember 2026 unter Windows mit der GNU-Toolchain, `RUST_MIN_STACK=33554432`.

- **Tests von `kionov-plan`:** 2.277 bestanden, 2 fehlgeschlagen, 71 übersprungen.
- **Fehlgeschlagen:** `beide_pakete_brauchen_eine_quelle_und_lassen_sich_zuruecknehmen` und `erzeugte_texte_haben_einen_eintrag_in_der_tabelle`, beide in `anschlussdetail`. Dieses Paket ändert dort nichts. Beide waren vor Beginn als fehlerhaft gemeldet, auf dem Startstand wurden sie hier nicht eigens ausgeführt.
- **Elektro:** alle 89 Tests bestanden, davon 16 neu.
- **Fensterprobe:** „Stromlaufplan“, „Stromlaufplan-Lesbar“ und „Klemmenliste“ bei 1440, 1024 und 720 Punkten Breite erzeugt und stichprobenartig angesehen. Der Fall hat zwei Verteiler, ein gemeinsames Fehlerstrom-Schutzgerät, einen Stromkreis ohne Schutzorgan und eine doppelte Klemme.
- **PDF:** sechs Blätter nach einem Verteilerwechsel angesehen, mit rotem Hinweis auf den veralteten Stand.

Die Sichtprüfung führte zu diesen Korrekturen:

- Eine doppelte Klemme stand nur beim Verteiler. Jetzt nennt sie jeder beteiligte Stromkreis.
- Ein Stromkreis ohne Verbraucher zeigte 0 W. Seine Leistung ist jetzt offen.
- Auf dem Bildschirm begannen Texte versetzt, weil die Zeichenfläche nach der PDF-Schrift ausrichtet. Die Ansicht gleicht die Breite jetzt aus. Unter „Ganzes Blatt“ bleiben bei sehr kleiner Schrift geringe Versätze, unter „Lesbar“ und im PDF nicht.
- „offen · offen“ heißt jetzt „Typ offen · Querschnitt offen“.

## Offene Punkte

1. Fachliche Gegenprobe von Schema, Kennzeichen und Klemmenliste durch eine Elektrofachkraft.
2. Kennzeichenregel mit den Vorgaben für die Ausführungsunterlagen abstimmen.
3. Zuleitungen zwischen Verteilern als eigene Leitung mit Klemmen, wie schon in ELT-08 offen.
4. Netzform, Zähler und Überspannungsschutz im Modell.
5. Die weiteren Programmsprachen für Oberfläche und Blätter des Elektrobereichs.
6. Prüfung des Fachauftrags mit einem echten Sprachmodell.
