# SAN-06 · Strangschema

Stand vom 26. Dezember 2026. **Code, Tests und Prüfbilder der ersten Fassung liegen vor. Die feste Leiste mit den Geschossnamen kam danach dazu, ihr Nachtest steht aus. Die unabhängige fachliche Gegenprobe fehlt.**

## Umfang

Der Arbeitsbereich „Strangschema“ leitet das Schema vollständig aus dem Leitungsnetz ab. Ein zweites Modell gibt es nicht. Er öffnet sich über die Befehlssuche (Strg+K) und links in der Projektübersicht unter „Listen“.

- **Schema.** Geschosse mit Fußbodenhöhe, je Netz eigene Spalten, Stränge mit Kennzeichen, Verzüge mit Länge, Zirkulation gestrichelt, Nennweiten je Geschoss und Entnahmestellen am zugehörigen Strang. Die Zeichnung hat keinen Maßstab, Höhen stehen als Zahl daran.
- **Liste.** Dieselben Entnahmestellen und Strecken als Tabelle, mit Quelle der Nennweite.
- **Spalte rechts.** Höhen, Strang, Raum, Durchfluss oder Anschlusswert der gewählten Stelle, Eingaben, Befunde und der Weg zurück ins Leitungsnetz.
- **Stand festhalten.** Das Schema merkt sich seinen Inhalt mit Planindex. Ändert sich das Modell danach, ist der Stand sofort veraltet und jede Abweichung steht mit bisherigem und heutigem Wert da.
- **Ausgabe.** `Strangschema.txt` und `Strangschema.svg` liegen im Ausgabepaket der Leitungsnetze, sobald Angaben eingetragen sind. Beide nennen Planindex, Eingaberevision und ob der Stand aktuell ist.

Gespeichert werden nur Angaben, die im Leitungsnetz fehlen: Medium eines Trinkwassernetzes, Kennzeichen, Nennweite mit Quelle und der festgehaltene Stand. Jede Änderung ist ein Schritt, den Strg+Z zurücknimmt.

## Verfahren

Das Leitungsnetz nennt ein Teilnetz mit eigener Nummer „Strang“. Hier heißt es **Netz**. Ein **Strang** ist eine lotrechte Leitung über mindestens eine Geschossgrenze, samt Verzug.

| Frage | Regel |
|---|---|
| Lotrecht | Seitlicher Versatz höchstens 0,1 × Höhenunterschied, wie in SAN-04 |
| Strang | Zusammenhängende lotrechte Strecken, die eine Geschossdecke queren |
| Anschlussleitung | Führt ein solches Stück ohne Abzweig durch genau eine Decke zu einer Entnahmestelle, ist es deren Anschluss und kein Strang |
| Verzug | Geht es am Ende eines Stücks über eine Leitung im Geschoss in genau einem weiteren Stück gleicher Richtung weiter, bleibt es ein Strang. Ein eigenes Kennzeichen dahinter trennt ihn |
| Zuordnung | Eine Entnahmestelle gehört zu dem Strang, auf den ihr Weg zur Übergabe zuerst trifft. Die Lage im Grundriss zählt nicht |
| Ohne Strang | Liegt kein Strang auf dem Weg, hängt sie direkt an der Leitung zur Übergabe |
| Offen | Kein Anschluss, keine oder mehrere Übergaben, Weg über einen Ring, schräger Geschosswechsel, ungültiger Bezug. Der Grund steht dabei |
| Medium | Warm, wenn Angaben aus SAN-02 vorliegen. Sonst ist eine Wahl nötig. Ein Widerspruch bleibt offen |
| Zirkulation | Umlauf aus SAN-03, unverändert übernommen |
| Nennweite | Nur als Eingabe mit Quelle. Rohr und Innendurchmesser aus SAN-01, SAN-03 und SAN-04 stehen zusätzlich da |
| Vorläufiges Kennzeichen | PWC, PWH, PW oder SW mit Netznummer und laufender Zahl |

Das gezeichnete Maß im Leitungsnetz ist kein Beleg für eine Nennweite. Die Strecke zeigt es mit diesem Hinweis.

## Prüffall von Hand

Synthetisches Netz `strangbeispiel` im Wohnhaus mit UG, EG und OG. Fußboden im UG bei −2,88 m, im EG bei ±0,00 m, im OG bei +3,33 m.

| Entnahmestelle | Geschoss | Weg zur Übergabe | Erwartet |
|---|---|---|---|
| 9 Ausgussbecken | UG | 39, 32 | ohne Strang, vor Strang A |
| 10 Waschtisch | EG | 40, 33, 32 | Strang A (33, 34) |
| 11 WC | EG | 41, 36, 35, 32 | Strang B (36, 37, 38) |
| 12 Spüle | EG | 42, 37, 36, 35, 32 | Strang B, Abzweig am Verzug |
| 13 Dusche | OG | 43, 34, 33, 32 | Strang A |
| 14 Waschtisch | OG | 44, 38, 37, 36, 35, 32 | Strang B hinter dem Verzug |
| 15 Außenzapfstelle | EG | keiner | offen, nicht mit der Übergabe verbunden |
| 20 Waschtisch warm | EG | 48, 46, 45 | Warmwasserstrang (46, 47) |
| 21 Dusche warm | OG | 49, 47, 46, 45 | Warmwasserstrang |
| 28 WC | EG | 56, 52, 51, 50 | Falleitung (52 bis 55) |
| 29 WC | OG | 57, 54, 53, 52, 51, 50 | Falleitung hinter dem Verzug |
| 30 Bodenablauf | UG | 58, 50 | ohne Strang, an der Sammelleitung |

**Grenzfall zwischen zwei Strängen.** Das WC im EG liegt bei x = 8,20 m, Strang A bei 7,40 m und Strang B bei 10,40 m. Es ist 0,80 m von A und 2,20 m von B entfernt, aber an B angeschlossen. Nach der Lage wäre die Antwort A, nach dem Leitungsweg ist sie B. Das Schema zeigt B.

**Verzug.** Strang B springt im EG von x = 10,40 m auf 11,40 m, also 1,00 m auf gleicher Höhe. Die Falleitung versetzt 1,00 m bei 0,02 m Höhenunterschied, das sind √(1,00² + 0,02²) = 1,0002 m.

Weitere Grenzfälle im Test: Ring zwischen beiden Strängen, schräger Geschosswechsel, fehlende Übergabe, getrennte Anschlussleitung, Anschluss lotrecht durch eine Decke, eigenes Kennzeichen hinter dem Verzug, doppeltes Kennzeichen, als kalt gewähltes Netz mit Warmwasserangaben.

## KI-Agent

Der Fachauftrag „Strangschema“ kennt `medium`, `kennzeichen`, `nennweite` für eine oder mehrere Strecken, `festhalten` und `aufraeumen`. Er führt dieselben Vorgänge aus wie die Bedienung. Quellen und eingetragene Kennzeichen verlassen den Rechner nicht. Verlauf, Höhen und Entnahmestellen ändert der Agent hier nicht, und eine Freigabe gibt es nicht.

Die Tests in [`tests/agent.rs`](../../src/strangschema/tests/agent.rs) prüfen je Vorgang Annahme mit Rücknahme, Ablehnung, veralteten Modellstand und, wo es Angaben gibt, eine fehlende Angabe. Es läuft kein Sprachmodell, die Antworten liefert der Test.

## Tests

Zur ersten Fassung (Commit 27fc4cd) gehören 25 Tests zum Strangschema, alle bestanden: 13 zu Ableitung, Zeichnung, Speichern und Ausgabe, 8 zur Bedienung ab Befehlssuche mit nachgestellten Klicks und Eingaben, ohne echtes Fenster, 4 zum Fachauftrag. Dazu kommt ein Test, der alle Haustechnikbilder der Fensterprobe herstellt.

Release-Lauf der ersten Fassung vom 26. Dezember 2026, ganze Testreihe: **2286 bestanden, 2 fehlgeschlagen, 70 übersprungen.** Die beiden Fehler liegen im Anschlussdetail (DET-03, DET-04), das dieses Paket nicht ändert:

- `anschlussdetail::agententest::beide_pakete_brauchen_eine_quelle_und_lassen_sich_zuruecknehmen`
- `anschlussdetail::sprachtest::erzeugte_texte_haben_einen_eintrag_in_der_tabelle`

Ein früherer Gesamtlauf am selben Tag meldete zusätzlich `ausgabetest::aufnahmen_pruefen_verwerfen_zuordnen_und_einzeln_zuruecknehmen`, weil im lokalen Mediendepot ein Pfad fehlte. Einzeln bestand der Test dreimal, im letzten Gesamtlauf ebenfalls. Die Ursache ist nicht geklärt.

### Feste Leiste, noch nicht nachgetestet

Beim seitlichen Rollen bleiben Name und Höhe der Geschosse in einer Leiste am linken Rand stehen. Ein Klick darauf wählt nichts, was darunter liegt. Dazu kamen zwei Tests, `geschosse_bleiben_beim_rollen_am_linken_rand` und `einpassen_zeigt_alle_straenge`, zusammen also 27.

- Der Programmcode der Leiste ist übersetzt und lief einmal in der ganzen Testreihe: 2286 bestanden, 4 fehlgeschlagen, 70 übersprungen. Die 25 bisherigen Tests zum Strangschema bestanden dabei weiter.
- Fehlgeschlagen sind die zwei Tests im Anschlussdetail und die beiden neuen. Diese erwarteten die Höhe +3,330 m nur einmal im ganzen Fenster, fanden sie aber zweimal. Als Ursache gilt der Projektbrowser, der dieselben Geschosse mit Höhen nennt.
- Beide Tests zählen jetzt nur noch die Zeichenfläche. **In dieser Fassung sind sie weder übersetzt noch gelaufen.**
- Von der Leiste gibt es noch kein Prüfbild.

## Prüfbild

Die Beschreibung gilt für die erste Fassung ohne feste Leiste.

Die Fensterprobe erzeugt „Strangschema“, „Strangschema-Veraltet“ und „Strangschema-Schmutzwasser“ im echten Fenster bei 1440, 1280, 1024 und 720 Punkten Breite. Angesehen wurden alle drei Ansichten bei 1440 sowie je eine bei 1280, 1024 und 720.

- Entnahmestelle 11 (WC im EG) hängt sichtbar am Strang PWC 01.1 und nicht am näheren Strang K-A.
- Der Verzug von 1,00 m, die offene Nennweite an Entnahmestelle 14 und die nicht verbundene Außenzapfstelle 15 sind erkennbar.
- Kommt im Modell eine Waschmaschine dazu, steht oben „Veraltet · 2 Abweichungen zum Modell“ und rechts, welche.
- Warmwasser zeigt die Zirkulation gestrichelt mit eigener Nennweite, die Falleitung ihren Verzug und die Lüftung.

Die erste Fassung ließ die gewählte Strecke außerhalb des Ausschnitts liegen und zeigte keine Nennweite an den liegenden Leitungen. Beides ist behoben: Die Auswahl rückt in den Ausschnitt, „Einpassen“ zeigt das ganze Schema und „Lesbar“ die normale Größe.

## Entscheidungen

- Hydraulischer Weg statt Lage im Grundriss. Nur er sagt, welcher Strang eine Stelle versorgt oder entwässert.
- Eine einzelne Entnahmestelle lotrecht über einem Abzweig bekommt keinen eigenen Strang. Sonst entstünde für jedes Waschbecken im Geschoss darüber ein Strang.
- Vorläufige Kennzeichen folgen der kleinsten Streckennummer und sind als vorläufig bezeichnet. Für die Ausführung gehören eigene Kennzeichen eingetragen.
- Der festgehaltene Stand enthält den lesbaren Inhalt des Schemas und keine Prüfsumme. So lässt sich jede Abweichung benennen.

## Grenzen und offene Punkte

- Die unabhängige fachliche Gegenprobe durch eine Fachperson fehlt.
- Das Schema bemisst nichts und prüft keine Hygieneregeln.
- Armaturen, Absperrungen, Dämmung, Revisionsöffnungen und Sinnbilder nach Norm sind nicht enthalten. Das Leitungsnetz kennt sie nicht.
- Regenwasser gehört zu REG-01 und fehlt im Schema.
- Ein Verzug, an dem sich die Leitung in mehrere Stränge teilt, wird nicht zusammengefasst. Dort beginnen neue Stränge.
- Ein eigenes Planblatt im Planbuch gibt es nicht, nur die SVG-Datei im Ausgabepaket.
- Nachtest und Prüfbild der festen Leiste stehen aus, ebenso der erste bestandene Lauf des Tests zu „Einpassen“.
- Im schmalen Fenster ist nur ein Geschoss zugleich zu sehen.
- Oberfläche und Ausgabe gibt es nur auf Deutsch.
- Ein echtes Sprachmodell hat den Fachauftrag noch nicht ausgeführt.

## Gemeinsame Dateien

Einzelne Einhängezeilen in `main.rs`, `app.rs`, `detail.rs`, `bedienung.rs`, `dateien.rs`, `arbeitsplatz.rs`, `einstieg.rs`, `fachmodelle.rs`, `journal/ausstattung.rs`, `netze/fachmodell.rs`, `rahmen/browser.rs`, `agent/fachauftraege.rs` und die Anzahl in dessen Test. `fensterprobe/technikbild.rs` hat drei Bilder mehr.

`trinkwasser.rs` gibt den Umlauf aus SAN-03 frei, `abwasser.rs` den Innendurchmesser, die Grenze für lotrechte Strecken und die Wortwahl zum Kanalanschluss. Die Rechnungen dort sind unverändert. `netze/trinkwasser.rs` enthält das Beispielnetz.
