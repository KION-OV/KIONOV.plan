# LIVE-06 · Schnee und Wind am Standort im Überschlag

Stand 29. Dezember 2026. Programm und Tests sind übersetzt, die Tests sind noch nicht gelaufen. Prüfbilder, Zeitmessung und fachliche Abnahme stehen aus.

## Was neu ist

Bisher galt ohne Eintrag überall 0,85 kN/m² Schnee am Boden, und Wind fehlte ganz. Jetzt rechnet der Überschlag mit dem Ort des Projekts. Auf 1200 m Höhe in Südtirol sind es 5,17 kN/m².

- **Schnee** folgt aus Land, Schneezone und Meereshöhe.
- **Wind** drückt auf die Sparren und kann sie anheben. Beides wird für einfache Sattel- und Pultdächer gerechnet.
- **Die Leiste** nennt beim Tragwerk „Schnee belegt“ oder „Schnee angenommen“. In den Einzelheiten steht die Herkunft mit Norm.

Die Zonen wählt man in den Einzelheiten zum Tragwerk unter „Schnee und Wind festlegen …“. Der KI-Agent nutzt dafür den Fachauftrag „Schnee und Wind am Standort“ und damit dieselbe Operation. Jede Änderung ist ein Rücknahmeschritt.

## Welcher Wert gilt

1. Ein belegter Wert aus dem Tragwerksstand.
2. Eine gewählte Zone oder ein eigener Wert mit Quelle. In Italien auch die Zone aus der Provinz, weil das Gesetz sie je Provinz nennt.
3. Die Startannahme: Zone 2 in Deutschland, in Italien die ungünstigste Zone. Ohne Meereshöhe bleibt es bei 0,85 kN/m², in Italien gilt der Wert für 285 m.

Eine Zone folgt nie aus Koordinaten. Solange sie fehlt, bleibt der Wert angenommen, und die flache Dachdecke rechnet weiter ohne Schnee. Das steht dann unter „Das fehlt noch“.

Die Provinz steht in den Regelprofilen im Feld Region. Sie wird nur bei eindeutigem Namen verwendet.

**Meereshöhe:** Sie kommt aus der Vermessung, sonst aus der Höhe von Projekt-Null im Gelände. Weichen beide um mehr als 1 m ab, gilt die größere Höhe, und der Widerspruch erscheint. Null zählt als nicht eingetragen.

**Umzug des Grundstücks:** Mit der Wahl speichert PLAN die Lage. Liegt das Grundstück später mehr als 1 km entfernt, gilt die Wahl als angenommen, bis sie jemand bestätigt. Dasselbe gilt, wenn im Projekt ein anderes Land steht.

## Was der Rechenkern kennt

| Land | Schnee | Wind |
| --- | --- | --- |
| Deutschland | Zonen 1, 1a, 2, 2a und 3 bis 1500 m, schon vorhanden | Zonen 1 bis 4 nach Tabelle NA.B.3, neu. Über 800 m mit Zuschlag, über 1100 m eigener Wert |
| Italien und Südtirol | Zonen I Alpin, I Mediterran, II und III bis 1500 m, neu | Zone 1, mehr als 30 km vom Meer, neu. Übrige Zonen nur mit eigenem Wert |
| Österreich, Schweiz und andere | nur eigener Wert mit Quelle | nur eigener Wert mit Quelle |

Winddruckprofil, Dachbereiche und Beiwerte für große Flächen waren im Lastkern vorhanden und werden wiederverwendet. Neu sind die Beiwerte für kleine Flächen, weil ein Sparren nur einen schmalen Streifen trägt.

## Quellen

- DIN EN 1991-1-3/NA:2019-04 für Schnee in Deutschland, wie im vorhandenen Lastkern.
- DIN EN 1991-1-4:2010-12, Tabellen 7.1, 7.3 und 7.4, Bild 7.2, Abschnitte 7.2.1 und 7.2.9.
- DIN EN 1991-1-4/NA:2010-12, Tabelle NA.B.3 und Abschnitt NA.A.2.
- Italien: D.M. 17. Januar 2018 (NTC 2018), § 3.3 für Wind, § 3.4 für Schnee, Tabellen 2.5.I und 2.6.I.
- Südtirol: Dekret des Landeshauptmanns vom 18. Oktober 2002, Gazzetta Ufficiale 004R0415. Es nennt eine Mindestlast bis 1500 m. Der Wert aus der NTC 2018 liegt immer darüber und deckt sie ab.

## So wirkt der Wind

- **Druck:** Zu Schnee allein kommen Schnee + 0,6 · Wind und Wind + ψ0 · Schnee. Der größte Wert gilt. Von innen wirken zusätzlich 0,3.
- **Abheben:** 1,5 · Sog gegen 0,9 · Dachgewicht in allen vier Windrichtungen, von innen 0,2. Unter dem Dachüberstand drückt der Wind wie auf die Wand. Das Ergebnis ist eine Kraft je Auflager mit dem Rat, die Sparren zu befestigen.
- **Über 1000 m Meereshöhe** bleibt Schnee länger liegen. Das Holz trägt dann weniger, und ein Fünftel des Schnees zählt bei der Durchbiegung als dauernd.

## Abnahmefälle

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem ersten Programmlauf fest.

| Fall | Sollwert | Test | Ergebnis |
| --- | --- | --- | --- |
| Schnee am Boden, neun Orte | 0,890 bis 5,167 kN/m² | `schnee_am_boden_gegen_handrechnung` | übersetzt, noch nicht gelaufen |
| Winddruck | 0,65 und 0,745 kN/m² | `winddruck_gegen_tabellen_und_handrechnung` | übersetzt, noch nicht gelaufen |
| Dach 30° an zwei Orten, nur Schnee | Durchbiegung 0,887 und 2,228 | `gleiches_dach_an_zwei_orten` | übersetzt, noch nicht gelaufen |
| Dasselbe Dach mit Wind | Durchbiegung 0,996 und 2,404, Abheben 1,77 und 2,27 kN | `wind_drueckt_und_hebt_wie_von_hand` | übersetzt, noch nicht gelaufen |
| Referenzumbau an zwei Orten | Durchbiegung 2,56 und 3,57 | `gleiches_dach_an_zwei_orten_gegen_handrechnung` | übersetzt, noch nicht gelaufen |
| Grundstück versetzen | neuer Wert in weniger als 2 s, Wahl nur noch angenommen | `versetztes_grundstueck_aendert_die_anzeige` | übersetzt, noch nicht gelaufen |
| Vorrang, Provinz, Widersprüche | wie oben beschrieben | übrige Tests in `tests/standortlasten.rs` | übersetzt, noch nicht gelaufen |

Tests: `Tragwerk/src/ueberschlag/tests/standort_test.rs`, `Tragwerk/src/gebaeudelasten/wind/dach.rs` und `src/mitrechnung/tragwerk/tests/standortlasten.rs`.

## Dateiformat

Neu ist das Feld `standortlasten`. Ohne Wahl steht es nicht in der Datei. Ältere Projekte öffnen sich unverändert. Die Wahl gilt für alle Häuser des Projekts. Eine Datei mit dieser Wahl öffnen ältere Programmversionen nicht, weil sie das Feld nicht kennen.

## Grenzen

- **Wind** wirkt nur auf die Sparren. Wände, Pfetten, flache Dächer, Aussteifung und die Weitergabe an tiefere Bauteile fehlen. Walmdächer, ungleich geneigte Dächer und Satteldächer außerhalb von 15° bis 45° bleiben ohne Wind.
- **Gelände:** Die Dachhöhe zählt ab Projekt-Null. An einem Hang oder auf einer Kuppe kann der Wind stärker sein. Ein Zuschlag für Hügel fehlt.
- **Schnee:** Anwehungen, Schneefang, Überhang an der Traufe und die norddeutsche Tiefebene als außergewöhnlicher Fall fehlen.
- **Italien:** Bemessen wird nach deutschen Regeln. Für Vollholz gilt dort ein Sicherheitsbeiwert von 1,50 statt 1,30. Die Auslastung läge bis etwa 15 % höher. Die Oberfläche nennt das.
- **Normstand Wind:** Verwendet ist die Tabelle aus dem deutschen Anhang von 2010. Ob eine neuere Ausgabe andere Werte nennt, ist zu prüfen.
- Der Dialog erklärt die Zonen, zeigt aber keine Karte.

## Offener Prüfstand

1. Alle Tests im gemeinsamen Lauf ausführen und die Spalte Ergebnis füllen. Dazu gehört `cargo test -p tragwerk`.
2. Die Zeit beim Versetzen im Release-Bau messen. Nur dort prüft der Test die Grenze von 2 Sekunden.
3. Zwei Prüfbilder aufnehmen: `Kennzahlen-Standort` und `Kennzahlen-Standort-Dialog`.
4. Lasten und Texte fachlich abnehmen.
