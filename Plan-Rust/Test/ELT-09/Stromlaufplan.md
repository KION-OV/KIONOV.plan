# ELT-09 · Stromlaufplan

Bericht vom 26. Dezember 2026, am 27. Dezember um die Einspeisung ergänzt. Das Paket baut auf [ELT-04](../ELT-04/Verteilung.md), [ELT-05](../ELT-05/Verlegeweg.md) und [ELT-08](../ELT-08/Schutzkonzept.md) auf. Alle Daten sind synthetisch.

**Alle 28 Tests dieses Pakets bestanden am 27. Dezember 2026 im Release-Build.** Einzelheiten stehen unter [Prüflauf](#prüflauf). Eine fachliche Gegenprobe steht aus.

## Umfang

Der Stromlaufplan entsteht aus den vorhandenen Verteilern, Stromkreisen, Leitungen und Schutzgeräten. Er wird nie gespeichert und kann deshalb nicht vom Modell abweichen.

- **Schema.** Je Verteiler Einspeisung mit Netzform, Zähler, Zuleitung und Überspannungsschutz, Schienen, Fehlerstromschutz, Überstromschutz, Klemmen, Leitung und Verbraucher auf A3. Sieben Abgänge passen auf ein Blatt, weitere stehen auf Folgeblättern.
- **Kennzeichen.** Sie folgen aus Einbauort und Nummer, siehe [Kennzeichen](#kennzeichen). Ein Wechsel des Verteilers ändert nur die Kennzeichen des betroffenen Stromkreises.
- **Klemmenliste.** Klemme, Leiter, Anschluss innen, Stromkreis oder Zuleitung, Leitung, Querschnitt und Ziel.
- **Betriebsmittelliste.** Jede Angabe mit Quelle und Stand.
- **Offene Punkte.** Fehlende Angaben stehen als „offen“ in Schema und Listen. Widersprüche sind rot. Geschätzt wird nichts.
- **Planstand.** „Stand festhalten“ merkt Prüfsummen des Plans je Verteiler und Stromkreis. Jede spätere Abweichung kennzeichnet ihn sofort als veraltet und nennt die geänderten Teile. Ein Widerspruch verhindert das Festhalten. Der Planstand ist keine Freigabe.
- **Ausgabe.** Das Projektpaket enthält `Stromlaufplan.pdf`, `Klemmenliste.csv` und `Betriebsmittel.csv`. Auf jedem Blatt und in jeder Zeile steht „Planungsunterlage ohne fachliche Freigabe“.

## Neue Angaben im Modell

Diese Zuordnungen fehlten bisher und sind im vorhandenen Modell ergänzt. Alle sind freiwillig, ältere Projekte bleiben lesbar.

| Angabe | Ort |
|---|---|
| Gemeinsames Fehlerstrom-Schutzgerät mit Quelle | Verteiler, Zuordnung am Stromkreis |
| Klemmenleiste und Klemme je Leiter | Stromkreis |
| Netzform mit Quelle | Verteiler, sonst aus dem vorgelagerten abgeleitet |
| Zähler | Zuleitung des Verteilers |
| Überspannungsschutz mit Schaltung oder belegte Ausnahme | Verteiler |
| Leitungstyp, Querschnitt und Verlegeart der Zuleitung | Verteiler |
| Anschluss beider Enden der Zuleitung, an Klemmen oder am Gerät | Verteiler |
| Festgehaltener Planstand | Elektroverteilung |

Der Bemessungsfehlerstrom bleibt wie in ELT-08 am Stromkreis. Für das gemeinsame Gerät gilt er nur, wenn alle seine Stromkreise denselben Wert nennen.

## Einspeisung

Aus der Netzform folgen die Leiter der Zuleitung. Das Programm schlägt keine Netzform und kein Gerät vor.

| Netzform | Zuleitung vom Netzanschluss | Zuleitung im nachgeordneten Verteiler |
|---|---|---|
| TN-C | L1, L2, L3, PEN | offen, bis die Stelle der Aufteilung festliegt |
| TN-C-S | L1, L2, L3, PEN, hier aufgeteilt | TN-S mit L1, L2, L3, N, PE |
| TN-S | L1, L2, L3, N, PE | TN-S mit L1, L2, L3, N, PE |
| TT | L1, L2, L3, N, PE vom Anlagenerder | TT mit L1, L2, L3, N, PE |
| IT | L1, L2, L3, N nur wenn geklemmt, PE vom Anlagenerder | IT mit L1, L2, L3, PE |

Diese Fälle meldet das Programm als Widerspruch:

- Ein PEN hinter einem Verteiler, in dem N und PE schon getrennt sind.
- Ein Fehlerstrom-Schutzgerät in einem Verteiler mit PEN-Schiene.
- Ein Überspannungsschutz in einer Schaltung, die nicht zur Netzform passt. 3+0 gehört zum PEN, 4+0 und 3+1 brauchen getrennte Leiter, im TT-System gilt nur 3+1. Für das IT-System trifft das Programm keine Aussage.
- Eine Klemme für einen Leiter, den die Zuleitung nicht führt.
- Eine Klemme, die Zuleitung und Stromkreis zugleich belegen.

Jeder Punkt zum Verteiler steht in der Liste „Offene Punkte“. Oben auf dem Blatt verweist ein Hinweis darauf, bei einem Widerspruch in Rot.

Am Netzanschluss nennt der Plan fehlenden Zähler und Überspannungsschutz als offen. In nachgeordneten Verteilern sind beide freiwillig. Die Klemmen auf der Seite des Netzanschlusses gehören nicht zum Modell.

Bekommt ein Verteiler eine andere Einspeisung, werden die Abgangsklemmen dort neu vergeben. Die Meldung nennt alte und neue Nummern.

## Kennzeichen

| Kennzeichen | Bedeutung |
|---|---|
| `+V2`, `+NA` | Verteiler 2, Netzanschluss |
| `-FC03` | Überstromschutz von Stromkreis E-03 |
| `-FC1002` | Schutzorgan der Zuleitung zu Verteiler 2, im vorgelagerten Verteiler |
| `-FB1` | Fehlerstrom-Schutzgerät 1 des Verteilers |
| `-XD1:4` | Klemme 4 der Leiste 1 |
| `-WD03`, `-WD1002` | Leitung von E-03, Zuleitung zu Verteiler 2 |
| `-PG1001` | Zähler in der Zuleitung zu Verteiler 1 |
| `-FA1` | Überspannungsschutz des Verteilers |

Die Kennbuchstaben FC, FB, FA, PG, XD und WD stimmen mit öffentlichen Auszügen zu IEC 81346-2 überein ([Visuprojekt](https://www.visuprojekt.de/en/blog/betriebsmittelkennzeichnung-iec-81346/), [Wikipedia](https://de.wikipedia.org/wiki/EN_IEC_81346)). Der Normtext selbst lag nicht vor. Zwei Abweichungen sind bekannt:

- Klemmen für PE und PEN liegen mit auf `XD`. Die Auszüge nennen dafür die eigene Klasse `XE`.
- Das Schutzorgan heißt immer `FC`, auch wenn ein Leistungsschalter (`QA`) eingetragen ist.

Die Nummern sind eine feste Regel dieses Programms. Vorgaben eines Auftraggebers kennt es nicht.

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

Für die Einspeisung kommt dazu: +V1 am Netz mit TN-C-S, beide Zuleitungen auf Leiste XD1. Die Stromkreise enden in +V1 bei Klemme 9 und in +V2 bei Klemme 5.

| Ende | Leiter | Klemmen |
|---|---|---|
| Eingang +V1 | L1, L2, L3, PEN | +V1-XD1:10 bis 13 |
| Abgang nach +V2 | L1, L2, L3, N, PE | +V1-XD1:14 bis 18 |
| Eingang +V2 | L1, L2, L3, N, PE | +V2-XD1:6 bis 10 |

Grenzfälle:

- **Ohne Schutzgerät.** E-03 zeigt „Gerät offen“ mit gestricheltem Rahmen. Die Liste nennt Schutzorgan, Nennstrom, Fehlerstromschutz, Leitungstyp und Querschnitt als offen.
- **Mehrere Stromkreise an einem Fehlerstrom-Schutzgerät.** E-01 mit 30 mA und E-02 mit 300 mA an FB1 ergeben einen Widerspruch, der Wert am Gerät bleibt offen.
- **Doppelte Klemme.** N von E-03 auf Klemme 5 kollidiert mit N von E-02. Beide Zeilen heißen „mehrfach belegt“, der Stand lässt sich nicht festhalten.

Eine Gegenprobe durch eine Elektrofachkraft steht aus. Das [Prüfblatt](Gegenprobe.md) dafür liegt bereit.

## Prüffälle

16 Tests in [`stromlauftests.rs`](../../src/elektro/stromlauftests.rs) und 12 in [`netztests.rs`](../../src/elektro/netztests.rs). Drei weitere laufen nur auf Aufruf. Sie schreiben Blätter und Bilder der Eingaben zur Sichtprüfung.

| Fall | Erwartung |
|---|---|
| Verteilerwechsel | Schema, Kennzeichen, Klemmenliste und Betriebsmittel wie von Hand, andere Stromkreise unverändert |
| Wechsel über „Verteilung“ und über „Stromlaufplan“ | gleicher Stand |
| Drei Grenzfälle der Handprüfung | offen oder Widerspruch, sonst nichts |
| Phase geändert | Klemme folgt dem Außenleiter, bei Drehstrom sind L2 und L3 offen |
| Kennzeichen | eindeutig über alle Verteiler |
| Festgehalten, dann Wechsel, Organ, Nennstrom, Querschnitt, neues Gerät, gelöschte Leuchte | jeweils veraltet mit den geänderten Teilen, bei gleichem Inhalt wieder aktuell |
| 23 Stromkreise in einem Verteiler | vier Blätter, jeder Stromkreis genau einmal |
| Fünf Netzformen | Leiter der Zuleitung und Ableitung im nachgeordneten Verteiler wie in der Tabelle |
| Alle 25 Paare aus vorgelagerter und eigener Netzform | sechs zulässig, sonst Widerspruch |
| Fehlerstrom-Schutzgerät und drei Schaltungen des Überspannungsschutzes je Netzform | Widerspruch nur in den genannten Fällen |
| Klemmen der Zuleitungen | zählen bei freien Nummern und Doppelbelegung mit, folgen einem Wechsel der Einspeisung |
| Prüfprotokoll und Prüfliste | melden nur einen festgehaltenen und danach veralteten Plan |
| Unzulässige Eingaben | abgelehnt, Stand unverändert |
| Speichern, Laden, Datei aus ELT-08 | gleicher Inhalt |
| Dateien im Projektpaket | Stand, Status und offene Angaben enthalten |
| Agent | jeder Vorgang mit Ablehnung, veraltetem Vorschlag, Übernahme und Rücknahme |
| Echte Klicks | Festhalten, Klick in die Zeichnung, Verteilerwechsel, Übernahme, zweimal Rückgängig |
| Änderung bei offener Ansicht | Plan folgt sofort, eine begonnene Vorschau gilt als veraltet |
| Fenster 1440, 1280, 1024 und 720 | Umschalter und erste Klemme sichtbar |

## Bedienung

„Verbraucher und Verteilung“ hat den neuen Reiter „Stromlaufplan“. Links stehen Schema, Klemmen, Betriebsmittel und offene Punkte. Ein Klick auf einen Strompfad wählt den Stromkreis, rechts lassen sich Verteiler, Phase, Fehlerstrom-Schutzgerät und Klemmen ändern. Am Verteiler steht der Abschnitt „Einspeisung“ mit Netzform, Zähler, Überspannungsschutz, Zuleitung und Klemmen. Jede Änderung erscheint zuerst als Vorschau.

Ist ein festgehaltener Plan veraltet, steht das auch in der Prüfliste der Planausgabe mit einem Sprung zum Stromlaufplan, im Prüfprotokoll und im Projektpaket.

Der KI-Agent hat zwei Fachaufträge ([fachauftrag.rs](../../src/elektro/fachauftrag.rs)) und führt darin dieselben Vorgänge aus wie die Handbedienung:

- **Stromlaufplan:** `verteiler_wechseln`, `organ_setzen`, `fehlerstromschutz_setzen`, `fehlerstromschutz_zuordnen`, `klemmen_vergeben`, `klemmen_setzen` und `plan_festhalten`.
- **Einspeisung der Verteiler:** `netzform_setzen`, `zaehler_setzen`, `ueberspannungsschutz_setzen`, `zuleitung_setzen`, `zuleitung_klemmen` und `zuleitung_anschliessen`.

Ein gemeinsamer Auftrag hätte die Größengrenze für Anfragen an das Sprachmodell überschritten. Mit einem echten Sprachmodell wurde nicht geprüft.

## Grenzen

- Planungsunterlage. Sie ersetzt keine Ausführungsunterlage und keine Prüfung durch eine Elektrofachkraft.
- Nicht im Modell und auf dem Blatt genannt: Erdungsanlage, Potentialausgleich, Schaltgeräte und die Vorsicherung des Überspannungsschutzes.
- Zuleitungen sind immer dreiphasig. Je Zuleitung gibt es höchstens einen Zähler, er sitzt hinter dem Schutzorgan.
- Mindestquerschnitte für PEN, N und PE prüft das Programm nicht. Die Zuleitung wird nicht bemessen.
- Eine Kombination aus Fehlerstrom- und Leitungsschutz erscheint als zwei Geräte.
- Ein Planstand aus einer älteren Programmfassung gilt als veraltet, weil der Plan jetzt mehr Angaben enthält. Einmal prüfen und neu festhalten.
- Die Schaltbilder zeigen die Funktion. Polzahl und Bauform eines Geräts gehen nur aus seiner Bezeichnung hervor.
- Steuerstromkreise, Querverweise zwischen Blättern und Brücken an Klemmen gibt es nicht.
- Verbraucher tragen ihre Bezeichnung aus dem Modell, kein eigenes Betriebsmittelkennzeichen.
- Oberfläche und Blätter gibt es nur auf Deutsch, wie im übrigen Elektrobereich.

## Änderungen an gemeinsamen Dateien

- `src/ausgabe.rs`: eine Zeile. `src/agent/fachauftraege.rs`: zwei Zeilen, je Fachauftrag eine.
- `src/prueflauf.rs`: `protokoll` ergänzt den bisherigen Bericht um den Planstand. `src/ausgabe_ui.rs`: zwei Zeilen.
- `src/agent/fachauftraege/tests.rs`: Anzahl der Fachaufträge.
- `src/fensterprobe/technikbild.rs` und `fachbild.rs`: drei Bilder mit synthetischem Fall.

## Prüflauf

Release-Build vom 27. Dezember 2026 unter Windows mit der GNU-Toolchain, `RUST_MIN_STACK=33554432`.

- **Tests von `kionov-plan`:** 2.389 bestanden, keiner fehlgeschlagen, 73 übersprungen.
- **Elektro:** alle 101 Tests bestanden, davon 28 aus diesem Paket.
- **Fensterprobe:** „Stromlaufplan“, „Stromlaufplan-Lesbar“ und „Klemmenliste“ bei 1440, 1280, 1024 und 720 Punkten Breite erzeugt und stichprobenartig angesehen. Der Fall hat zwei Verteiler, ein gemeinsames Fehlerstrom-Schutzgerät, einen Stromkreis ohne Schutzorgan und eine doppelte Klemme.
- **Eingaben der Einspeisung:** Netzform, Zähler, Überspannungsschutz, Leitungstyp und Eingang bei 1440 und 720 Punkten Breite aufgeklappt gezeichnet. Bei 1440 alle angesehen, bei 720 stichprobenartig. Bei 720 Punkten muss man in der rechten Spalte blättern.
- **PDF:** sechs Blätter nach einem Verteilerwechsel und je ein Fall für alle fünf Netzformen angesehen.

Die Sichtprüfung führte zu diesen Korrekturen:

- Eine doppelte Klemme stand nur beim Verteiler. Jetzt nennt sie jeder beteiligte Stromkreis.
- Ein Stromkreis ohne Verbraucher zeigte 0 W. Seine Leistung ist jetzt offen.
- Auf dem Bildschirm begannen Texte versetzt, weil die Zeichenfläche nach der PDF-Schrift ausrichtet. Die Ansicht gleicht die Breite jetzt aus. Unter „Ganzes Blatt“ bleiben bei sehr kleiner Schrift geringe Versätze, unter „Lesbar“ und im PDF nicht.
- „offen · offen“ heißt jetzt „Typ offen · Querschnitt offen“.
- Bei vielen Hinweisen zum Verteiler reichte der Platz auf dem Blatt nicht. Dort steht jetzt die Anzahl mit Verweis auf die Liste.

## Offene Punkte

1. Fachliche Gegenprobe durch eine Elektrofachkraft mit dem [Prüfblatt](Gegenprobe.md).
2. Abgleich der Kennzeichen mit dem Originaltext von IEC 81346-2 und den Vorgaben des Auftraggebers.
3. Die weiteren Programmsprachen für Oberfläche und Blätter des Elektrobereichs.
4. Prüfung beider Fachaufträge mit einem echten Sprachmodell.

## Quellen zu den Regeln der Einspeisung

Alle Quellen sind öffentliche Sekundärquellen, keine Normtexte.

- Fehlerstrom-Schutzgerät und PEN: [Wikipedia, TN-System](https://de.wikipedia.org/wiki/TN-System), [HTW Dresden, Schutzmaßnahmen](https://www2.htw-dresden.de/~rogler/free/schutzmassnahmen.pdf)
- Keine erneute Verbindung von N und PE: [VDE Verlag, Leseprobe](https://www.vde-verlag.de/buecher/leseprobe/9783800756339_PROBE_01.pdf)
- Schaltungen des Überspannungsschutzes: [DEHN](https://www.dehn.de/sites/default/files/media/files/ueberspannungsschutz_broschuere_2023.pdf), [Phoenix Contact](https://www.elektro.net/media/file/RaajIi0S9Q/44eab64f/Phoenix_Basiswissen_Ueberspannungsschutz.pdf)
