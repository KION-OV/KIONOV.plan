# STR-08 · Gründung aus dem Gebäudelauf bemessen

> Ergänzung vom 1. Januar 2027 · Für die neuen Rechenwege, Eingaben und verbleibenden Grenzen gilt die [Fachprüfung DE und AT](../STR-18/Fachpruefung-DE-AT.md). Der folgende Bericht dokumentiert den bisherigen Stand.

Stand 25. Dezember 2026 · Paket STR-08 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1940 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 430 bestanden, 13 übersprungen. Bewehrung 147 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Ein Test im Hauptprogramm schlug fehl, weil er bei nichttragenden Wänden eine Kontur erwartete. Berichtigt besteht er im nicht optimierten Bau. Der Nachweis der [Horizontalkraft](Horizontalkraft.md) ist darin enthalten. Die Sollwerte unten sind getrennt vom Programm gerechnet. Eine unabhängige Gegenprobe steht aus. Die Vorschläge sind keine fachliche Freigabe.

## Ergebnis

Die Suche liest die Auflagerkräfte aus dem bestätigten Lauf, stellt Fundamente auf und prüft sie mit den vorhandenen Nachweisen. Sie nimmt den ersten Kandidaten, der alle Fälle besteht. Geordnet wird nach Betonvolumen.

| Bauteil | Was die Suche liefert | Nachweis |
| --- | --- | --- |
| Stütze | Einzelfundament mit Seiten, Dicke und Bewehrung | 9 Flachgründung, Fundamentbemessung |
| Tragende Wand | Streifen mit Breite, Dicke und Bewehrung | 9 Flachgründung, Kragstreifen quer zur Wand |
| Bodenplatte | Urteil zur vorhandenen Dicke, Sohldruck, Setzung, Bewehrung | 40 Plattenbettung, Lagenwahl der Flächen |
| Stütze auf Pfahlgruppe | Kleinster eingetragener Pfahltyp, der ausreicht | 28 Pfahlgruppe |
| Stützwand | Urteil zu den vorhandenen Maßen | 32 Stützwand |

Geprüft werden Grundbruch, Gleiten, Kippen, klaffende Fuge, Setzung und Verdrehung, dazu Biegung, Querkraft, Durchstanzen, Verankerung, Stahl- und Betonspannung und Rissbreite.

## Was offen bleibt, wenn Angaben fehlen

Bodenkennwerte kommen nur aus der Gründung im Fachstand. Für neue Fundamente braucht es dort einen Eintrag ohne Lagerknoten als Vorlage. Er enthält Gutachten, Kennwerte, Beiwerte, Sohlenhöhe, Gründungstiefe, Grundwasser und die Situationen GEO, EQU, STR, charakteristisch und quasi-ständig. Fehlt etwas, nennt die Suche die Angabe und rechnet nicht. Enthält der Lauf eine Kombinationsart ohne passende Situation, etwa eine außergewöhnliche, bleibt der Vorschlag offen. Gibt es mehrere Vorlagen, muss die Zuordnung zuerst geklärt werden.

Beton, Stahl, Deckung und Belege kommen aus der Fundamentbewehrung. Ohne sie zeigt die Suche nur die Maße aus dem Baugrund und lässt den Vorschlag offen.

## Suchraster

Diese Werte begrenzen nur die Rechnung. Sie sind keine Normwerte und keine Mindestmaße.

| Größe | Raster | Bereich |
| --- | --- | --- |
| Seiten Einzelfundament | 100 mm, Überstände 1:1, 3:2 und 2:3 | bis 6,00 m |
| Breite Streifen | 50 mm | bis 3,00 m |
| Dicke | 50 mm | ab 200 mm, höchstens bis Gelände und Lager |
| Bewehrung | Ø 8 bis 25 mm, Abstand 100 bis 250 mm | aufsteigend nach Stahlfläche |

Die Grenze Tiefe ≤ 3 × kleinere Seite stammt aus dem vorhandenen Nachweis der Flachgründung.

## Handrechnung

Boden: φ = 30°, c = 0, γ = 18 kN/m³, trocken, Gründungstiefe 1,00 m. Beton 25 kN/m³. γRv = 1,4, Gewichte × 1,35. Alle Werte sind synthetisch.

Tragfähigkeitsbeiwerte nach DIN EN 1997-1, Anhang D:

- Nq = e^(π·tan φ) · tan²(45° + φ/2) = 18,4011
- Nγ = 2 · (Nq − 1) · tan φ = 20,0931
- sq = 1 + (B/L) · sin φ und sγ = 1 − 0,3 · B/L
- Rd/A = (q′ · Nq · sq + 0,5 · γ · B · Nγ · sγ) / 1,4 mit q′ = 18 kPa

### Einzelfundament

Stütze 300 × 300 mm, G = 600 kN, Q = 300 kN. V = 1,35 · 600 + 1,5 · 300 = 1260 kN.

| Größe | 1,70 × 1,70 × 0,20 m | 1,60 × 1,60 × 0,20 m |
| --- | --- | --- |
| Gewicht mit Erde, × 1,35 | 75,69 kN | 67,05 kN |
| Druckkraft an der Sohle | 1335,69 kN | 1327,05 kN |
| Sohldruck | 462,18 kPa | 518,38 kPa |
| Rd/A | 508,59 kPa | 499,55 kPa |
| Ausnutzung | **0,909** | **1,038** |

Damit reicht 1,70 m, 1,60 m nicht. Auch alle 313 Kandidaten mit kleinerem Volumen fallen in der Handrechnung durch. Das prüft der Test einzeln.

Mit Bewehrung (C30/37, 50 mm Deckung) wählt die Suche 1,70 × 1,70 × 0,45 m, unten Ø 12 / 100 und oben Ø 12 / 225. Das sind 1,30 m³ Beton. Die Ausnutzung beträgt 0,95, maßgebend ist die Verankerung der unteren Stäbe. Gerade Stäbe genügen. Ein eigener Überschlag für das Durchstanzen mit Ø 16 ergibt 1,31 bei 350 mm, 1,00 bei 400 mm und 0,79 bei 450 mm. Der Test prüft außerdem, dass 50 mm weniger nicht ausreichen.

### Querkraft im Abstand d und Endhaken

Der übernommene Fundamentnachweis setzte die Querkraft direkt am Stützenrand an und kannte nur gerade Stäbe. Für dasselbe Beispiel ergab das 2,50 × 2,50 × 0,65 m und 4,06 m³. Seit dem 25.12.2026 gibt es dafür zwei Einstellungen am Fundament. Ohne Auswahl rechnet der Nachweis wie bisher, gespeicherte Bestätigungen bleiben gültig.

- **Querkraft im Abstand d:** EC2 6.2.1 (8) bei überwiegend gleichmäßig verteiltem Sohldruck und direkt aufstehender Stütze oder Wand. Am Rand prüft das Programm zusätzlich die Druckstrebe nach Gleichung 6.5 mit ν = 0,6 (1 − fck/250). Zugstahl zählt nur, wenn er auch zum freien Rand um d + lbd über den Schnitt hinausreicht. Die Suche rechnet immer mit dieser Einstellung und nennt sie beim Vorschlag.
- **Winkelhaken 90°:** an beiden Enden der unteren Stäbe, Dorn 4 Ø bis Ø 16 und sonst 7 Ø, gerades Ende 5 Ø. α1 = 0,7 gilt nur bei mehr als 3 Ø Beton quer zur Biegeebene, die Mindestlänge bleibt ohne Abminderung. Geprüft wird der ungünstigste Schnitt zwischen h/2 und Stützenrand. Die Querlage rückt an den Bogen. Die Suche nimmt Haken nur, wenn gerade Stäbe an der Verankerung scheitern.

Kontrolle von Hand am Fundament 2,00 × 2,00 × 0,50 m mit 150 kPa Nettodruck, Auskragung 825 mm und d = 443 mm: 123,75 kN/m am Stützenrand, 57,30 kN/m im Abstand d. Die fachliche Gegenprüfung beider Regeln steht aus.
### Streifenfundament

Wand 4,00 m lang, 240 mm dick, G = 400 kN, Q = 160 kN. V = 1,35 · 400 + 1,5 · 160 = 780 kN.

| Größe | Breite 0,65 m | Breite 0,60 m |
| --- | --- | --- |
| Druckkraft an der Sohle | 848,09 kN | 842,86 kN |
| Sohldruck | 326,19 kPa | 351,19 kPa |
| Rd/A | 335,68 kPa | 328,34 kPa |
| Ausnutzung | **0,972** | **1,070** |

### Bodenplatte, Summe und Lage

- Bodenplatte: 6 + 4 kN/m² auf 10 MN/m³. Quasi-ständig 6 + 0,3 · 4 = 7,2 kN/m² und 0,72 mm Setzung. Bei einer Grenze von 1 mm ist die Ausnutzung 0,72.
- Summe: Zwei Stützen mit zusammen G = 1000 kN und Q = 500 kN ergeben 1,35 · 1000 + 1,5 · 500 = 2100 kN an Lagern und Fundamenten.
- Überschneidung: Zwei Fundamente 1,70 m breit im Abstand 1,50 m überdecken sich um 0,20 · 1,70 = 0,34 m².
- Grundstücksgrenze: Bei x = −0,50 m ragt ein Fundament um 0,35 · 1,70 = 0,595 m² darüber.

## Übergabe an den Bemessungslauf

- Die Eingabe enthält den Eintrag für den Nachweis 9 mit der Kennung `<Bauteil> · Fundament`. Bestätigungen sind leer.
- Neue Fundamente stehen vollständig in den Angaben: Fundamentart, Fundamentlänge, Fundamentbreite, Fundamentdicke, Sohlenmitte X und Y, Sohle Z und Drehwinkel. `im_modell` ist nicht gesetzt, weil der Bemessungslauf damit nur Querschnitte vorhandener Bauteile ändert und andere Namen abweist. Den Auftrag für ein neues Fundament in PLAN bildet STR-18 gesondert, siehe unten.
- Die Zusage, dass die Lagerkräfte ohne Fundamentgewicht gelten, bleibt in der Rechenkopie über die Vorlage belegt. Am angenommenen Eintrag muss sie eine Person bestätigen.
- Pfahlgruppen behalten ihre eigene Kennung. Der Bemessungslauf kann sie deshalb anzeigen, aber nicht übernehmen.
- Die Bewehrung steht als Angabe ohne `im_modell`. In die Fundamentbewehrung schreibt die Suche nichts.
- `lagepruefung` und `bilanz` brauchen alle Vorschläge. STR-18 muss sie nach der Suche einmal aufrufen. Die einzelne Suche vergleicht nur mit bereits eingetragenen Fundamenten und Kopfplatten.

### Neues Fundament als Auftrag an PLAN

STR-18 bildet den Auftrag auf seinem Zweig (`a96a5a0`, dort noch ohne Typprüfung und Tests). PLAN führt ihn noch nicht aus. Die genauen Werte stehen in `eingabe.fundamente[0]`, die Angaben sind für die Anzeige gerundet.

| PLAN (`Footing`) | Aus dem Vorschlag |
| --- | --- |
| `form` | Angabe `Fundamentart` |
| Achse `a`, `b` | Sohlenmitte ∓ `bx`/2 in Richtung `winkel` |
| `width`, `depth` | `by`, `dicke` |
| `drop` | Höhe des Bezugs − (`ort.z` + `dicke`) |
| `base` | Offen. Geschoss oder Platte wählt eine Person in PLAN. |

- Die Zuordnung ist aus dem Code gelesen und nicht ausgeführt.
- **Lage:** Das Tragwerk übernimmt x und y aus PLAN ohne Verschiebung und ohne Spiegelung (`plan/haus.rs`, `plan.rs`). PLAN zählt y nach unten. Der Winkel gilt in denselben Achsen und erscheint im Grundriss deshalb im Uhrzeigersinn.
- **Höhe:** Beide Modelle rechnen ab Projektnull mit derselben Formel (`gebaeude/bezug.rs`, `plan/haus.rs`). Der Bezug „Geschoss“ liegt auf dem Fertigfußboden, der Bezug „Rohplatte“ auf ihrer Unterkante.
- **Wahl des Bezugs:** Wandfüße liegen im Tragwerk auf der Mitte der Bodenplatte, Stützen aus dem Grundriss auf dem Fertigfußboden. Bis dorthin darf ein Fundament in der Suche reichen. Mit der Platte als Bezug kann `drop` dann negativ werden, was PLAN ablehnt. Das Fundament würde sich außerdem mit der Platte überschneiden. Mit dem Geschoss als Bezug ist `drop` in diesen Fällen nie negativ, die Überschneidung mit der Platte bleibt aber zu klären.
- **Lücke:** Liegt die Oberkante des Fundaments unter der Platte, endet die Stütze oder Wand in PLAN darüber. Sie muss dort bis zum Fundament verlängert werden.
- Fundamente aus PLAN kommen im Tragwerk nur als Meldung an, nicht als Bauteil. Ob ein Auftrag ausgeführt ist, lässt sich dort bisher nicht erkennen.
- Ein Auftrag entsteht nur aus einem Vorschlag ohne offene Punkte. Dafür braucht es eine Vorlage der Fundamentbewehrung mit belegter und bestätigter Betondeckung und Lagerkräfte ohne Torsion. Bei Horizontalkraft braucht die Vorlage außerdem belegte Angaben zur Anschlussbewehrung, siehe [Horizontalkraft](Horizontalkraft.md). Ohne sie bleibt der Punkt „Horizontaler Lastabtrag“ offen.
- `lagepruefung` und `bilanz` sind im Lauf noch nicht eingebunden. Beim Zusammenführen gehören sie in `bemessung/lauf.rs::suchen` nach die Schleife über die Bauteile. Vorher prüft der Lauf neue Fundamente nicht untereinander auf Überschneidung.

## Grenzen

- **Waagrechte Lasten:** Der Abtrag von Horizontalkräften wird nur mit belegten Angaben zum Anschluss nachgewiesen. Rechenweg und Grenzen stehen unter [Horizontalkraft](Horizontalkraft.md). Torsion bleibt offen.
- **Streifen:** Gerechnet wird ein starres Rechteck unter der ganzen Wand. Längsbiegung, Wandöffnungen, Wandenden und Wandecken sind gesondert nachzuweisen. Unbewehrte Streifen prüft das Programm nicht.
- **Ecken und Kreuzungen:** Streifen unter angrenzenden Wänden überdecken sich immer. Die Lageprüfung meldet das und sperrt beide, bis ein gemeinsames Fundament festgelegt ist.
- **Bodenplatte und Stützwand:** Eine andere Dicke ändert die Steifigkeit im Gebäude. Reicht die vorhandene nicht aus, fordert die Suche geänderte Maße und einen neuen Lauf. Sie sucht keine neue Dicke.
- **Pfähle:** Anordnung und Kopfplatte bleiben unverändert. Gesucht wird nur unter eingetragenen Pfahltypen. Die Bemessung der Kopfplatte fehlt.
- **Grundstücksgrenze:** Der Lauf enthält keine Grenze. Ohne übergebenes Polygon bleibt sie ungeprüft.
- **Gutachten mit festem Sohlwiderstand:** Der Wert gilt für alle Maße gleich. Ob er für die gewählte Breite und Tiefe zulässig ist, muss das Gutachten belegen.
- **Stahlstützen:** Ohne Maße der Fußplatte bleibt der Vorschlag offen.
- **Österreich:** Die Suche rechnet mit den österreichischen Ausgaben, wenn die Projektwerte eingetragen sind. Ein eigener Testfall fehlt.
- Setzungen entstehen aus dem Bettungsmodul. Die gegenseitige Beeinflussung der Fundamente ist nicht enthalten.

## Code und Tests

| Teil | Inhalt |
| --- | --- |
| [gruendung.rs](../../Tragwerk/src/bemessung/gruendung.rs) | Einstieg und Zuordnung zur Gründungsart |
| [stelle.rs](../../Tragwerk/src/bemessung/gruendung/stelle.rs) | Lager am Fuß von Stütze und Wand |
| [flach.rs](../../Tragwerk/src/bemessung/gruendung/flach.rs) | Kandidaten, Auswahl und Angaben |
| [lage.rs](../../Tragwerk/src/bemessung/gruendung/lage.rs) | Überschneidung, Grundstücksgrenze, Lastsumme |
| [weitere.rs](../../Tragwerk/src/bemessung/gruendung/weitere.rs) | Bodenplatte, Pfähle, Stützwand |
| [tests.rs](../../Tragwerk/src/bemessung/gruendung/tests.rs) | Zwölf Tests zu den Fällen oben |
| [vorschlag.rs](../../Tragwerk/module/bewehrung/src/fundament/vorschlag.rs) | Zugang zur Fundamentbemessung, sechs Tests |
| [lauf.rs](../../Tragwerk/module/bewehrung/src/flaechen/lagenwahl/lauf.rs) | Zugang zur Lagenwahl der Flächen |

Kleine Änderungen an vorhandenen Dateien:

- `fundament.rs` und `fundament/schnitte.rs`: Vorbereitung und Auswahl der Ränder sind jetzt einzeln aufrufbar. Die Formeln sind unverändert.
- `betondeckung.rs`: Lagen einer Verlegung lassen sich in eine Deckungseingabe übernehmen. Das löscht deren Bestätigung.
- `src/gruendung.rs`, `src/pfahlgruppe.rs`: drei Hilfsfunktionen sind für andere Module sichtbar.
- Die Testvorlagen von Pfahlgruppe und Stützwand sind für andere Tests sichtbar.

`Cargo.toml`, `Cargo.lock`, `Roadmap.md` und `LIZENZEN` brauchen keine Änderung.
