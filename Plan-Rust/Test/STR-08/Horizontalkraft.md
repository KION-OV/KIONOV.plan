# STR-08 · Horizontalkraft am Fuß von Stütze und Wand

> Ergänzung vom 1. Januar 2027 · Für die neuen Rechenwege, Eingaben und verbleibenden Grenzen gilt die [Fachprüfung DE und AT](../STR-18/Fachpruefung-DE-AT.md). Der folgende Bericht dokumentiert den bisherigen Stand.

Stand 25. Dezember 2026 · Paket STR-08 · nur synthetische Daten

**Prüfstand:** Die Typprüfung für `struct-bewehrung` und `tragwerk` samt Tests ist am 25. Dezember 2026 ohne Fehler und Warnungen durchgelaufen, auf dem Stand mit `1470aed` (`feature/str-bemessung`). Die Tests sind danach im Release-Bau des gemeinsamen Stands bestanden (Bewehrung 148, Tragwerk 430, kein Fehler). Die Eingabe ist in vier Fensterbreiten am Bild geprüft, `eingaben_bleiben_in_jeder_breite_im_bild` prüft fünf Breiten im Test. Die Sollwerte sind getrennt vom Programm gerechnet. Eine unabhängige Gegenprobe steht aus. Das Ergebnis ist keine fachliche Freigabe.

## Ergebnis

Bisher blieb jede Fundamentbemessung mit Horizontalkraft oder Torsion offen. Jetzt gibt es dafür einen Nachweis. Er rechnet, sobald im Fundamenteintrag die Angaben zum Anschluss stehen. Ohne diese Angaben bleibt der bisherige offene Punkt unverändert.

| Teil | Nachweis | Offener Punkt entfällt |
| --- | --- | --- |
| Schub in der Fuge zwischen Stütze oder Wand und Fundament | 6.2.5 ohne Adhäsion | ja, mit Beleg zur Rauigkeit |
| N und M in der Fuge | Querschnitt mit Anschlussbewehrung | ja, mit Beleg zur Bewehrung |
| Verankerung der Anschlussbewehrung im Fundament | 8.4 | ja |
| Biegung, Querkraft, Verankerung, Durchstanzen und Rissbreite im Fundament | Zug aus der Reibung in der Sohle | ja, ohne Durchstanzbewehrung |
| Übergreifung in Stütze oder Wand | nur Beleg | bleibt offen, wenn der Beleg fehlt |
| Torsion | keiner | nein |

Der geotechnische Gleitnachweis und die vorhandenen Formeln sind unverändert. Ohne Horizontalkraft und Torsion ändert sich nichts.

## Was es im Projekt schon gab

- **Schubfugen:** `schubfuge.rs` (Träger mit Aufbeton), `plattenanschluss` (Decke an Wand) und `betontraeger` rechnen nach 6.2.5. Sie sind fest an ihre Bauteile gebunden und nicht aufrufbar. Die Beiwerte μ und ν sind von dort übernommen.
- **Übergreifung über der Fuge:** Sie wird in `stuetzenkorb` und `wandanschluss` nachgewiesen. Hier wird sie nicht noch einmal gerechnet, sondern als Beleg verlangt.
- **Schiefe Biegung:** `druckglied/schief.rs` liegt im Tragwerk. Das Bewehrungsmodul kann nicht darauf zugreifen, weil die Abhängigkeit umgekehrt läuft. Der Nachweis hat deshalb eine eigene kurze Querschnittsrechnung. Sie nutzt den Polygonschnitt aus `kontakt.rs`.
- **Schnittgrößen im Fundament:** Das Moment aus H · h steckt bereits in den Sohlenmomenten. Auch das Durchstanzen rechnet mit dem größeren Wert aus Sohle und Fuge.

## Angaben

Der Eintrag heißt „Horizontalkraft am Fuß“ und steht auf der Seite mit der Bewehrung. Nach der Berechnung stehen die Werte auch direkt darunter:

- Oberfläche der Fuge und Beleg zur Rauigkeit
- Betonfestigkeit der Stütze oder Wand
- Durchmesser, Anzahl oder Teilung und Achsabstand der Anschlussbewehrung
- gerades Stabende oder Schenkel mit Biegerolle
- Beleg zu Lage, Querschnitt und Übergreifung
- in Österreich μ, ν und k1 als belegte Projektwerte

Die Angaben gelten für den eigenen Eintrag und für Bauteile, deren Kennung dort genannt ist. Wird der Eintrag als Vorlage für andere Stützen oder Wände verwendet, bleibt der Punkt für diese offen.

## Normwerte und Quellen

EC2 steht für DIN EN 1992-1-1:2011-01 mit A1:2015-03, NA für den deutschen Anhang NA:2013-04 mit A1:2015-12. Die Links zu beiden stehen in `fundament.rs` unter `QUELLEN`.

| Wert | Quelle | Herkunft im Projekt |
| --- | --- | --- |
| μ = 0,5 / 0,6 / 0,7 / 0,9 für sehr glatt, glatt, rau, verzahnt | EC2 6.2.5 (2) | `schubfuge.rs` |
| ν = 0 / 0,2 / 0,5 / 0,7, sehr glatt nur Reibung bis 0,1 fcd | NA zu 6.2.5 | `schubfuge.rs` |
| σn ≤ 0,6 fcd, Obergrenze 0,5 · ν · fcd | EC2 6.2.5 (1) | `schubfuge.rs` |
| Adhäsion c = 0 | sichere Annahme | – |
| αcc = 0,85, γC = 1,5, γS = 1,15 | NA zu 3.1.6 und 2.4.2.4 | `regeln.rs` |
| Spannungsblock 0,8x, εcu3 = 3,5 ‰, 0,9 fcd bei schiefer Druckzone | EC2 3.1.7 (3) | – |
| fbd = 2,25 · η1 · fctd | EC2 8.4.2 (2) | `schnitte.rs` |
| Mindestlängen 0,3 bei Zug, 0,6 bei Druck, 10 Ø | EC2 8.4.4 (1) mit NA | `regeln.rs`, 0,6 aus `wandanschluss` |
| Biegerolle 4 Ø unter 20 mm, sonst 7 Ø | EC2 8.3, Tabelle 8.1 | `wandanschluss` |
| Schenkel höchstens 5 Ø angerechnet | EC2 8.3 (3) | – |
| k1 = 0,12 für Querkraft mit Längskraft | NA zu 6.2.2 (1) | `flaechenstahl/vorgaben.rs` |
| k1 = 0,10 für Durchstanzen mit Längskraft | EC2 und NA zu 6.4.4 (1) | neu |
| Größtkorn ab 16 mm bei verzahnter Fuge | NA zu 6.2.5 (2) | `schubfuge.rs` |
| Überwiegend Biegung ab e/h = 3,5 | NA zu 1.5.2 | neu |

Die mit „neu“ oder Strich gekennzeichneten Werte haben im Projekt noch keinen Beleg. Sie sind als Normwerte genannt, aber in dieser Arbeit nicht am Normtext nachgeschlagen. Vor einer Freigabe sind sie dort zu prüfen.

## Rechenweg

**Fuge.** Die Ausmitten ergeben sich aus den Momenten an der Oberkante des Fundaments. Trägt der Beton die Druckkraft auf der Fläche A = (cx − 2ex) · (cy − 2ey), gilt

VRdi = min(μ · N; 0,5 · ν · fcd · A).

Reicht das nicht, zählt die Anschlussbewehrung als Klemmkraft mit. Trägt der Beton allein nicht, wird der Querschnitt mit Anschlussbewehrung gerechnet. Für Schub zählt dann nur die Druckkraft im Beton, höchstens N, auf der Fläche N/fcd. Die Bewehrung wird dabei nicht doppelt genutzt.

**Verankerung.** Verfügbar ist die Höhe über dem unteren Netz. Ist sie kürzer als nötig, wird die Stahlfläche im gleichen Verhältnis verringert. Das entspricht σsd = fyd · As,erf / As,vorh. Druckstäbe zählen erst ab der Mindestlänge für Druck, Schenkel nur bei Zug.

**Fundament.** Die Reibung greift an der Unterkante an. Jeder Kragarm erhält die volle Horizontalkraft, verteilt wie der Sohldruck. Das liegt auf der sicheren Seite, weil sich die Kraft tatsächlich auf die ganze Sohle verteilt. Die Querrichtung erzeugt Biegung in der Plattenebene. Mit T in kN/m gilt:

- As = (m + T · zs) / (z · fyd) + T / fyd, zs = h − d
- vRd,c wird um k1 · T/h · d kleiner. Mit Querkraft im Abstand d zählt der Zug, der bis dorthin eingetragen ist
- Die Verankerungskraft wächst um den Zug vor dem Schnitt mal (1 + zs/zi). Mit Winkelhaken gilt das in jedem Schnitt zwischen h/2 und Stützenrand, der ungünstigste zählt
- Die Druckstrebe am Rand nach Gleichung 6.5 bleibt unverändert. Sie enthält keinen Anteil aus Längskraft
- Ein Schenkel der Anschlussbewehrung endet vor den Winkelhaken der unteren Lage
- Beim Durchstanzen sinkt der Widerstand um k1 · T/h · 2d/a, obwohl Gleichung 6.50 das nicht verlangt

## Handrechnung

Fundament 2,00 × 2,00 × 0,50 m, C30/37, B500, Deckung 50 mm, unten Ø 14, oben Ø 12. Stütze 350 × 350 mm mit 8 Ø 16, Achsabstand 60 mm, gerade Enden. fcd = 17 MPa, fbd = 3,041 MPa.

### Ausreichender Fall

N = 600 kN, H = 40 kN, kein Moment in der Fuge.

| Größe | Rechnung | Ergebnis |
| --- | --- | --- |
| Druck in der Fuge | 600 / (17 · 122,5) | η = 0,288 |
| Schubfuge, rau | min(0,7 · 600; 0,25 · 17 · 122,5) = min(420; 520,6) | 40 / 420 = **0,095** |
| Verankerung für fyd | 16 · 434,8 / (4 · 3,041) | 571,8 mm |
| Verfügbar | 500 − 50 − 28 | 422 mm, Anteil 0,738 |
| Zug auf Kragarm x | 40 / 2,00 | 20,0 kN/m |
| Zug auf Kragarm y | 6 · 40 · 0,4125 / 2,00² | 24,75 kN/m |
| Moment am Anschnitt +x | 150 · 0,3403 + 15 · 0,2467 | 54,75 kNm/m |
| As aus Biegung und Zug | 292,6 + 46,0 | 338,6 mm²/m |
| Mindestbewehrung | Rissmoment | 567,0 mm²/m, maßgebend |
| Fs am Stabende | 77,02 + 20 · 0,3107 · 1,143 | 84,12 kN/m |

Bei N = 1800 kN und H = 150 kN wird der Zug maßgebend: m = 167,02 kNm/m, T = 75 kN/m, As = 1085,9 mm²/m.

### Abstand d und Winkelhaken

| Fall | Rechnung | Ergebnis |
| --- | --- | --- |
| N = 600, H = 40 kN, Querkraft bei xd = 382 mm | 150 · 0,382 + 15 · 0,3090 | 61,94 kN/m |
| Zug bis xd | 20 · 0,4720 | 9,44 kN/m |
| Abzug bei vRd,c | 0,12 · 9,44 / 500 · 444 | 1,01 kN/m |
| N = 1200, H = 100 kN, Fs am Stützenrand | 314,26 + 50 · 1,143 | 371,40 kN/m |

Im letzten Fall wäre ohne Zug der Schnitt bei h/2 maßgebend, mit Zug ist es der Stützenrand.

### Knapp nicht ausreichend

Glatte Fuge, N = 600 kN: VRdi = min(0,6 · 600; 0,1 · 17 · 122,5) = 208,25 kN.

| H | η | Urteil |
| --- | --- | --- |
| 208 kN | 0,9988 | reicht |
| 209 kN | 1,0036 | reicht nicht |

### Moment in der Fuge

8 Ø 20, N = 600 kN. Der einachsige Fall ist geschlossen gelöst, der zweiachsige über 2000 Streifen summiert.

| Fall | Verankerung | MRd | η |
| --- | --- | --- | --- |
| M = 150 kNm, h = 500 mm | 422 von 714,8 mm, Druckstäbe ohne Ansatz | 115,59 kNm | **1,298** |
| M = 150 kNm, h = 900 mm | voll | 172,41 kNm | **0,870** |
| Mx = 60, My = 90 kNm | voll | 137,87 kNm | 0,785 |

Im ersten Fall meldet das Programm die zu kurze Verankerung. Die Suche nimmt dann ein dickeres Fundament.

## Wirkung auf Vorschläge

- Die Suche rechnet mit Querkraft im Abstand d. Scheitern gerade untere Stäbe an der Verankerung, auch wegen des Zugs aus der Horizontalkraft, prüft sie Winkelhaken.
- Reicht nur die Verankerung der Anschlussbewehrung nicht, wird der Kandidat verworfen und ein dickerer geprüft. Winkelhaken an den unteren Stäben löst das nicht aus.
- Reicht die Schubfuge oder der Stahl in der Fuge nicht, hilft kein größeres Fundament. Der Vorschlag nennt dann den ungünstigsten Fall als offenen Punkt.
- Ein Auftrag aus STR-18 entsteht weiterhin nur ohne offene Punkte. Die Sperre ist unverändert. Dafür fehlt noch die belegte und bestätigte Betondeckung in der Vorlage. Sie gehört nicht zu dieser Aufgabe.
- Räumliche Rahmen haben oft eine kleine Torsion am Stützenfuß. Ab 0,000001 kNm bleibt der Punkt offen.

## Grenzen

- **Torsion:** kein Nachweis, auch nicht zusammen mit der Schubfuge.
- **Überwiegend Biegung:** Ab e/h = 3,5 verlangt der NA zu 6.2.5 einen anderen Querkraftnachweis an der Fuge. Der Punkt bleibt offen.
- **Übergreifung in Stütze oder Wand:** Das Programm vertraut dem eingetragenen Beleg. Es gleicht ihn nicht mit dem Stützenkorb oder der Wandbewehrung ab.
- **Stütze und Wand selbst:** Querkraft und Mindestbewehrung gehören zu deren Bemessung.
- **Anschlussbewehrung:** Sie erscheint weder in der Stahlliste des Fundaments noch im Auftrag.
- **Durchstanzbewehrung:** Zusammen mit Horizontalkraft bleibt der Punkt offen.
- **Zug und Abheben:** Dafür bricht die vorhandene Bemessung wie bisher ab.
- **Rissbreite:** Der Zug geht über die Stahlspannung ein. Die etwas kleinere Druckzone bleibt unberücksichtigt.
- **Obere Lagen:** Der Zug liegt an der Unterkante. Oben wird kein Zuschlag angesetzt.
- **Streifen unter Wänden:** Die Bewehrung zählt gleichmäßig verteilt über die Wandlänge. Randstäbe an den Wandenden sind nicht enthalten.
- **Ermüdung, Erdbeben und außergewöhnliche Lasten** sind nicht enthalten.
- **Österreich:** Der Weg ist vorhanden. Getestet werden nur die Angaben, nicht die ganze Rechnung.

## Code und Tests

| Teil | Inhalt |
| --- | --- |
| [anschluss.rs](../../Tragwerk/module/bewehrung/src/fundament/anschluss.rs) | Nachweis |
| [anschluss/tests.rs](../../Tragwerk/module/bewehrung/src/fundament/anschluss/tests.rs) | Vierzehn Tests zu den Fällen oben |
| [fundament.rs](../../Tragwerk/module/bewehrung/src/fundament.rs) | Neues Eingabefeld `anschluss` und Aufruf |
| [vorschlag.rs](../../Tragwerk/module/bewehrung/src/fundament/vorschlag.rs) | Ausnutzung und offene Punkte im Vorschlag, drei neue Tests |
| [sicht.rs](../../Tragwerk/module/bewehrung/src/fundament/sicht.rs), [ausgabe.rs](../../Tragwerk/module/bewehrung/src/fundament/ausgabe.rs) | Eingabe, Anzeige und Bericht |

Das neue Feld fehlt in älteren Dateien. Sie bleiben lesbar, und ihre Prüfsummen ändern sich nicht. Ältere Programmstände können Dateien mit ausgefülltem Feld nicht lesen.

`Cargo.toml`, `Cargo.lock`, `Roadmap.md` und `LIZENZEN` sind unverändert und müssen dafür nicht geändert werden.

## Noch zu tun

1. Tests in der Sammelprüfung der Koordination, Befehle siehe unten.
2. Oberfläche und HTML-Bericht ansehen. Beides ist noch nicht geöffnet worden.
3. Normwerte ohne Herkunft im Projekt am Normtext prüfen.

Befehle für die Sammelprüfung, im Ordner `Plan-Rust/Tragwerk`:

```powershell
cargo check -p struct-bewehrung -p tragwerk --tests
cargo test -p struct-bewehrung fundament::
cargo test -p tragwerk bemessung::gruendung
```

`-p tragwerk` allein prüft die Tests in `struct-bewehrung` nicht. Der Filter `fundament::` erfasst die 17 neuen Tests und die vorhandenen Tests der Fundamentbemessung.
