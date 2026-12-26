# ELT-08 · Schutzkonzept

Bericht vom 24. Dezember 2026. **Typprüfung und Tests am 25. Dezember 2026 bestanden.** Alle 15 Tests dieses Pakets laufen durch, Einzelheiten stehen unter [Prüflauf](#prüflauf). Das Paket baut auf [ELT-06](../ELT-06/Spannungsfall.md) und [ELT-07](../ELT-07/Kurzschluss.md) auf.

## Umfang

Jeder Stromkreis und jeder Verteiler kann ein Schutzorgan mit belegten Gerätedaten bekommen. Das Organ eines Verteilers sitzt in dessen Zuleitung. Daraus entstehen sechs Prüfungen je Stromkreis und zwei je Zuleitung zwischen Verteilern.

- **Fachfreigabe gesperrt.** Solange eine Prüfung offen oder verletzt ist, bleibt die Freigabe gesperrt. Das gilt für alle Nachweise aus ELT-06 bis ELT-08 und für alle Zuleitungen vor dem Stromkreis. Die Ansicht zeigt „Fachfreigabe gesperrt“ mit allen Gründen.
- **Nur Personen geben frei.** Ein Agent kann Angaben eintragen, aber nichts freigeben. Einen Vorgang dafür gibt es nicht.
- **Gerätedaten gehören zum Organ.** Wechselt das Organ, nimmt das Programm Nennstrom, Prüfstrom, Schaltvermögen, Abschaltwerte, Fehlerstrom, Kurzschlussdauer, Durchlassenergie und Selektivitätsgrenze zurück und sagt das.
- **Selektivität je Gerätepaar.** Die Grenze ist eine Herstellerangabe für zwei bestimmte Organe. Ändert sich eines davon, gilt sie nicht mehr und die Prüfung ist offen.
- **Ausnahme mit Begründung.** Ein Stromkreis ohne Fehlerstromschutz braucht eine Begründung mit Quelle und Stand.
- **Vorgänge.** `organ_setzen`, `fehlerstrom_ausnahme` und `selektivitaet_setzen` stehen Oberfläche und Agent gleich zur Verfügung.
- **Oberfläche.** Die Eingaben sind in drei aufklappbare Gruppen geteilt. Am Verteiler steht der Nachweis seiner Zuleitung.
- **Ausgabe.** Das Stromkreisverzeichnis enthält Schutzorgan, Prüfungen, offene Punkte und den Stand der Fachfreigabe.

## Rechenweg

| Prüfung | Bedingung |
|---|---|
| Überlastschutz | I_B ≤ I_n ≤ I_z und I_2 ≤ f · I_z |
| Schaltvermögen | größter Strom am Einbauort ≤ Schaltvermögen |
| Abschaltung am Leitungsende | kleinster Strom am Ende ≥ I_a und t_a ≤ zulässige Zeit |
| Leitungsschutz am Ende | kleinster Strom am Ende ≥ I_a und t_a ≤ zulässige Dauer aus ELT-07 |
| Fehlerstromschutz | I_Δn ≤ zulässiger Wert oder belegte Ausnahme |
| Selektivität | I_n < I_n der Zuleitung und größter Strom ≤ Selektivitätsgrenze |

Der Faktor f, die zulässige Abschaltzeit und der zulässige Fehlerstrom sind Eingaben mit Quelle. Das Programm bringt dafür keine Werte mit. Das Organ einer Zuleitung sitzt im vorgelagerten Verteiler, deshalb gilt dort dessen Netzimpedanz.

Ein Verstoß bleibt sichtbar, auch wenn andere Angaben fehlen. Lücken aus der Leistungssumme und dem Verlegeweg halten die abhängigen Prüfungen offen.

## Handrechnung

Stichleitung aus ELT-07 mit 2300 W, 50 m und 2,5 mm². Frei gewählte Gerätedaten: I_n = 12 A, I_2 = 20 A, f = 1,4, Schaltvermögen 6000 A, I_a = 100 A in 0,1 s, zulässig 0,4 s, I_Δn = 30 mA. In der Zuleitung I_n = 35 A, Selektivitätsgrenze 5000 A.

| Prüfung | Vergleich |
|---|---|
| Überlastschutz | 9,96 ≤ 12 ≤ 16 A und 20 ≤ 1,4 · 16 = 22,4 A |
| Schaltvermögen | 4849,74 ≤ 6000 A |
| Abschaltung | 167,35 ≥ 100 A und 0,1 ≤ 0,4 s |
| Leitungsschutz | 0,1 ≤ 62500 / 167,35² = 2,232 s |
| Fehlerstromschutz | 30 ≤ 30 mA |
| Selektivität | 12 < 35 A und 4849,74 ≤ 5000 A |

Mit einem Hauptverteiler davor (Netz 10 + j20 mΩ) fließen am Einbauort der Zuleitungssicherung höchstens 1,05 · 230,94 V / 22,36 mΩ = 10844,35 A. Die Ströme sind in Python ohne Code des Programms nachgerechnet, die übrigen Vergleiche von Hand. Eine Gegenprobe durch eine Fachperson steht aus.

## Prüffälle

15 Tests in [`src/elektro/schutztests.rs`](../../src/elektro/schutztests.rs).

| Fall | Erwartung |
|---|---|
| Vollständiges Konzept | alle Prüfungen erfüllt, Freigabe durch Person möglich, durch Agent abgelehnt |
| Werte an und knapp jenseits jeder Grenze | eingehalten, nicht eingehalten und gesperrt |
| Jede Angabe und jedes Organ einzeln entfernt | Freigabe auch für Personen abgelehnt, Lücke genannt |
| Abschaltung in 2,23 und 2,24 s | Leitungsschutz eingehalten, nicht eingehalten |
| Ausnahme vom Fehlerstromschutz | nur mit Quelle |
| Anderes Organ, neue Quelle zum selben Organ | Gerätedaten zurückgenommen, Gerätedaten bleiben |
| Zwei Verteiler in Reihe | eigener Nachweis, Lücke sperrt den Stromkreis dahinter |
| Anderes vorgelagertes Organ | Selektivität offen |
| Last geändert und zurückgenommen | Freigabe entfällt, alter Lauf gilt danach wieder |
| Einzelne Angabe geändert | nur betroffene Schritte neu |
| Nennstrom nur am Verteiler | gilt nicht für den Stromkreis |
| Unzulässige Angaben, Speichern, Laden, Verzeichnis | abgelehnt, gleiche Werte, Stand in der Datei |
| Agent und Klickweg | Vorschau, Übernahme, Rücknahme, Sperre sichtbar |

## Grenzen

- Vorbemessung. Sie ersetzt weder die Auslegung noch die Prüfung durch eine Elektrofachkraft.
- **Die Freigabe selbst hat noch keinen Knopf.** Die Sperre und die Freigabefunktion sind vorhanden. Es fehlt die Verbindung zum Regelstand (`regelwerk::ergebnis_freigeben`) und eine dauerhafte Speicherung, weil Ergebnisse der Elektroplanung nicht im Projekt liegen. Bis dahin meldet die Ansicht höchstens „Bereit zur fachlichen Prüfung“.
- Das Organ des obersten Verteilers gehört zum Netzanschluss. Sein Schaltvermögen und seine Selektivität werden nicht geprüft.
- Zuleitungen zwischen Verteilern haben kein Leitungsobjekt. Ihr Überlast- und Leitungsschutz fehlt.
- Auslösekennlinien sind nicht abgebildet. Es zählen die eingetragenen Punkte und Herstellergrenzen.
- Selektivität von Fehlerstrom-Schutzeinrichtungen, Schutz des Schutzleiters und Überspannungsschutz fehlen.
- Die Netzform ist nicht modelliert. Die zulässige Abschaltzeit muss dazu passen.
- Der Vorschlag für den Querschnitt aus ELT-06 berücksichtigt nur Belastbarkeit und Spannungsfall.

## Änderungen an gemeinsamen Dateien

- `src/rechnung/mod.rs`: Einheit `mA`.

Der Klicktest aus ELT-07 öffnet jetzt zuerst die Gruppe „Kurzschluss“.

## Prüflauf

Stand vom 25. Dezember 2026, gemeinsam für ELT-06 bis ELT-08. Nicht optimierter Build unter Windows mit der GNU-Toolchain.

- **Typprüfung:** `cargo check --tests` für `kionov-plan` ohne Fehler, keine Warnung im Elektrocode.
- **Tests von `kionov-plan`:** 1.926 bestanden, 0 fehlgeschlagen, 70 übersprungen. Übersprungen sind vor allem Tests, die Sprachmodelle oder kostenpflichtige Dienste brauchen.
- **Elektro:** alle 71 Tests bestanden, davon 43 aus ELT-06 bis ELT-08.
- **Stapelgröße:** Der Lauf brauchte `RUST_MIN_STACK=33554432`. Ohne diese Angabe brach `aufmass::belege::tests::eigene_korrektur_und_ki_original_getrennt` mit einem Stapelüberlauf ab. Ursache und Änderung stehen unter [Stapelüberlauf im Aufmaßtest](#stapelüberlauf-im-aufmaßtest).
- **Optimierter Build:** Im Release-Lauf vom 25. Dezember 2026 bestanden alle 73 Elektrotests, dazu die übrigen Pakete im Arbeitsbereich.

Der erste Lauf fand drei Fehler in Klicktests und einen in der Ansicht:

- Der Test zum Ende des längsten Wegs nannte die falsche Leuchte. Nach der Handliste aus ELT-05 liegt sie bei (1,80 | 6,375).
- Zwei Tests klickten auf Felder unterhalb des sichtbaren Bereichs. Sie rollen jetzt wie im echten Ablauf dorthin.
- Die Felder für Querschnitt und Belastbarkeit einer Stufe waren zu schmal für ihren Hinweistext. Sie stehen jetzt untereinander und sind breiter.

## Stapelüberlauf im Aufmaßtest

Stand vom 26. Dezember 2026. Der Fehler betrifft das ganze Programm und fiel beim Testlauf zu ELT-08 auf.

**Gemessen** am nicht optimierten Testprogramm vor der Änderung, Filter `aufmass::belege`, zwei Läufe je Stapelgröße mit gleichem Ergebnis:

| Stapel | Ergebnis |
|---|---|
| 1 MB | Überlauf in `belegkette_abweisen_korrigieren_und_sichern`, einmal auch in `beleg_allein_bestaetigt_keine_fertigung` |
| 2 MB und 3 MB | Überlauf in `eigene_korrektur_und_ki_original_getrennt` |
| 4 MB bis 16 MB | alle 7 Tests bestanden |

Der Compiler gab für die Hauptstruktur `Plan` 249.024 Byte an. Das ausgelieferte Programm reserviert laut Dateikopf 2 MB für den Hauptthread.

**Aus dem Code abgeleitet:** Die Prüfwege geben `Plan` als Wert zurück. Ohne Optimierung entsteht dabei jedes Mal eine weitere Kopie auf dem Stapel. Eine endlose Rekursion ist es nicht, denn ab 4 MB laufen die Tests durch. Im normalen Programmstart liegt `Plan` in einer `Box`, dort entsteht die große Kopie nur beim Anlegen.

**Geändert:** Die 21 größten Teile von `Plan` liegen jetzt in einer `Box`. `src/app.rs` begrenzt die Größe von `Plan` beim Kompilieren auf 64 KB. Der neue Test `vorbereiteter_stand_passt_in_den_ueblichen_stapel` läuft in einem Thread mit festen 2 MB.

**Offen:** Die Tests sind nach der Änderung noch nicht gelaufen, geprüft ist nur, dass Programm und Tests sich kompilieren lassen. Der Bedarf im Release-Build ist weder vorher noch nachher gemessen. Bis dahin bleibt `RUST_MIN_STACK` für Testläufe gesetzt.

## Offene Punkte

1. Sichtprüfung mit vollständig belegten Kennwerten. Am Bild geprüft ist die Ansicht „Bemessung“ mit offenen Angaben.
2. Fachliche Gegenprobe durch eine Elektrofachkraft.
3. Freigabe mit Regelstand verbinden und speichern.
4. Zuleitungen zwischen Verteilern als eigene Leitung.
