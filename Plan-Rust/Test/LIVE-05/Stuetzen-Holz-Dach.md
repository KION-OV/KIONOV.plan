# LIVE-05 · Stützen, Holz und Dach rechnen beim Zeichnen mit

Stand 29. Dezember 2026. Programm und alle Tests übersetzen, auch die Tests der Bibliotheken `Tragwerk` und `bewehrung`. Die Tests sind noch nicht gelaufen, die Prüfbilder nicht aufgenommen und die Rechenzeiten nicht gemessen. Das folgt im gemeinsamen Testlauf. Eine fachliche Abnahme steht aus.

## Was neu ist

Der Überschlag aus [LIVE-02](../LIVE-02/Tragwerk.md) kannte nur Stahlbetondecken auf Wänden. Jetzt schätzt er auch diese Bauteile ein:

| Bauteil | Was gerechnet wird | Rat in der Oberfläche |
| --- | --- | --- |
| Holzbalkendecke | Biegung, Querkraft und Durchbiegung der Balken | ausreichende Balkenhöhe, tragende Wand oder Träger quer darunter |
| Öffnung in Balkenlage oder Dach | Wechsel und mitbelastete Nachbarhölzer der Decke, mitbelastete Sparren im Dach | stärkere oder doppelte Hölzer, Rand unterstützen |
| Sparren | Biegung, Querkraft und Durchbiegung | ausreichende Sparrenhöhe, Pfette in der Mitte |
| Träger | Stahlbeton, Holz oder Walzprofil | ausreichende Höhe, weitere Stütze |
| Stütze | Knicken unter mittiger Last | ausreichende Seitenlänge, weitere Stützen |
| Durchstanzen | Stahlbetondecke an Betonstützen und freien Wandenden | ausreichende Deckendicke oder Bügel im Beton |

Es bleibt bei zwei Rückmeldungen. Zuerst erscheinen die Spannweiten aus der Geometrie, danach folgt der Überschlag.

Die Oberfläche nennt das Ergebnis Überschlag und sagt dazu: „Kein Nachweis.“ Das Projekt wird nur gelesen. Es gibt deshalb keinen neuen Bedienschritt und kein geändertes Dateiformat.

## Wie die Last nach unten läuft

1. Die Sparren geben ihre Last an Kniestöcke, Wände und Pfetten ab.
2. Jede Decke gibt ihre Last an Wände, Träger und Stützen darunter ab.
3. Träger geben sie an Stützen und Wände weiter. Stützen belasten die nächste Decke oder Stütze.

Kann eine Decke nicht vollständig gerechnet werden, fehlt ihre Last weiter unten. Träger und Stützen darunter bleiben dann offen, statt mit zu wenig Last zu rechnen.

## Welche Rechenkerne dahinterstehen

Es gibt keine zweite Bemessung. Der Überschlag stellt nur Lasten, Auflager und Startannahmen zusammen.

| Bauteil | Vorhandener Kern | Norm |
| --- | --- | --- |
| Holzbalken, Sparren, Holzträger, Holzstützen | Holzbau, Tragfähigkeit und Verformung | DIN EN 1995-1-1 mit A2 und NA |
| Stahlbetonstütze | Druckglied, Verfahren mit Nennkrümmung | DIN EN 1992-1-1/NA, 5.8.8 |
| Stahlbetonträger | Betonträger, dazu Biegeschlankheit wie bei Decken | DIN EN 1992-1-1/NA, 6.1, 6.2.3 und 7.4.2 |
| Stahlträger und Stahlstützen | Stahlbau | DIN EN 1993-1-1/NA, 6.3 |
| Durchstanzen | Modul Bewehrung, Rundschnitte und Widerstand | DIN EN 1992-1-1/NA, 6.4 |

Balken und Wechsel kommen aus der Balkenlage in PLAN, Sparren aus der Sparrenlage von [BIM-44](../BIM-36/Sparrenlage.md).

## Startannahmen

Alle Annahmen stehen beim Ergebnis in der Oberfläche.

| Eingabe | Aus dem Projekt | Sonst als Startannahme |
| --- | --- | --- |
| Balken | Querschnitt, Abstand, Richtung, Schichten | C24, trockene Räume |
| Sparren | Höhe aus dem Dachtyp, Abstand aus der Sparrenlage | Breite 8 cm, Abstand 80 cm, C24 |
| Dachgewicht | Schichten des Dachtyps | Wichten ohne Beleg im Projekt |
| First | | Eine Firstpfette trägt. Sie ist selbst nicht gerechnet. |
| Schnee auf geneigten Dächern | Tragwerksstand mit Beleg | 0,85 kN/m² am Boden, zusätzlich als offene Angabe genannt |
| Stützen und Träger | Querschnitt und Baustoff | C25/30 mit B500, GL24h, S235, ausgesteiftes Gebäude, mittige Last |
| Bewehrung | | Stütze etwa 1 %, Träger eine Lage Ø 20 mit Bügeln Ø 10 alle 10 cm |
| Durchstanzen | | obere Bewehrung Ø 10 alle 10 cm, Beiwert β aus der Lage, am Wandende 1,35 |

## Regeln

- Balken, Sparren und Träger liegen von Auflager zu Auflager. Durchlaufwirkung zählt nicht, das liegt bei der Durchbiegung auf der sicheren Seite. Überstände werden mit und ohne ihre entlastende Wirkung gerechnet, der größere Wert gilt.
- Durchbiegung von Holz: am Anfang höchstens l/300, am Ende l/200, abzüglich Überhöhung l/300. Bei Stahl gilt l/300 als übliche Grenze.
- Schnee und Nutzlast wirken mit ihrer Lastdauer. Ständige Last allein wird mitgeprüft, weil Holz unter Dauerlast weniger trägt.
- Durchstanzen zeigt zwei Stufen. Reicht die Decke nur mit Bügeln, erscheint ein Hinweis. Reicht sie auch damit nicht, erscheint eine Warnung. Decken unter 20 cm dürfen keine Durchstanzbewehrung bekommen und zählen ohne sie.
- Die Auslastung in der Leiste ist der größte Wert aller Bauteile. Wechsel und ihre Nachbarhölzer haben einen eigenen Wert und einen eigenen Hinweis. PLAN legt sie selbst mit dem Querschnitt der übrigen Balken an, und dieser eine Wert würde sonst alles andere verdecken.
- Je Geschoss nennt die Oberfläche nur die ungünstigste Stütze und den ungünstigsten Träger, dazu die Zahl der weiteren überlasteten.

## Abnahmefälle

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem ersten Programmlauf fest.

| Fall | Sollwert | Test | Ergebnis |
| --- | --- | --- | --- |
| Holzbalken 10/20, 5,00 m | Biegung 1,03, Schub 0,49, Durchbiegung 1,79, es reichen 26 cm | `holzbalken_gegen_handrechnung` | offen |
| Sparren 8/20, 45°, 7,07 m | Biegung 0,96, Durchbiegung 2,56, Traufe 3,35 und 0,68 kN | `sparren_gegen_handrechnung` | offen |
| Stahlbetonstütze 30/30 | 1341 kN bei 3,50 m, 1402 kN bei 3,09 m | `stahlbetonstuetze_gegen_handrechnung` | offen |
| Unterzug 30/50, 6,00 m | Biegung 0,79, Bügel 0,52, Schlankheit 0,91 | `unterzug_gegen_handrechnung` | offen |
| Durchstanzen, Innenstütze und Wandende | 1,20 und 0,86, am Wandende 0,70 und 0,50 | Tests in `durchstanzen/ueberschlag.rs` | offen |
| Holzstütze 16/16 und HEB 200 | 0,50 und 0,78 | `holzstuetze_gegen_handrechnung`, `stuetze_heb_200` | offen |
| Referenzumbau | Balken 5,00 m, mindestens 1,75, Sparren 2,56 | `referenzumbau_zeigt_balken_und_sparren` | offen |
| Referenzbüro mit ergänztem Unterzug | vier Stützen je Geschoss, Last wächst nach unten, Unterzug 6,00 m | `referenzbuero_zeigt_stuetzen_unterzug_und_durchstanzen` | offen |

Das Referenzbüro selbst hat keinen Unterzug. Der Test zeichnet ihn zwischen zwei Stützen ein, das Referenzgebäude bleibt unverändert.

Tests: `Tragwerk/src/ueberschlag/tests/staebe.rs`, `Tragwerk/src/stahlbau/ueberschlag.rs`, `Tragwerk/module/bewehrung/src/durchstanzen/ueberschlag.rs` und `src/mitrechnung/tragwerk/tests.rs`.

## Grenzen

- **Holz:** Schwingungen, Brandschutz, Auflagerpressung und Verbindungen fehlen. Bei Wohnungsdecken ab etwa 4 m entscheidet oft die Schwingung.
- **Dach:** Wind, Schneeanhäufungen, die Druckkraft im Sparren und der Schub an der Traufe fehlen. Wechsel, Grat- und Kehlsparren sind nicht bemessen.
- **Kehlbalken:** Eine Decke unter den Sparren zählt nicht als Auflager. Sie wird erst wirksam, wenn dort ein Träger als Pfette gezeichnet ist. Ihre Last fehlt im Dach.
- **Stützen:** Biegung aus Rahmenwirkung, Anprall und Brandschutz fehlen. Das gilt besonders für Rand- und Eckstützen.
- **Träger:** Verdrehung, Anschlüsse und Rissbreite fehlen. Beim Lastabtrag der Decken gelten Träger als starr.
- **Durchstanzen:** Stellen am Deckenrand und an Öffnungen, Wandecken sowie Stützen aus Holz oder Stahl bleiben offen, sofern der vorhandene Kern sie nicht erfasst. Der Beiwert β setzt ähnlich lange Nachbarfelder voraus.
- Schneelast: Der angenommene Wert gilt für Zone 2 in Deutschland. In Bergregionen ist er deutlich zu klein.
- Es gelten die deutschen Regeln, auch wenn das Projekt an einem anderen Ort liegt.
- Die Wichten für Dachziegel, Holzfaser, Dämmung und Gipskarton sind am Normtext zu prüfen.

## Offener Prüfstand

1. Alle Tests im gemeinsamen Lauf ausführen und die Spalte Ergebnis füllen. Neben der Anwendung gehören `cargo test -p tragwerk` und `cargo test -p struct-bewehrung` dazu, dort stehen die Handrechnungen.
2. Rechenzeiten messen, Ziel unter 2 Sekunden auch im Hotel: `cargo test --release zeiten_referenzgebaeude -- --ignored --nocapture`. Gleiche Balken und Sparren werden nur einmal bemessen, Rundschnitte beim Durchstanzen je Decke gemerkt.
3. Vier Prüfbilder aufnehmen: `Tragwerk-Umbau-Werte`, `Tragwerk-Umbau-Hinweise`, `Tragwerk-Buero-Werte`, `Tragwerk-Buero-Hinweise`.
4. Texte und Annahmen fachlich durchsehen.
