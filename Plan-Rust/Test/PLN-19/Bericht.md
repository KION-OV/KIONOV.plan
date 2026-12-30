# PLN-19 · Installationspläne 1:50

**Stand 29. Dezember 2026:** Umgesetzt auf der gemeinsamen Basis von PLN-18. Die Tests sind im gemeinsamen Lauf des Blocks bestanden. Die Blätter der Referenzgebäude sind als PDF ausgegeben und durchgesehen, die Prüfbilder der Fenster noch nicht aufgenommen. Eine Beurteilung durch Bauleitung oder Polier steht aus.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem ersten Programmlauf fest.

## Was neu ist

Je Geschoss gibt es vier Blätter im Maßstab 1:50, jeweils nur, wenn das Gewerk dort etwas hat.

| Blatt | Inhalt |
|---|---|
| Elektroinstallation | Verteiler, Dosen, Schalter, Leuchten, feste Anschlüsse, Leitungswege, Schaltverbindungen, Stromkreis und Höhe am Zeichen, Liste der Stromkreise mit Leitungstyp und Querschnitt |
| Sanitärinstallation | Umrisse der Sanitärobjekte, Trinkwasser und Schmutzwasser mit Nennweite, Dämmdicke, Fließrichtung, Gefälle, Sohlhöhen, Strangkennzeichen, Entnahmestellen und Entwässerungsgegenstände |
| Heizungsinstallation | Verteiler, Vorlauf und Rücklauf mit Außenmaß und Höhe, Anschlüsse der Heizflächen, Kühlung in eigenen Linien |
| Lüftungsinstallation | Kanäle in wahrer Breite mit Maß, Luftmenge und Unterkante, Auslässe mit Luftmenge, Geräte und Stränge |

Der Grundriss liegt grau darunter, die Rohbaukanten sind als feine Linie nachgezogen. Jedes Medium hat eine eigene Strichart oder ein Kurzzeichen und ist deshalb auch ohne Farbe lesbar. Neben dem Plan stehen Stückliste und Stromkreise. Die Legende zeichnet der gemeinsame Blattaufbau (PLN-18) in der rechten Spalte. Sie nennt nur, was auf dem Blatt vorkommt.

**Einmessung.** Jeder Punkt hat ein Maß ab der Rohbaukante, also ab der tragenden Schicht ohne Putz. An einer Wand genügt eine Kette je Wandseite. Freie Punkte wie Leuchten, Bögen und Auslässe haben zwei Maße. Punkte in der Wand tragen zusätzlich ihre Tiefe hinter der Rohkante. Lässt sich ein Punkt nicht einmessen, steht er mit Grund unter der Zeichnung. Alle Ketten und alle Punkte, die ein Maß brauchen, gehen an die Prüfung vor der Ausgabe.

**Dämmdicke.** Das Strangschema kennt je Strecke jetzt auch die Dämmdicke in Millimetern, mit Quelle. 0 heißt ohne Dämmung. Hand und KI-Agent nutzen denselben Vorgang mit einem Rücknahmeschritt. Ältere Projekte öffnen sich unverändert.

## Woher die Angaben kommen

| Angabe | Quelle im Programm |
|---|---|
| Lage, Höhe, Verlauf, Außenmaß | Leitungsnetz |
| Leuchten und Auslässe ohne Netzpunkt | Grundriss und Technikplanung |
| Stromkreis, Verteiler, Leitungstyp, Querschnitt | Elektroverteilung (ELT-02, ELT-03, ELT-05) |
| Nennweite, Kennzeichen, Medium, Dämmdicke | Strangschema (SAN-06) |
| Innendurchmesser für die Sohle | Schmutzwasser (SAN-04, SAN-05) |
| runder Kanal | Kanäle und Formteile (LUE-04) |

Gespeichert wird auf dem Blatt nichts davon. Es folgt dem Modell oder dem festgehaltenen Modellstand wie jedes andere Blatt.

## Bedienung

Die Blätter stehen im Planbuch in der Auswahl der Zeichnungen, Kürzel E, SA, H und RL. Im bisherigen Plansatz sind sie nicht enthalten, damit bestehende Projekte gleich bleiben.

## Was als offen erscheint

Fehlende Angaben stehen am Zeichen („E-?“, „DN offen“, „Luftmenge offen“, „h offen“) und gesammelt unter der Zeichnung. Das betrifft unter anderem:

- Verbraucher ohne Stromkreis, Leuchten ohne Schalter, Schalter ohne Leuchte
- Leitungen ohne Nennweite, Dämmdicke oder Innendurchmesser
- Abwasserleitungen ohne Gefälle oder mit Gefälle zur falschen Seite
- Auslässe ohne Luftmenge
- Wände ohne Aufbau und Geschosse ohne Fußbodenaufbau

## Grenzen

- **Heizung:** Das Modell kennt weder Nennweite noch Dämmung der Heizungsleitungen. Das Blatt nennt das gezeichnete Außenmaß und führt beides als offen.
- **Heizflächen:** HEI-02 führt Heizflächen je Raum mit Art, Name, Kreis und Leistungswerten, aber ohne Lage und Maße. Gezeichnet sind deshalb nur ihre Anschlüsse. Sobald Lage und Maße vorliegen, gehören sie als eigenes Element in `installation/daten.rs`, Funktion `heizung`.
- **Fußbodenheizung:** Kreise, Rohrverlauf, Verlegeabstand und Längen kommen aus HEI-03 und stehen auf dem Blatt der Heizung.
- **Elektro:** Leitungstyp und Querschnitt gelten je Stromkreis, nicht je Strecke. Mehrfachrahmen und die Bauart von Dosen und Schaltern fehlen im Modell. Aus- und Wechselschaltung sind nicht unterschieden.
- **Dämmung der Kanäle** fehlt im Modell und wird nicht genannt.
- **Gebogene Wände:** Punkte daran werden nicht eingemessen und als offen gemeldet.
- **Außerhalb des Gebäudes** liegende Punkte werden gezeichnet, aber nicht eingemessen. Dafür gibt es den Absteckplan.
- **Durchbrüche** stehen im Aussparungsplan (PLN-15) und im Ausführungsgrundriss (PLN-13).
- **Dichte Bäder:** Liegen viele Leitungen eng beieinander, rücken Texte in den Nachbarraum oder über eine Wand. Sie stehen dort auf weißem Grund.
- **Stückliste:** `Blattangaben` hat dafür kein Feld. Sie steht deshalb als Tabelle in der Zeichnung.
- **Türen, Fenster und Wände** sind hier nicht bemaßt, das leistet der Ausführungsgrundriss. Die Prüfung vor der Ausgabe verlangt auf diesen Blättern nur die Maße der Installationspunkte. Dafür braucht es den endgültigen Stand von PLN-18, die übernommene Basis enthält diese Prüfung noch nicht.
- **Sprache:** Titel der Blätter gibt es in vier Sprachen, die Angaben auf dem Blatt nur auf Deutsch.

## Abnahme und offener Prüfstand

| Punkt | Test | Stand |
|---|---|---|
| Raum mit Elektro nach Handrechnung | `raum_mit_elektro` | bestanden |
| Bad mit Gefälleleitung nach Handrechnung | `bad_mit_gefaelleleitung` | bestanden |
| Kanalzug nach Handrechnung | `kanalzug` | bestanden |
| Jeder Punkt eingemessen, Anzahl wie im Modell, Kettensummen | `jeder_punkt_ist_eingemessen` | bestanden |
| Änderungen im Modell, fehlende Angaben | `angaben_folgen_dem_modell` | bestanden |
| Legende, Schwarzweiß, Schriftgrößen | `legende_nennt_nur_was_vorkommt`, `blatt_bleibt_schwarzweiss_lesbar` | bestanden |
| Beschriftung an Leitungen und Verteilern lesbar | `…_ist_lesbar` in [`beschriftungstest.rs`](../../src/planbuch/beschriftungstest.rs) | bestanden |
| Auswahl und Ableitung im Planbuch | `blattarten_im_planbuch` | bestanden |
| Dämmdicke von Hand und durch den Agenten | `daemmdicke_einer_strecke` | bestanden |
| Prüfbilder | `Installation-Elektro`, `Installation-Sanitaer`, `Installation-Heizung`, `Installation-Lueftung` | vorbereitet, nicht aufgenommen |

Bei einer Abweichung zuerst das Programm prüfen, nicht den Sollwert ändern.

An den Prüfbildern ist besonders zu prüfen: Lesbarkeit im Bad, wo Trinkwasser, Schmutzwasser und fünf Maßketten auf 3,8 × 3,2 m liegen, und die Lage der Schilder an den Wandketten.
