# STR-02 · Stabmodell und Lager

Stand 30. Dezember 2026 · Status: in Prüfung

## Was das Paket leistet

PLAN bildet aus Stützen, Unterzügen und Trägern des Gebäudemodells ein räumliches Stabmodell mit Lagern, Gelenken und Lasten. Das Fenster **Stabmodell aus Stützen und Trägern** öffnet sich über die Befehlssuche. Es zeigt je Bauteil:

- ob das System steht oder beweglich ist,
- die Lasten nach ihrer Herkunft, getrennt nach ständig (G) und veränderlich (Q),
- alle Annahmen, offene Punkte und einen Prüfwert für den Stand der Eingaben.

Drei Angaben stehen nicht in der Geometrie und lassen sich ergänzen: gelenkige oder biegesteife Enden, die waagrechte Halterung durch die Decke und einzelne Zusatzlasten mit Quelle. Jede Änderung ist ein Schritt im Verlauf. Der KI-Agent nutzt dafür denselben Auftrag.

## Welcher Rechenkern rechnet

Der Kern aus STRUCT liegt vollständig im Repository unter `Tragwerk`. Er löst räumliche Stabwerke mit Endgelenken, Federn und Lagern und prüft das Gleichgewicht. STR-02 schreibt keinen zweiten Kern. Das neue Modul `Tragwerk/src/stabmodell.rs` leitet nur das Modell ab und ruft den vorhandenen Löser auf. Die Lasten aus Decken und Dach kommen aus dem Überschlag von LIVE-05.

## So entsteht das Modell

| Bauteil im Projekt | Im Stabmodell |
| --- | --- |
| Stütze | Stab vom Fuß bis zur Trägerachse, am Fuß in allen Richtungen gehalten |
| Träger oder Unterzug | läuft von Auflager zu Auflager, über Zwischenstützen durch |
| Enden | gelenkig, bis das Projekt etwas anderes sagt |
| Tragende Wand | hält den Träger lotrecht und waagrecht |
| Träger auf Träger | gemeinsamer Knoten, der obere Träger liegt gelenkig auf |
| Decke über dem Geschoss | hält die Stützenköpfe in X und Y, nicht lotrecht |

Jedes Geschoss steht für sich. Die Deckenlasten aus dem Überschlag enthalten schon, was von oben kommt. Ein gemeinsamer Rahmen über mehrere Geschosse würde diese Lasten doppelt zählen.

Achsen, die knapp nebeneinander liegen, rücken zusammen. Um wie viel, steht bei den Annahmen.

## Bewegliche Systeme

Trägt ein System nicht, gibt es keine Schnittgrößen. PLAN nennt die beteiligten Bauteile, die Richtung der Bewegung und was hilft. Findet ein Träger kein Auflager, steht das ebenso in der Meldung.

Dafür rechnet derselbe Löser ein zweites Mal mit sehr weichen Federn. Was sich dabei stark verschiebt, ist beweglich.

## Eigene Festlegungen

Diese Werte sind Programmgrenzen und keine Fachregeln:

| Wert | Bedeutung |
| --- | --- |
| 0,10 m | Näher liegende Anschlüsse auf einem Träger sind ein Knoten |
| 0,05 m | Kürzere Stäbe werden nicht gerechnet |
| 1,00 m | So weit darf eine Stütze über den obersten Träger hinausragen, ohne dort einen eigenen Stab zu bekommen |
| 0,00001 · EI/L | Hilfsfeder gegen das Verdrehen eines gelenkig gelagerten Trägers um seine Achse |

## Grenzen

- Kein Rahmen über mehrere Geschosse. Stützen aus dem Geschoss darüber wirken nur mit ihrer Last.
- Kein Wind und kein Erdbeben. Waagrechte Kräfte gibt es nur als Zusatzlast.
- Wände sind starre Auflager und keine Scheiben.
- Die Stützenfüße setzen sich nicht.
- Träger, die sich im Kreis gegenseitig abstützen, bleiben offen.

## Prüfstand

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und lagen vor dem ersten Lauf fest.

| Prüfung | Stand |
| --- | --- |
| Zwei Pendelstützen ohne Halterung | beweglich, mit Bauteilen, Richtung und Rat gemeldet |
| Dieselben Stützen mit Halterung oder eingespannten Füßen | gerechnet |
| Träger mit nur einem gelenkigen Auflager | als beweglich gemeldet |
| Modell aus zwei Stützen und Träger | 3 Stäbe, 2 Fußlager, 2 Halterungen, 3,75 kN/m Eigengewicht |
| Träger 30 cm neben der Stützenachse | auf die Achse gezogen, bei den Annahmen genannt |
| Mittelstütze | 5 Stäbe, Träger läuft durch, 22,772 kN wie von Hand mit Stauchung |
| Referenzbüro ohne Halterung der Decke | beweglich, auch in der laufenden Mitrechnung gemeldet |
| Eine Änderung | ein Schritt im Verlauf, zurückgenommen ohne Rest |
| KI-Agent und Fenster | gleicher Auftrag, gleiches Ergebnis |

Der Vergleichswert der Mittelstütze war zuerst zu grob. Der Nachtrag in der Handrechnung erklärt die Berichtigung.

| Lauf am 30. Dezember 2026 | Ergebnis |
| --- | --- |
| Programm und Tests in PLAN und im Kern | übersetzt, ohne Fehler |
| Tests im Kern zu Stabmodell, Überschlag, Umbau und Druckgliedern | 53 bestanden |
| Tests in PLAN zu Stabmodell, Fachaufträgen, Mitrechnung des Tragwerks, Umbau, Einstieg und Verlauf | 75 bestanden, 1 Zeitmessung ist dauerhaft ausgenommen |
| Vollständiger Testlauf | offen, folgt nach der Zusammenführung |
| Drei Prüfbilder, `src/fensterprobe/stabmodellbild.rs` | bei 1440 und 1024 Pixeln aufgenommen und angesehen, zwei Mängel siehe unten |
| Bedienung im echten Fenster | offen |
| Unabhängige fachliche Gegenprobe | **offen** |

## Bekannte Mängel

- In der Tabelle der Lasten steht hinter „Decke“ eine technische Kennung statt des Geschosses.
- Verläufe ohne Wert zeigen „größter Wert 0,0 bei 0,00 m“ statt „überall null“.
- Die Fensterprobe bricht nach dem letzten Bild ab, weil sie diese Bildgruppe noch einmal mit einer zu hohen Nummer aufruft. Die Bilder sind dann schon gespeichert, das Programm selbst ist nicht betroffen.
