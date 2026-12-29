# LIVE-02 · Tragwerk rechnet beim Zeichnen mit

Stand 29. Dezember 2026. Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Kennzahlenleiste ist an allen fünf Referenzgebäuden angesehen. Eine fachliche Abnahme steht aus.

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
| Raum 7,20 × 5,00 m, Spannrichtung | 5,00 m über die kurze Seite | bestanden |
| Last und Summe der Auflagerkräfte | g 6,185, q 1,5 kN/m², zusammen 381,6 kN | bestanden |
| Auslastung bei 18 cm | 0,92, es reichen 17 cm | bestanden |
| Feldmomente nach Navier | 19,9 und 11,4 kNm/m | bestanden |
| Mittelwand eingezogen | Biegeschlankheit 0,51 statt 0,92 | bestanden |
| Wand darunter gelöscht | Warnung mit Sprung zur Wand oben, 5,00 m | bestanden |
| Einachsig über 7,20 m | 1,33, mindestens 24 cm | bestanden |
| Projektangabe, Wiederverwendung, Abbruch, leeres Projekt | siehe Test | bestanden |

Tests: `Tragwerk/src/ueberschlag/tests.rs` und `src/mitrechnung/tragwerk/tests.rs`.

Rechenzeiten in Millisekunden, gemessen am 29. Dezember 2026 unter Linux auf einem stark ausgelasteten Rechner mit acht Kernen. Ziel sind weniger als 2 Sekunden.

| Gebäude | Erste Rückmeldung | Überschlag | Wiederholung | Ergebnis |
| --- | ---: | ---: | ---: | --- |
| Referenzwohnhaus | 20 | 131 | 20 | 125 % |
| Referenzumbau | 26 | 28 | 26 | offen, Holzbalkendecken |
| Referenzhotel | 188 | 821 | 150 | 333 % |
| Referenzbüro | 143 | 729 | 165 | 283 % |
| Referenzmehrfamilienhaus | 65 | 505 | 60 | trägt nicht |

Aufruf: `cargo test --release zeiten_referenzgebaeude -- --ignored --nocapture`.

Die Referenzgebäude sind Entwürfe ohne Bemessung. Hohe Werte sind deshalb zu erwarten: Im Mehrfamilienhaus spannt eine 22 cm dicke Decke 8,50 m, im Büro steht eine Flachdecke auf Stützen, und im Hotel fehlen unter den Zimmerwänden im Erdgeschoss tragende Wände.

## Bei der Durchsicht der Prüfbilder behoben

- Gebäude mit mehreren Treppen je Geschoss wurden abgelehnt. Hotel und Büro blieben deshalb ohne Ergebnis.
- Die Querkraft wurde direkt an Wandenden abgelesen, wo das Rechenmodell Spitzen zeigt.
- Eine 17,5 cm dick gezeichnete Mauerwerkswand hat im Standardaufbau 14,5 cm Kern und galt deshalb als nicht tragend.
- Findet der Überschlag kein Gleichgewicht, steht jetzt „Trägt nicht“ statt einer Prozentzahl.
