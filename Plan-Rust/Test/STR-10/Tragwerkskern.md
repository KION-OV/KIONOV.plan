# STR-10 · Tragwerkskern aus KIONOV.struct in PLAN

Stand 24. Dezember 2026 · Paket STR-10 · Probelauf · nur synthetische Daten

**Nachtrag STR-14:** Der hier beschriebene Auszug `Tragwerkskern` ist entfallen. PLAN rechnet seitdem mit der vollständigen Bibliothek [Tragwerk](../../Tragwerk/Herkunft.md). Tests und Referenzdaten liegen dort. Der Text beschreibt den Stand bei Abschluss von STR-10, nur die Verweise sind angepasst.

**Prüfstand:** Release-Lauf am 24. Dezember 2026: kionov-plan 1883 bestanden, kein Fehler, 70 übersprungen, dazu tragwerkskern 13, struct-gleichungen 3, aufmasskern 56, bildkern 18 und geometriekern 50. Neun Tests in PLAN gehören zu diesem Paket. Der erste Lauf fand einen Fehler: Unter dem Anbau fehlten zwei senkrechte Lager, an der geprüften Wand wich der Weg um rund 0,01 % von STRUCT ab. PLAN hatte nach freien Plattenecken gesucht, die Wände des Anbaus stehen im Rechenmodell aber ohne Platte. Jetzt zählen freie Wandenden. Die Fensterprobe zeigt das Fenster in 1440, 1280, 1024 und 720 Pixel Breite. Praxistest und fachliche Gegenprobe stehen aus.

## Entscheidung

KIONOV wird ein integrales System mit einem Programm und einem Gebäudemodell. Rechenkerne und Freigaben bleiben darin getrennt. Drei Regeln gelten:

1. Der KI-Agent bereitet Eingaben vor. Gerechnet wird mit festen, geprüften Verfahren.
2. Jedes Fach hat einen eigenen Stand und eine eigene Freigabe.
3. Ändert sich das Modell, gelten betroffene Ergebnisse sofort als veraltet.

Dieser Probelauf prüft den ersten Schritt: PLAN ruft den Kern aus STRUCT direkt auf und zeigt die Werte am Bauteil. KIONOV.struct bleibt unverändert nutzbar.

## Vergleich mit KIONOV.struct

Grundlage ist das synthetische Wohnhaus mit Anbau, 116 Objekte in drei Geschossen. STRUCT wurde unverändert aus Commit `278eefb` gebaut und mit seinem eigenen Test `gebaeude::pruefung::referenzhaus` gerechnet. Der Lauf liegt als [STRUCT.json](../../Tragwerk/tests/referenzhaus/STRUCT.json) bei.

| Größe | STRUCT | PLAN |
| --- | --- | --- |
| Knoten / Schalenelemente | 141 / 228 | 141 / 228 |
| Gleichungen | 728 | 728 |
| Lastfälle und Kombinationen (DE) | 12 | 12 |
| Tragende Flächen | 25 | 25 |
| Ständige Lasten | 5604,955 kN | 5604,955 kN |
| Nutzlasten | 538,259 kN | 538,259 kN |

Verglichen werden die Lastfälle G und Q sowie zwei Kombinationen der Tragfähigkeit, `ULS_STR-002` und `ULS_STR-007`.

- **Gleiche Eingabe.** Knotenverschiebungen, Auflagerkräfte und Schnittgrößen stimmen an allen Knoten und Elementen ohne Abweichung überein.
- **Eingabe aus PLAN.** PLAN leitet aus Modell und Annahmen dieselben Teile, Lasten und Lager ab, auch die zwei freien Ecken des Anbaus. Abweichend sind nur Belegtexte und die Grenzwerte der Bettung. Beide gehen nicht in die lineare Rechnung ein.
- **Werte am Bauteil.** Die größte Verschiebung je Bauteil wurde getrennt aus den Knoten von STRUCT bestimmt. Abweichung unter 10⁻⁹ mm.

Das zeigt, dass beide Programme gleich rechnen. Es zeigt nicht, dass die Annahmen zum Gebäude passen.

## Bedienung

Befehlssuche → „Tragwerk · Probelauf“. Die Annahmen sind zu Beginn leer. PLAN gibt keine Werte vor. „Prüfannahmen einsetzen“ lädt die synthetischen Werte des Vergleichs. Gerechnet wird erst, wenn alles ausgefüllt und bestätigt ist, im Hintergrund und mit Abbruch.

Das Ergebnis steht an drei Stellen: in der Liste mit Sprung zum Bauteil, farbig an den Wänden im Grundriss und in den Eigenschaften der Wand. Nach jeder Änderung an Modell oder Annahmen erscheint „Veraltet“, und die Werte verschwinden. Der Lauf bleibt in der Sitzung. Er wird nicht im Projekt gespeichert.

## Zuordnung

Eine [belegte Tragangabe](../STR-01/Tragangaben.md) hat Vorrang. Ohne Beleg entscheidet nur die eingetragene Wanddicke. Das Ergebnis nennt, wie viele Wände davon betroffen sind. Endet eine tragende Wand unten frei, also ohne Platte und ohne Wand darunter, nimmt das Programm dort ein senkrechtes Lager an und weist die Anzahl aus. Das Gebäude ist an zwei Ecken der untersten Platte waagrecht gehalten.

## Grenzen

- Keine Bemessung, kein Nachweis, keine Freigabe. Lineare Rechnung, grobes Netz, Momente in Elementmitte. Eine Netzverfeinerung ist nicht untersucht.
- Dächer, Vordächer und andere freie Baukörper fehlen in der Rechnung mit Last und Steifigkeit. Das Ergebnis nennt sie einzeln. Am Referenzhaus sind es das Satteldach, das Flachdach und die Bodenplatte des Anbaus. Im Vergleichslauf von STRUCT fehlen sie ebenso. Seit STR-11 liest die Bibliothek diese Teile mit. Der Probelauf setzt sie weiter nicht an und nennt sie. Ist ein solches Teil als tragend belegt, lehnt er die Rechnung ab.
- Stützen, Träger, mehrschichtige Decken und Zwischenebenen übernimmt der Kern noch nicht. Mit solchen Bauteilen lehnt PLAN die Rechnung ab.
- Wind, Schnee, Erdbeben und Erddruck fehlen. Alle Geschosse sind gleichzeitig voll belastet.
- Werte am Bauteil stehen bei Wänden. Platten erscheinen nur in der Liste.
- Die Lager unter freien Wandenden sind angenommen. Ob dort eine Stütze oder ein Fundament steht, prüft das Programm nicht.
- Den Vergleich gibt es für ein Gebäude und die deutschen Kombinationen. Eine unabhängige fachliche Gegenprobe steht aus.

## Code und Tests

| Teil | Inhalt |
| --- | --- |
| [Tragwerk](../../Tragwerk/Herkunft.md) | Herkunft, Umfang und Abweichungen der Bibliothek |
| [lauf.rs](../../Tragwerk/src/lauf.rs) | Rechnung und Größtwerte je Bauteil |
| [tragwerkslauf.rs](../../src/tragwerkslauf.rs) | Ablauf und Abgleich der Bauteile |
| [annahmen.rs](../../src/tragwerkslauf/annahmen.rs) | Annahmen und Zuordnung |
| [fenster.rs](../../src/tragwerkslauf/fenster.rs), [ansicht.rs](../../src/tragwerkslauf/ansicht.rs) | Fenster, Eigenschaften, Grundriss |
| [tests.rs](../../src/tragwerkslauf/tests.rs) | Vergleich, Veralten, fehlende Angaben, Bedienung |

## Nächste Schritte

1. Stützen, Träger und Dächer in die Ableitung aufnehmen, dann ein zweites Gebäude vergleichen.
2. Netzverfeinerung und Spannungsausgabe umziehen.
3. Danach die Nachweise aus STRUCT, Fach für Fach, mit eigenem Stand und eigener Freigabe.
