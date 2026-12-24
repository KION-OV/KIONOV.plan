# SAN-01 · Trinkwassernetz

Stand vom 23. Dezember 2026. Die Handwerte unten stammen aus einer eigenen Rechnung außerhalb des Programms.

| Teil | Stand |
|---|---|
| Rechenkern, Vorgänge, Bericht | übersetzt, 27 Tests bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026 |
| Eingabefenster, Anzeige im Grundriss, 15 Bedientests | übersetzt, alle Tests bestanden im gemeinsamen Release-Lauf des zweiten Parallellaufs am 24. Dezember 2026, kein Fehler. In vier Fensterbreiten am Bild geprüft |

Mit dem Fenster kamen auch kleine Ergänzungen in den Rechenkern, etwa der Vorgang `durchfluss`. Die 27 Tests bestanden auch mit diesen Ergänzungen. „Vormerken“ und „Zurücksetzen“ stehen seit der Zusammenführung fest unter dem scrollenden Inhalt.

## Was entstanden ist

Das Modul [`src/trinkwasser`](../../src/trinkwasser.rs) rechnet ein verzweigtes Trinkwassernetz mit fest vorgegebenen Durchflüssen. Es liefert den Durchfluss und den Druckverlust je Strecke, den Fließdruck je Entnahmestelle und die ungünstigste Entnahmestelle mit ihrem Weg.

- **Netz.** Punkte, Strecken, Längen und Höhen kommen aus dem vorhandenen Leitungsnetz, Gewerk Trinkwasser. Jede Strangnummer ist ein eigenes Netz mit einer Übergabe.
- **Kennwerte.** Versorgungsdruck, Dichte, Rohrkennlinie, Einzelwiderstände, Geräte und Mindestfließdruck sind Eingaben. Jede braucht eine Quelle mit Stand. Das Programm bringt keine eigenen Tabellen- oder Normwerte mit.
- **Durchfluss.** Menge und Gleichzeitigkeit stehen im Leitungsnetz und lassen sich dort oder im Fenster „Trinkwassernetz“ ändern. Ein Beleg hält fest, für welche Werte seine Quelle gilt. Ändert sich der Wert im Netz, passt der Beleg nicht mehr und das Ergebnis gilt als ungeklärt.
- **Eingaberevision.** Jeder übernommene Vorgang erhöht die Revision. Sie steht zusammen mit dem Planindex in jedem Rechenlauf.
- **Rechenstand.** Die Rechnung läuft über den gemeinsamen Rechenstand aus [RECH-01](../RECH-01/Rechenstand.md). Eine Änderung macht nur abhängige Schritte ungültig, frühere Läufe lassen sich wiederholen.

„Ungünstigste Entnahmestelle“ heißt hier: kleinste Reserve zwischen Fließdruck und eingegebenem Mindestfließdruck. Fehlt an einer Entnahmestelle ein Wert, gibt es keine ungünstigste.

## Rechenschritte

| Schritt | Rechnung | Zwischenwerte |
|---|---|---|
| `durchfluss_<Strecke>` | Summe aus Menge × Gleichzeitigkeit aller Entnahmen dahinter | Ergebnis auch ohne Gleichzeitigkeit |
| `strecke_<Strecke>` | R · l + Σζ · ρ · v² / 2 + Geräte | Druckgefälle, Geschwindigkeit, Staudruck, Σζ |
| `entnahme_<Punkt>` | Versorgungsdruck − ρ · g · Δh − Druckverlust des Wegs − Mindestfließdruck | Höhe über Übergabe, Höhendruck je Meter |
| `vergleich` | Entnahmestelle mit der kleinsten Reserve | Reserve je Entnahmestelle |

- Das Druckgefälle R wird zwischen den belegten Punkten der Rohrkennlinie linear interpoliert. Außerhalb der Kennlinie wird nicht gerechnet, der Schritt bleibt offen.
- Ein Gerät ist bis zu seinem belegten Durchfluss gültig und wird bis dahin mit dem vollen Druckverlust angesetzt.
- g = 9,80665 m/s² ist festgelegt und steht im Regeltext jedes Laufs.
- Einheiten im Rechenstand: Durchfluss in m³/h, Druckgefälle in Pa/m, Geschwindigkeit in m/s, Drücke in Pa. Das Leitungsnetz und die Kennlinie werden in l/h eingegeben und nur um den Faktor 1000 auf m³/h umgestellt.

## Befunde im Netz

| Befund | Folge |
|---|---|
| Ring, mit seinen Strecken und Punkten | Rechnung gesperrt |
| Übergabe fehlt oder mehrere Übergaben im Strang | Rechnung gesperrt |
| Netzteil ohne Verbindung zur Übergabe | Rechnung gesperrt |
| Strecke ohne Länge, fehlender Anschluss, ungültiger Bezug eines Punkts | Rechnung gesperrt |
| Offenes Ende | gemeldet und Ergebnis ungeklärt, die übrigen Wege werden gerechnet |
| Strecke gegen die Fließrichtung gezeichnet | nur Hinweis, gleiche Zahlen |

## Sanitärobjekte

`src/technik.rs` enthält nur Licht und Luft, keine Sanitärobjekte. Angebunden sind deshalb die Entnahmestellen des Leitungsnetzes und die Möblierung: Waschtisch, WC, Dusche, Waschmaschine und Küchenzeile mit Spülenschrank.

- Ein Objekt lässt sich einer vorhandenen Entnahmestelle zuordnen oder neu anschließen. Die neue Entnahmestelle liegt an der Rückseite des Objekts.
- Eine einzelne freie Entnahmestelle im Umkreis von 1 m wird als Möglichkeit genannt und nie selbst zugeordnet. Der Meter ist eine Plausibilitätsgrenze der Zuordnung, kein Fachwert.
- Objekte ohne Entnahmestelle, verschobene und entfernte Objekte werden gemeldet.

## Bedienung

Person und Agent nutzen dieselben Vorgänge (`Vorgang`), auch als JSON. Mehrere Vorgänge werden zuerst auf einer Kopie geprüft und als ein Schritt übernommen. Ein Fehler verwirft alle. Die Vorschau nennt die ungünstigste Entnahmestelle vorher und nachher. Strg+Z nimmt den Schritt zurück.

```json
{"vorgang":"mindestdruck","strang":1,"entnahme":6,"druck":{"wert":100000,"quelle":{"titel":"Datenblatt Armatur","stand":"2026-05"}}}
```

Weitere Vorgänge: `versorgung`, `rohr`, `rohr_entfernen`, `strecke`, `durchfluss`, `durchfluss_belegen`, `objekt_zuordnen`, `objekt_anschliessen`, `aufraeumen`.

Sobald Kennwerte eingetragen sind, enthält das Ausgabepaket des Leitungsnetzes zusätzlich `Trinkwasser.txt` mit Weg, Vergleich und offenen Angaben sowie `Trinkwasser.csv` mit allen Eingaben, Zwischenwerten, Quellen und Läufen. Projekte ohne Trinkwasserangaben speichern kein neues Feld, alte Dateien bleiben lesbar.

## Fenster „Trinkwassernetz“

Das Fenster öffnet sich über die Befehlssuche (Strg+K, „Trinkwassernetz“) und über die Schaltfläche im Bereich Leitungsnetze. Dort ist sie erst wählbar, wenn der Netzentwurf übernommen oder verworfen ist. Das Fenster liegt neben dem Grundriss, damit der Weg sichtbar bleibt.

| Reiter | Inhalt |
|---|---|
| Ergebnis | ungünstigste Entnahmestelle mit Reserve, Weg, offene Angaben, Vergleich aller Entnahmestellen |
| Teilstrecken | Stand, Länge, l/h, m/s, Pa/m, Reibung, Einzelwiderstände, Geräte und Summe in kPa, darunter Rohr, Einzelwiderstände und Geräte der gewählten Strecke |
| Entnahmestellen | Durchfluss in l/h, Gleichzeitigkeit, Mindestfließdruck in kPa und Sanitärobjekt |
| Rohre | Kennung, Innendurchmesser in mm und Kennlinie aus l/h und Pa/m |
| Versorgung | Druck an der Übergabe in kPa und Dichte in kg/m³ |

- **Quelle.** Titel und Stand gehören zu jedem Kennwert, die Fundstelle ist freiwillig. Ohne Quelle entsteht kein Vorgang. „Letzte Quelle“ füllt nur leere Felder und erst auf Klick.
- **Vorschau.** „Vormerken“ prüft die Eingabe und legt sie als Vorgang in einen Entwurf. Tabellen und Grundriss zeigen dann den neuen Stand, der Plan bleibt unverändert. „Übernehmen“ schreibt alles als einen Schritt, Strg+Z nimmt ihn zurück. Der Entwurf zählt beim Schließen des Projekts als ungesicherte Arbeit.
- **Durchfluss.** Ein neuer Wert ändert Leitungsnetz und Beleg gemeinsam. Ist nur die Quelle neu, bleibt das Leitungsnetz unverändert.
- **Ungeklärt.** Der Kopf nennt, ob alle Eingaben belegt sind, wie viele Angaben offen sind oder ob ein Ring vorliegt. Je Strecke steht „belegt“, „Quelle fehlt“, „ungeklärt“, „offenes Ende“ oder „Ring“. Offene Werte erscheinen als Strich, nie als Null.
- **Zahlen.** Eingabe mit Komma. Ein Punkt wird abgewiesen, weil „1.200“ sonst als 1,2 gelesen würde.
- **Agent.** `trinkwasser_vorschlag` nimmt eine JSON-Liste derselben Vorgänge und zeigt sie als Vorschau in diesem Fenster.

Im Grundriss erscheint bei offenem Fenster das Netz des gewählten Strangs. Der Weg zur ungünstigsten oder gewählten Entnahmestelle ist kräftig gezeichnet, mit Pfeilen in Fließrichtung. Lotrechte Strecken sind Kreise, ein Geschosswechsel ist beschriftet. Ringe sind gestrichelt und als „Ring · ungeklärt“ beschriftet, offene Enden ebenfalls markiert. Bei einem Ring gibt es keinen hervorgehobenen Weg.

## Prüffälle mit Handrechnung

Alle Werte sind frei gewählt und synthetisch. Übergabe 1, Abzweige 2 und 3, Entnahmestellen 4 (nah), 5 (fern) und 6 (oben).

- Strecken: 7 (1–2, 10 m, ζ = 4), 8 (2–4, 2 m), 9 (2–3, 15 m), 10 (3–5, 5 m), 11 (3–6, 4 m)
- Entnahme: 360 l/h an 4 und 6, 720 l/h an 5
- Versorgungsdruck 400 kPa, Mindestfließdruck 100 kPa, Dichte 1000 kg/m³, Innendurchmesser 16 mm
- Kennlinie: 0, 360, 720, 1080, 1440 l/h ergeben 0, 200, 700, 1500, 2500 Pa/m

Strecke 7 führt 1440 l/h. Reibung 25 000 Pa, v = 1,98944 m/s, Staudruck 1978,93 Pa, Einzelwiderstände 7915,72 Pa.

| Fall | Reserve 4 nah | Reserve 5 fern | Reserve 6 oben | Ungünstigste, Weg |
|---|---:|---:|---:|---|
| Alle auf gleicher Höhe | 266 684,28 Pa | 241 084,28 Pa | 243 784,28 Pa | 5 über 1–2–3–5 |
| Punkt 6 auf 4 m | 266 684,28 Pa | 241 084,28 Pa | 204 557,68 Pa | 6 über 1–2–3–6 |
| **Grenzfall:** Punkt 4 auf 8 m, Strecke 8 mit 8 m, Punkt 6 auf 4 m | 187 031,08 Pa | 241 084,28 Pa | 204 557,68 Pa | 4 über 1–2–4 |

Im Grenzfall hat die nahe Entnahmestelle den kürzesten Weg und mit 34 515,72 Pa den kleinsten Druckverlust. Die Höhe von 8 m kostet 78 453,20 Pa und macht sie trotzdem zur ungünstigsten.

Ein weiterer Grenzfall prüft den Gleichstand der Entnahmestellen 5 und 6 bei 2700 / (1000 · 9,80665) ≈ 0,2753 m Höhe, dazu je 1 mm darunter und darüber.

## Tests

27 Tests zum Rechenkern, alle bestanden:

| Datei | Inhalt |
|---|---|
| [`tests.rs`](../../src/trinkwasser/tests.rs) | Handrechnung, Höhe, Grenzfall, Gleichstand, Kennlinie, Gerät, Gleichzeitigkeit, Ring, offenes Ende, fehlender Zulauf, Zeichenrichtung |
| [`tests/eingaben.rs`](../../src/trinkwasser/tests/eingaben.rs) | fehlende und unbelegte Eingaben, nur abhängige Schritte werden ungültig, Wiederholung früherer Läufe, abgewiesene Kennwerte |
| [`tests/gegenrechnung.rs`](../../src/trinkwasser/tests/gegenrechnung.rs) | unabhängige Gegenrechnung für die drei Fälle oben und 200 erzeugte Verzweigungen |
| [`tests/modell.rs`](../../src/trinkwasser/tests/modell.rs) | derselbe Fall aus dem Leitungsnetz, Vorschau, Rücknahme, JSON, Speichern und Laden, Sanitärobjekte, Bericht |

15 Tests zur Bedienung, alle bestanden:

| Datei | Inhalt |
|---|---|
| [`tests/bedienung.rs`](../../src/trinkwasser/tests/bedienung.rs) | Befehlssuche, Weg über Leitungsnetze und zurück, Projekt ohne Netz, Eingabe über Tastatur und Maus bis Strg+Z, abgewiesene Eingabe ohne Quelle, Verwerfen, offene Eingaben beim Wechsel, Durchfluss mit Beleg, Kennlinie und Einzelwiderstand |
| [`tests/anzeige.rs`](../../src/trinkwasser/tests/anzeige.rs) | Ergebnis und Teilstrecken mit den Handwerten, Weg im Grundriss, fehlende Quelle, Ring, Esc, Bedienbarkeit bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 |

Die Gegenrechnung benutzt weder die Fließordnung noch die Rechenschritte des Moduls. Sie sucht den Weg rückwärts ab der Entnahmestelle, zählt den Durchfluss über alle Wege ab und bilanziert in Metern Wassersäule statt in Pascal. Die Kennlinie ist dort eigens ausgeschrieben.

Vorgesehener Lauf im Ordner `Plan-Rust`:

```powershell
cargo test --locked --package kionov-plan trinkwasser::
```

## Grenzen

- Keine Bemessung, keine Wahl von Rohrweiten, keine Aussage zur Hygiene und keine fachliche Freigabe.
- Der Durchfluss ist die Summe aus Menge × Gleichzeitigkeit je Entnahmestelle. Ein Spitzendurchfluss je Teilstrecke nach einem Regelwerk ist nicht enthalten.
- Ringe werden erkannt und nicht gerechnet.
- Die lineare Interpolation überschätzt das Druckgefälle zwischen zwei Punkten einer nach oben gekrümmten Kennlinie leicht. Dichter belegte Punkte verkleinern die Abweichung.
- Warmwasser und Zirkulation sind nicht Teil dieses Pakets.
- Die Tabellen zeigen höchstens 300 Zeilen. Der Bericht enthält alle.
- Einen vorhandenen Versorgungsdruck, eine Dichte oder einen Mindestfließdruck kann man ändern, aber nicht einzeln leeren.

## Offen

- Fachliche Gegenprobe durch eine Person mit Sanitärplanung, möglichst an einem bereits gerechneten Netz.
- Ein Sanitärobjekt neu anschließen und überzählige Angaben aufräumen geht bisher nur als Vorgang, nicht im Fenster.
- Im 3D-Modell ist der Weg noch nicht hervorgehoben.
- An das Agentenpanel sind die JSON-Eingänge in diesem Paket nicht angeschlossen.
- Der Rechenstand selbst wird wie bei RECH-01 nicht im Plan gespeichert. Gespeichert sind die Kennwerte mit Quellen und Eingaberevision, daraus entsteht er neu.
