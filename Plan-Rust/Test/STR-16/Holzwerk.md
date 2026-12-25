# STR-16 · Holzbau und Werkplanung in PLAN

Stand 24. Dezember 2026 · Paket STR-16 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Typprüfungen vom 24. Dezember 2026:

| Prüfung samt Tests | Stand |
| --- | --- |
| `struct-holzwerk` | ohne Fehler und Warnungen, vor den letzten Ergänzungen |
| `tragwerk` mit `Anschluss.patch` | ohne Fehler und Warnungen, ob schon mit den letzten Ergänzungen ist nicht belegt |
| Endstand beider Pakete, mit und ohne Patch | **offen**, der Lauf wurde vor einem Ergebnis angehalten |

Die letzten Ergänzungen sind sieben weitere Objektklassen in `plan.rs`, die Kennung in `werkbild.rs` und Erweiterungen zweier Tests in `kplan.rs` und `werkbild.rs`. Die Oberfläche wurde nicht am Bildschirm geprüft.

## Ergebnis

- Der öffentliche Stand von KIONOV.timber ist fachlich vollständig in PLAN. Es war nichts nachzutragen, und kein Rechenverfahren und kein Zahlenwert wurde geändert.
- Das Holzwerk kann das offene Modell jetzt direkt aus dem Speicher lesen. Die Bibliothek nutzt das erst mit [Anschluss.patch](Anschluss.patch). **Ohne diesen Patch arbeitet die Werkplanung in PLAN weiter mit einem leeren Modell.**
- PLAN bekommt mit `Werkbild` und `Holzliste` eine lesende Schnittstelle für Schnitt, 3D und Planbuch.
- OpenSSL startet nur noch nach ausdrücklicher Erlaubnis.

## Vergleich mit KIONOV.timber

Verglichen wurde `KION-OV/timber`, `main`, Commit `78f70b2`, Datei für Datei mit `Tragwerk/module/holzwerk`. STRUCT hatte Commit `258148a` übernommen. Seither änderte TIMBER fünf Dateien, alle für die eigene 3D-Ansicht, den eigenen Rahmen oder Bezeichnungen.

| Dateien | Befund | Entscheidung |
| --- | --- | --- |
| `anschluss`, `anzeige`, `ausgabe`, `bim`, `fach`, `kontur`, `kplan`, `planauftrag`, `raum`, `wand`, `werkzeug`, `werkzeug/maschine`, `zeichnung` | gleich | keine Übernahme nötig |
| `bericht`, `detail`, `dialog`, `profil` | nur andere Texte | Fassung aus STRUCT bleibt |
| `werk`, `werk_ui` | STRUCT ist weiter: Bezug zum Tragwerksteil, Sprung zu Teil, Bohrung, Abtrag und Stift | STRUCT bleibt |
| `entwurf` | STRUCT ist weiter: Abgleich auf eine neue Revision ohne Datei | STRUCT bleibt |
| `assistenz` | STRUCT nutzt den gemeinsamen Zugang des KI-Agenten | STRUCT bleibt |
| `plan` | TIMBER hat zusätzlich Felder für seine eigene 3D-Ansicht | entfällt, PLAN hat eine gemeinsame Ansicht |
| `main`, `app`, `ansicht`, `design`, `auswertung` | nur Rahmen der eigenen Anwendung | entfällt |

Widersprüchliche Ergebnisse zwischen beiden Ständen gab es im Quelltext nicht. Beide Programme wurden dafür nicht gegeneinander gerechnet.

Die Holznachweise `holzanschluss`, `holzbau`, `holzbrand`, `holzdecke`, `holzdetails`, `holztafel` und `brettsperrholz` gleichen STRUCT `278eefb`. Die Bedienanleitung `docs/Werkplanung.md` in TIMBER ist ausführlicher als `Tragwerk/docs/Module.md` und sollte beim Zusammenführen der Dokumentation übernommen werden.

## Das Modell kommt aus dem Speicher

**Befund.** Die Bibliothek liest das Abbild von PLAN. An das Holzwerk gab sie es aber nur weiter, wenn eine `.kplan` geöffnet war. In PLAN gibt es keine Datei, deshalb bekam das Holzwerk ein leeres lokales Projekt: keine Bauteile, keine Geschosse, kein Wandzuschnitt. Bei der Bewehrung besteht dieselbe Lücke. Sie gehört zu STR-15.

**Im Modul gelöst.**

- `Plan::lesen` nimmt Projektkopf und Objektzeilen aus dem Speicher. `Plan::oeffnen` nutzt denselben Weg und bleibt für Prüfwerkzeug und Tests.
- Unbekannte Objektklassen behalten ihren Bezug, statt das Öffnen zu verhindern. So hält es auch die Bibliothek.
- Projekte in Millimetern lehnt das Holzwerk ab. Bisher hätte es die Maße als Meter gelesen. Die Bibliothek rechnet um. PLAN schreibt Meter.
- Der Fachauftrag über das Register entfällt im eingebauten Betrieb. Er verbindet zwei getrennte Programme.
- `planauftrag.rs` und `anzeige.rs` lagen doppelt vor. Das Modul bindet jetzt die Dateien der Bibliothek ein.

**Noch nötig in der Bibliothek.** `Tragwerk/src/plan.rs` und `Tragwerk/src/module.rs` gehören nicht zu diesem Paket. STR-11 ergänzt das Feld `bild` in `plan.rs`, STR-13 übernimmt den Anschluss in `module.rs` samt Test. Der Patch enthält alle drei Änderungen als Vorlage und ist auf diesem Zweig nicht angewendet. Vollständig anwenden lässt er sich auf den Ausgangsstand `098c401` im Hauptordner mit `git apply Plan-Rust/Test/STR-16/Anschluss.patch`. Das Abbild liegt dann ein zweites Mal im Speicher. Wer das vermeiden will, übergibt es schon in `Plan::lesen` als `Arc`.

`kplan.rs` ist noch dreimal vorhanden. Der Leseteil ist gleich, die Tests sind es nicht. Sobald kein Weg der Bibliothek mehr eine Datei öffnet, kann die Fassung im Holzwerk hinter `cfg(test)`.

## Schnittstelle für PLAN

`Stand::werkbild(&plan, tragwerk_aktuell)` liefert Baugruppen, Teile und Verbinder. `Werkbild::zu(kennung)` findet alle Teile eines Bauteils, `Werkbild::holzliste()` die Mengen. Alles ist lesend, in Millimetern und in Projektachsen von PLAN mit Z nach oben. Code in `werkbild.rs`.

| Angabe | Inhalt |
| --- | --- |
| Kennung | PLAN-Kennung oder Kennung des Tragwerksteils, mit Herkunft. Freie Teile haben keine |
| Lage | Ursprung und drei Achsen. Fehlt, solange die Höhe offen ist |
| Form | Rohmaß und Profilkanten mit Stirnschnitt |
| Bearbeitung | Bohrungen und quaderförmige Abträge, lokal am Teil |
| Verbinder | Stiftachsen im Projekt |
| Zustand | veraltet, bestätigt und offene Punkte im Klartext |

**Veraltet** ist ein Teil, sobald sein PLAN-Objekt fehlt oder eine andere Geometrie hat. Teile mit Tragwerksbezug prüft der Aufrufer über `tragwerk_aktuell`, in der Bibliothek passt dafür `werkbezug_ok` aus `module.rs`. „Bestätigt“ heißt nur, dass eine Person Lage und Bohrbild bestätigt hat. Es ist keine Freigabe.

**Holzliste.** Eine Position fasst nur Teile mit gleichem Material, Rohmaß, Profil, Faserverlauf und gleicher Bearbeitung zusammen. Das Volumen ist das Rohvolumen ohne Verschnitt. Teile ohne belegte Menge stehen mit Grund in `ohne_menge`, etwa veraltet, doppelt erfasst oder ohne Material. Spiegelgleiche Teile bleiben getrennte Positionen.

## Bezug zu PLAN

In PLAN wurde nichts geändert oder gelöscht. Die Spalte rechts ist eine Empfehlung.

| Thema | In PLAN vorhanden | Im Holzwerk vorhanden | Künftige Führung |
| --- | --- | --- | --- |
| Wände und Schichten | Geometrie, Schichtaufbau, Öffnungen, Wandanschlüsse. Einzelne Ständer gibt es nicht | Wandzuschnitt mit Öffnungen aus PLAN, Abbund, Bohrbild | PLAN führt Wand und Aufbau. Das Holzwerk führt Ständer, Schwellen und Bekleidung als Werkteile |
| Holzbalkendecke | Balken, Wechsel, Randbohle und Mengen | Platten und Balken als freie Werkteile | PLAN führt die Balkenlage. Das Holzwerk übernimmt sie als Werkteile und zählt nicht neu |
| Stützen und Träger | Querschnitt, Lage, Holztypen | Übernahme als Werkstück über das Tragwerk | PLAN führt das Bauteil, das Tragwerk den Nachweis, das Holzwerk den Zuschnitt |
| Mehrschichtige Decken | Aufbau und Schichten | Bezug mit Hinweis auf Doppelzählung | PLAN |
| Verbinder, Aufspannung, Werkstattfreigabe | nicht vorhanden | vorhanden | Holzwerk |
| Möbel, Tischlerei, Plattenzuschnitt | Platten, Bohrungen, Kanten, Schubkästen, Zuschnitt, Lieferanten | nicht vorhanden | PLAN-Tischlerei. Zusammenlegen lohnt nicht, weil Plattenmöbel und Abbund verschieden gefertigt werden |

Zwei Mengen dürfen sich nicht addieren: Sobald ein Bauteil Werkteile hat, sollte das Planbuch dessen Holz aus der Holzliste nehmen und sonst aus dem Entwurf. Diese Regel gehört in das Planbuch und fehlt noch.

## Fremdes Programm OpenSSL

`ausgabe.rs` startet OpenSSL an genau einer Stelle: Vor der Ausgabe an die Werkstatt prüft es die Signatur des Prüfpakets gegen den hinterlegten Projektschlüssel. Bisher lief das unbemerkt nach dem Klick auf „Signatur prüfen“.

**Entscheidung:** Die Prüfung bleibt, startet aber nur, wenn das Kästchen „OpenSSL für diese Signaturprüfung starten“ gesetzt ist. Der Programmpfad steht im Hinweis. Die Erlaubnis gilt für eine Ausgabe. Ohne Erlaubnis oder ohne OpenSSL gibt es keine Werkstattfreigabe.

**Empfehlung:** `ring` steht bereits in `Cargo.lock` und kann dieselbe Prüfung ohne fremdes Programm. Dafür braucht `Tragwerk/module/holzwerk/Cargo.toml` den Eintrag `ring = "0.17"`. Danach entfallen Kästchen und Programmstart. Vorher ist zu klären, welche Schlüsselarten die Freigabestelle verwendet.

## Dateidialoge

Der Arbeitsstand wird mit dem Projekt gespeichert. Die Oberfläche spricht deshalb von Import und Export, und der Hinweis auf ein eigenes Speichern ist entfernt. Die Dialoge für JSON, CSV, Bericht und Werkstattausgabe bleiben.

## Grenzen

- `Plan::aktuell` meldet bei einem übergebenen Modell immer „gültig“, weil es keine Datei mehr zum Vergleichen gibt. Wer in der Bibliothek das Abbild austauscht, muss deshalb `neuladen` aufrufen. Erst dann vergleicht `Akte::passt` die Revision neu.
- Die Schnittstelle liefert keine fertigen 3D-Körper und keine Schnittlinien. Profil, Kanten und Abträge reichen dafür, die Darstellung liegt bei PLAN.
- Bei einfachen Wänden ohne Wandzuschnitt liegt das Werkstück mit einer Kante auf der Wandachse, nicht mittig. So ist es auch in TIMBER. Die Lage bleibt unbestätigt.
- Bei Bauteilen, die nur im Tragwerk liegen, ist das Geschoss leer.
- `werkstatt.sqlite` und `timber-ergebnisse.sqlite` liegen weiter im persönlichen Ordner der angemeldeten Person und nicht im Projekt.

## Code und Tests

| Datei | Test |
| --- | --- |
| `werkbild.rs` | Modell aus dem Speicher, doppelte Kennung, Millimeter, bekannte und fremde Klassen |
| `werkbild.rs` | Wand aus PLAN, geänderte Wand gilt als veraltet, Abgleich auf den neuen Stand |
| `werkbild.rs` | Lage, Bohrung, Abtrag, Faser und Stift an einem gedrehten Riegel |
| `werkbild.rs` | Holzliste: gleiche Teile, abweichende Bearbeitung, Teile ohne Menge |
| `kplan.rs` | Datei und Speicher ergeben denselben Stand |
| `ausgabe.rs` | Signaturprüfung startet ohne Erlaubnis nicht |
| `Anschluss.patch` | Die Werkplanung bekommt das Modell der Bibliothek und lehnt einen fremden Stand ab |

## Offen für die Koordination

1. Typprüfung des Endstands und Testlauf für `struct-holzwerk` und `tragwerk`.
2. Anschluss zusammenführen: Feld `bild` aus STR-11, `module.rs` samt Test aus STR-13. Für die Bewehrung ist derselbe Weg in STR-15 nötig.
3. `ring` für das Holzwerk entscheiden.
4. Darstellung im Schnitt, in 3D und im Planbuch anschließen, mit der Regel gegen doppelte Mengen.
5. Speicherort von `werkstatt.sqlite` und `timber-ergebnisse.sqlite` festlegen.
