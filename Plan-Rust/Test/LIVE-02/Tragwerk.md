# LIVE-02 · Tragwerk rechnet beim Zeichnen mit

Stand 28. Dezember 2026. **Die Tests sind geschrieben, aber noch nicht gelaufen. Es gibt noch keinen Vergleich mit der Handrechnung und keine gemessenen Rechenzeiten.** Der Tragwerkskern ist ohne seine Tests übersetzt. Die vollständige Übersetzung der App und aller Tests steht noch aus. Alles folgt im gemeinsamen Prüflauf.

## Was neu ist

Sobald ein Gebäude mit Decken gezeichnet ist, gibt das Tragwerk von selbst Rückmeldung. Niemand muss vorher Annahmen bestätigen.

1. **Erste Rückmeldung:** PLAN erkennt tragende Wände, Spannweiten und Spannrichtung. Hinweise nennen zu dünne Decken, Decken ohne Auflager und Wände, unter denen keine tragende Wand steht.
2. **Überschlag:** Jede Stahlbetondecke wird mit dem vorhandenen Tragwerkskern gerechnet, vom Dach nach unten. Die Auflagerkräfte laufen über die Wände auf die Decke darunter. Ergebnis sind Auslastung, ausreichende Dicke und Wandlast.

Das Ergebnis heißt immer Überschlag und ist nie ein Nachweis. Tragangaben, Tragwerksstand und gespeicherte Ergebnisse werden nur gelesen.

Der Rechendienst zeigt die erste Rückmeldung an, während der Überschlag noch läuft.

## Woher die Eingaben kommen

| Eingabe | Aus dem Projekt | Sonst als Startannahme |
| --- | --- | --- |
| Tragende Wand | Tragangabe, übernommene Tragfunktion, Tragabsicht am Wandfuß | nach Baustoff und Dicke: Mauerwerk ab 14 cm ohne Putz, Stahlbeton ab 12 cm, Brettsperrholz ab 8 cm, Ständerwand nie |
| Eigengewicht | Schichten der Wände und Decken, übernommene Auflast | Wichten ohne Beleg im Projekt, so gekennzeichnet |
| Nutzlast | Kategorie an der Decke, Nutzung im Tragwerksstand, Raumnutzung | Wohnen A2 mit 1,5 kN/m² |
| Schnee | Tragwerksstand mit Beleg | bleibt offen, die Dachdecke wird ohne Schnee gerechnet |
| Wind | | bleibt offen |
| Beton und Stahl | | C25/30, B500, Ø 10 alle 10 cm, Deckung 2 cm |

Steht im Projekt ein anderer Beton, erscheint er unter den offenen Angaben. Der Überschlag bleibt bei C25/30.

## Regeln

- Maßgebend ist der größte Wert aus Biegeschlankheit, Biegung und Querkraft ohne Bügel nach DIN EN 1992-1-1 mit deutschem Anhang.
- Biegeschlankheit: l/d höchstens 35 · K. K ist 1,0 im Einfeld, 1,3 im Endfeld, 1,5 im Innenfeld, 1,2 auf Stützen und 0,4 beim Kragarm. Ein Nachbarfeld zählt, wenn es mindestens halb so lang ist.
- Liegt ein Feld in beiden Richtungen auf, gilt die kürzere Spannweite.
- Die Querkraft gilt nach DIN EN 1992-1-1, 6.2.1 (8), im Abstand der Nutzhöhe d vom Auflagerrand. Um Stützen und freie Wandenden zählt sie erst ab 2 d. Innerhalb davon ist das Durchstanzen zu prüfen, das als offener Punkt erscheint.
- Für die ausreichende Dicke werden 12 bis 35 cm in Schritten von 1 cm geprüft.
- Unveränderte Decken werden wiederverwendet. Der Schlüssel enthält Form, Auflager und Lasten. Ein neuer Zeichenschritt bricht die laufende Rechnung ab.

## Grenzen

- Mauerwerk: nur die Last je Meter, weil die Festigkeit fehlt. Eine Auslastung wäre geraten.
- Holzbalkendecken geben ihre Last in Balkenrichtung an die Wände, ohne Bemessung.
- Nicht gerechnet: Durchstanzen, Stützen, Träger, Gründung, geneigte Dächer, freie Platten, Treppenlasten, Wind, Erdbeben und Aussteifung.
- Träger gelten als starr. Die Nutzlast steht überall gleichzeitig. Abhebende Ecken werden nicht verfolgt.
- Schräge Wände folgen dem Rechenraster in Stufen.
- Decken haben keine Objektnummer. Der Sprung aus einer Deckenmeldung führt zu einer Wand am Rand des Feldes.
- Es gelten die deutschen Regeln, auch wenn das Projekt an einem anderen Ort liegt.
- Die Wichten für Estrich, Belag, Putz, Mauerwerk und Dämmung sind am Normtext zu prüfen.

## Prüfungen

Sollwerte stehen in der [Handrechnung](Handrechnung.md), festgelegt vor dem Programm.

| Prüfung | Sollwert | Ergebnis |
| --- | --- | --- |
| Raum 7,20 × 5,00 m, Spannrichtung | 5,00 m über die kurze Seite | noch nicht gelaufen |
| Last und Summe der Auflagerkräfte | g 6,185, q 1,5 kN/m², zusammen 381,6 kN | noch nicht gelaufen |
| Auslastung bei 18 cm | 0,92, es reichen 17 cm | noch nicht gelaufen |
| Feldmomente nach Navier | 19,9 und 11,4 kNm/m | noch nicht gelaufen |
| Mittelwand eingezogen | Biegeschlankheit 0,51 statt 0,92 | noch nicht gelaufen |
| Wand darunter gelöscht | Warnung mit Sprung zur Wand oben, 5,00 m | noch nicht gelaufen |
| Einachsig über 7,20 m | 1,33, mindestens 24 cm | noch nicht gelaufen |
| Projektangabe, Wiederverwendung, Abbruch, leeres Projekt | siehe Test | noch nicht gelaufen |

Tests: `Tragwerk/src/ueberschlag/tests.rs` und `src/mitrechnung/tragwerk/tests.rs`.

Die Rechenzeiten der fünf Referenzgebäude liefert `cargo test --release zeiten_referenzgebaeude -- --ignored --nocapture`. Ziel sind weniger als 2 Sekunden.
