# SAN-04 · Schmutzwasser

Stand vom 25. Dezember 2026. **Übersetzt und getestet.** 16 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Auch die Tests zur Anbindung an den KI-Agenten bestanden, ohne echtes Sprachmodell. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben. Die Referenzwerte unten stammen aus einer eigenen Rechnung in Python außerhalb des Programms.

## Umfang

Das neue Fenster „Schmutzwasser“ öffnet sich über die Befehlssuche. Es liest Punkte, Strecken und Höhen aus dem Gewerk Abwasser im Leitungsnetz. Der Übergabepunkt ist dort der Kanalanschluss, Entnahmestellen sind die Entwässerungsgegenstände.

- **Strecken.** Je Strecke stehen Lage, Summe der Anschlusswerte, Abfluss, Innendurchmesser, Gefälle, Füllungsgrad und Geschwindigkeit in einer Tabelle.
- **Gegenstände.** Anschlusswert und Dauer- oder Pumpenabfluss mit Quelle, dazu die Länge bis zur ersten belüfteten Stelle.
- **Vorgaben.** Abflusskennzahl, Rauheit, Viskosität, zulässiger Füllungsgrad, Mindestgeschwindigkeit, zulässiger Abfluss der Falleitung, Anschlusswinkel, Grenzlänge und Lüftungsart. Einzelne Strecken können abweichen.
- **Befunde mit Grund.** Zu hoher Füllungsgrad, überlastete Falleitung, Gegengefälle, Zufluss gegen die Fließrichtung, kleiner werdender Durchmesser, fehlende Lüftung und offene Angaben. Ein Klick wählt die Stelle.
- **Grundriss.** Das Netz erscheint mit Fließrichtung. Hervorgehoben ist die gewählte Strecke oder der Fließweg des gewählten Gegenstands. Stellen mit Befund sind rot.
- **Bericht.** `Schmutzwasser.txt` im Ausgabepaket nennt jede Eingabe mit Quelle und alle Zwischenwerte.

## Verfahren

| Schritt | Rechnung |
|---|---|
| Schmutzwasserabfluss | größerer Wert aus K · √ΣDU und größtem einzelnen DU, dazu der Dauerabfluss. K und DU gelten mit Werten in l/s |
| Gefälle | Höhenunterschied der Rohrachse durch die waagrechte Länge |
| Füllungsgrad | Formel von Prandtl und Colebrook mit dem hydraulischen Durchmesser der Teilfüllung, gesucht wird die kleinste passende Wassertiefe |
| Falleitung | Abfluss gegen den eingetragenen zulässigen Abfluss |
| Anschlussrichtung | Winkel zwischen Zufluss und Sammelleitung im Grundriss |
| Unbelüftete Anschlussleitung | Länge liegender Strecken bis zur ersten Falleitung oder belüfteten Strecke |

Der Ansatz mit Anschlusswerten und Abflusskennzahl entspricht dem üblichen Vorgehen für Schwerkraftentwässerung innerhalb von Gebäuden, etwa in EN 12056-2. Die Norm wurde für dieses Paket nicht eingesehen. Zahlenwerte und Tabellen daraus sind nicht hinterlegt. Alle Grenzwerte sind Eingaben mit Quelle.

Als Falleitung gilt eine Strecke, die auf einen Meter Höhe höchstens 10 cm zur Seite ausweicht. Das ist eine Festlegung dieses Moduls.

## Prüffälle mit Referenz

Prüfnetz: Kanal, Sammelleitung mit zwei Strecken von je 4 m, Falleitung, WC, Waschtisch, Dusche und Lüftung über Dach. Synthetische Werte: DU 2,0, 0,5 und 0,6 l/s, K = 0,5, Rauheit 1 mm, Viskosität 1,31 mm²/s.

| Größe | Wert |
|---|---:|
| Falleitung, 0,5 · √2,5 = 0,79 l/s, maßgebend ist das WC | 2,00 l/s |
| Falleitung mit K = 1,5 | 2,3717 l/s |
| Sammelleitung mit K = 1,5 und ΣDU = 3,1 l/s | 2,6410 l/s |
| Sammelleitung 100 mm, 2 %, 2 l/s: Füllungsgrad und Geschwindigkeit | 0,3434 · 0,8377 m/s |
| Anschluss WC 90 mm, 2 % | 0,3993 · 0,8435 m/s |
| Anschluss Waschtisch 50 mm, 3 % | 0,3978 · 0,6867 m/s |
| Anschluss Dusche 50 mm, 2,83 % | 0,4467 · 0,7069 m/s |
| Anschlusswinkel der Dusche | 45° |

**Unabhängige Gegenproben:** Halb gefüllt führt das Rohr genau die Hälfte der Vollfüllung bei gleicher Geschwindigkeit. Der größte Abfluss liegt bei rund 94 % Wassertiefe über der Vollfüllung. Aus dem Abfluss zurückgerechnet ergibt sich dieselbe Wassertiefe.

**Grenzfälle:** Zufluss mit genau 90° und mit 135°, 2 l/s in einem zu kleinen Rohr, Leitung mit Gegengefälle, Abfluss null, Gegenstand ohne Anschlusswert.

## KI-Agent

Der Fachauftrag „Schmutzwasser“ in [`src/abwasser/fachauftrag.rs`](../../src/abwasser/fachauftrag.rs) bietet `vorgaben`, `strecke`, `gegenstand` und `aufraeumen`, dazu `hoehen` aus SAN-05.

Der Agent schlägt nur vor. Die Karte zeigt jede geänderte Angabe mit altem und neuem Wert samt Quelle, die Folgen und was danach noch offen ist. Ins Projekt kommt der Vorschlag erst, wenn eine Person ihn annimmt, als ein Schritt mit Strg+Z. Hat sich das Modell inzwischen geändert, gilt der Vorschlag als veraltet. Eine Freigabe kann der Agent nicht erteilen, dafür gibt es keinen Vorgang.

Fehlt ein Wert oder seine Quelle, nennt die Meldung die Angabe beim Namen, und es entsteht kein Vorschlag. Quellen bleiben auf dem Rechner. Aus dem Projekt gehen nur Kennungen, Namen aus dem Modell, eingetragene Zahlen und die Liste der offenen Angaben an das Sprachmodell.

Die Fachoperation ersetzt einen Block immer ganz. Würde der Agent sie unmittelbar füllen, ginge alles verloren, was er nicht erwähnt. Er nennt deshalb nur die Änderungen. [`block/auftrag.rs`](../../src/trinkwasser/block/auftrag.rs) führt sie mit dem Bestand zusammen und ruft danach denselben Vorgang auf wie die Bedienung. Gerechnet wird mit denselben Verfahren.

Die Tests liegen in [`tests/agent.rs`](../../src/abwasser/tests/agent.rs). `jede_operation_zum_schmutzwasser` prüft je Vorgang Annahme mit Rücknahme, Ablehnung, fehlende Angabe und veralteten Modellstand. Es läuft kein Sprachmodell, die Antworten liefert der Test.

## Tests

16 Tests bestanden. Sie liegen in [`src/abwasser/tests.rs`](../../src/abwasser/tests.rs) und decken Handrechnung, Referenz, Grenzfälle, Anschlussrichtung, Lüftung, fehlende Angaben, Ringe, Veralten nach einer Netzänderung, alte Projekte, Speichern und Laden, Rücknahme sowie Bedienung mit Klicks bei drei Fenstergrößen ab.

## Entscheidungen

- Der zulässige Abfluss einer Falleitung hängt von Durchmesser, Abzweigform und Lüftung ab. Er bleibt eine Eingabe mit Quelle.
- Das Nennmaß aus dem Leitungsnetz wird angezeigt, aber nicht gerechnet. Maßgebend ist der eingetragene Innendurchmesser.
- Ein offenes Ende über seinem Anschluss gilt als Lüftung und nicht als Fehler.
- Mischwasser gibt es hier nicht. Regenwasser bleibt in der Dachentwässerung.

## Grenzen und offene Punkte

- Lüftungsleitungen werden nicht bemessen.
- Ein Bogen wird nicht als Anschluss geprüft. Der Winkel zählt nur an einem Zusammenfluss.
- Rückstau und Ablagerung über längere Zeit sind nicht abgebildet.
- Hebeanlagen gehen nur mit ihrem eingetragenen Pumpenabfluss ein.
- Alle Ergebnisse sind eine Vorbemessung, bis eine Fachperson sie freigibt.

## Gemeinsame Dateien

Neues Buchfeld `abwasser` und neuer Befehl „Schmutzwasser“. Geändert sind je wenige Zeilen in `src/main.rs`, `src/app.rs`, `src/bedienung.rs`, `src/dateien.rs`, `src/detail.rs`, `src/einstieg.rs`, `src/flaeche.rs`, `src/journal/ausstattung.rs`, `src/fachmodelle.rs` und `src/netze/fachmodell.rs`. In `src/netze/trinkwasser.rs` liest dieselbe Funktion jetzt auch das Gewerk Abwasser. `src/netze.rs` ist unverändert.

Für den KI-Agenten: [`src/agent/fachauftraege.rs`](../../src/agent/fachauftraege.rs) mit einer Zeile je neuem Fachauftrag, die Anzahl im Verzeichnistest und die Prüfhilfe `operation` in [`probe.rs`](../../src/agent/fachauftraege/probe.rs).
