# STR-09 · Umbauzustände

> Ergänzung vom 1. Januar 2027 · Für die neuen Rechenwege, Eingaben und verbleibenden Grenzen gilt die [Fachprüfung DE und AT](../STR-18/Fachpruefung-DE-AT.md). Der folgende Bericht dokumentiert den bisherigen Stand.

Stand 29. Dezember 2026 · Status: in Prüfung. Die Tests sind im gemeinsamen Lauf des Blocks bestanden, die Prüfbilder noch nicht aufgenommen.

## Was das Paket leistet

PLAN rechnet den Lastabtrag vor, während und nach dem Umbau getrennt. Wer eine tragende Wand, einen Träger oder eine Stütze aus dem Bestand entfernt, sieht im Überschlag:

- welche Decke im Bauzustand ihr Auflager verliert,
- auf welcher Länge eine Abfangung fehlt und welche Last dort bisher lag,
- welcher der drei Zustände der ungünstigste ist und warum.

Der Vergleich startet, sobald im Umbau ein Bestand festgehalten ist. Unter **Umbau · Lastabtrag** stehen die Auflagerkräfte aller drei Zustände nebeneinander, mit der Summe der Lasten und der größten Spannweite. **Abfangung vorschlagen** setzt die fehlenden Abfangungen beiderseits der alten Wand. Jede lässt sich von Hand ändern oder entfernen. Der KI-Agent nutzt dafür denselben Auftrag. Jede Änderung ist ein Schritt im Verlauf.

## So wird gerechnet

- **Vorher** ist der festgehaltene Bestand. Das vollständige Modell kommt aus dem passenden Stand der Umbauakte.
- **Während** steht nur, was vom Bestand bleibt, dazu die Abfangungen. Neue Wände, Träger und Stützen tragen noch nicht.
- **Nachher** ist der heutige Entwurf. Abfangungen zählen hier nicht mit.

Alle drei Zustände laufen durch den vorhandenen Überschlag in `Tragwerk`. Es gibt keinen zweiten Rechenkern. Das neue Modul `Tragwerk/src/umbau.rs` stellt die Zustände zusammen und sucht Strecken ohne Ersatz.

Das Gleichgewicht allein zeigt eine fehlende Abfangung nicht: Die Decke spannt dann rechnerisch einfach weiter. Deshalb prüft PLAN jede entfallende Strecke in Schritten von 10 cm. Eine Abfangung muss auf beiden Seiten stehen, auf denen eine Decke anschließt. Steht nur eine, bleibt die Warnung.

### Änderung am Überschlag für Holzbalkendecken

Wände und Stützen, die auf einer Holzbalkendecke stehen, gingen bisher über die Mitte der Rasterzelle an die Auflager. Jetzt zählt ihre genaue Lage. Steht eine Wand auf einem Auflager, geht ihre Last unmittelbar dorthin. Die Summe bleibt gleich, die Verteilung auf die Wände ändert sich etwas. Das betrifft auch Projekte ohne Umbau.

Ein Streifen der Holzbalkendecke mit eigener Spannweite zählt jetzt ab 1 m Breite. Bisher blieben Streifen weg, die schmaler als ein Viertel ihrer Länge sind. Eine Platte verteilt dort quer, Holzbalken tragen jeder für sich.

## Eigene Festlegungen

Diese Werte sind Programmgrenzen und keine Fachregeln:

| Wert | Bedeutung |
| --- | --- |
| 1,00 m | So weit neben der alten Achse gilt eine Abfangung noch als zugehörig |
| 0,60 m | Abstand der vorgeschlagenen Abfangung von der alten Achse |
| 0,30 m | Kürzere Strecken ohne Auflager werden nicht gemeldet |
| 0,5 kN/m | Ab dieser Last gilt ein Bauteil als Auflager |

## Was offen bleibt

PLAN zeigt fehlende Angaben als offen und rechnet sie nie als null:

- Betongüte und Bewehrung alter Decken. Für Stahlbeton aus dem Bestand erscheint in den Umbauzuständen keine Auslastung.
- Festigkeit und Zustand alter Holzbalken. Die Auslastung beruht auf der Startannahme des Überschlags.
- Abstand und Tragkraft der Stützen einer Abfangung. Die Tragkraft braucht eine Quelle.
- Aufstandsfläche im untersten Geschoss.

## Grenzen

- Der Umbau zählt als ein Schritt. Eine Reihenfolge mehrerer Abbrüche ist nicht abgebildet. Bautage an der Abfangung sind nur eine Angabe.
- Neue Durchbrüche in tragenden Wänden werden genannt, aber nicht gerechnet. Der Überschlag kennt keine Stürze.
- Deckenöffnungen gelten während des Umbaus wie im Bestand.
- Eigengewicht der Abfangung, Aussteifung, Wind und Erdbeben fehlen.
- Eine Wand mit geänderter Dicke oder Höhe gilt als abgebrochen und neu gebaut.
- Fehlt der passende Stand in der Umbauakte, sind nur Wände und Öffnungen des Bestands bekannt. Alles andere gilt wie heute, und das steht unter den offenen Punkten.
- Der First gilt im Überschlag weiter als gehalten. Diese Annahme stammt aus LIVE-05.

## Abnahmefall

Am Referenzumbau entfällt im Erdgeschoss die tragende Wand A auf 3,00 m und wird durch einen HEB 300 ersetzt. Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und lagen vor dem ersten Lauf fest.

| Prüfung | Soll |
| --- | --- |
| Summe der Lasten in allen drei Zuständen | G 1337,13 kN, Q 348,42 kN |
| Last auf dem Abbruchstück vorher | G 114,57 kN, Q 41,91 kN |
| Abfangung bei y 4,40 | G 66,32 kN, Q 22,30 kN |
| Abfangung bei y 5,60 | G 53,69 kN, Q 22,30 kN |
| Träger nachher, Bemessungslast | 222,3 kN |
| Ohne Abfangung | Warnung mit 3,00 m und 52 kN je Meter |

## Prüfstand

| Prüfung | Stand |
| --- | --- |
| Handrechnung vor dem ersten Lauf | liegt vor |
| Übersetzung von Programm und Tests in PLAN | ohne Fehler am 29. Dezember 2026 |
| Übersetzung der Tests im Kern | ohne Fehler am 29. Dezember 2026 |
| Tests im Kern, `Tragwerk/src/umbau/tests.rs` | bestanden |
| Tests in PLAN, `src/tragwerksumbau/tests.rs` | bestanden |
| Vier Prüfbilder, `src/fensterprobe/lastabtragsbild.rs` | vorbereitet, nicht aufgenommen |
| Bedienung im echten Fenster | offen |
| Unabhängige fachliche Gegenprobe | **offen** |
