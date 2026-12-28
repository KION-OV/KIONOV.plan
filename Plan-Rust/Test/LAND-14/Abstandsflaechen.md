# LAND-14 · Abstandsflächen mit Dach und Untergeschossen

29. Dezember 2026 · nur erfundene Daten · [Handrechnung und Prüfblatt](Handrechnung.md) · [Ansätze](../../src/grundstueck/auflagen/ansatz.rs) · [Haus](../../src/grundstueck/auflagen/haus.rs) · [Wand und Dach](../../src/grundstueck/auflagen/wandkopf.rs) · [Abstandsflächen](../../src/grundstueck/auflagen/feld.rs) · [Prüfung](../../src/grundstueck/auflagen/pruefung.rs) · [Prüfhaus](../../src/grundstueck/auflagen/musterhaus.rs) · [Tests](../../src/grundstueck/auflagen/dachtests.rs)

**Das Regelprofil „muster-ortsregel“ ist frei erfunden.** PLAN liefert keine Rechtswerte. Örtliche Vorgaben folgen mit EUR-08.

**Prüfstand:** Die Sollwerte standen vor der Umsetzung fest. **Anwendung und Tests sind noch nicht übersetzt und nicht gelaufen**, beides folgt im gemeinsamen Lauf der LAND-Pakete. Bis dahin ist keine Zahl aus dem Programm mit der Handrechnung verglichen. Auch die Prüfbilder sind noch nicht erzeugt.

## Bedienung

1. Unter **Standort → Kataster und OSM → Baufenster** die Auflage wählen. Unter dem Wert stehen jetzt die Ansätze, die zu ihr passen.
2. Jeden Ansatz mit Fundstelle, Ausgabe und Regelprofil eintragen. **0 heißt, dass etwas nicht zählt.** Ein leeres Feld heißt, dass die Regel noch nicht geklärt ist.
3. Die Befunde für Untergeschosse stehen in eigenen Zeilen. Teile außerhalb des Baugrundstücks erscheinen rot darunter.
4. Der Lageplan zeigt Dachkante und Untergeschosse gestrichelt, die Abstandsfläche mit Giebellinie und Eckbögen. **Schnitt an der Grenze** zeigt zusätzlich Dachhaut und Keller.
5. Eine Ausnahme gilt entweder für das Haus oder für die Untergeschosse.

Der KI-Agent trägt Ansätze über denselben Fachauftrag **Baufenster und Auflagen** ein. Er nennt nur Ansätze aus dem Auftrag. Ausnahmen kann er weiterhin nur vormerken.

## Ansätze

| Ansatz | Auflage | Bedeutung |
| --- | --- | --- |
| Traufseite | Abstandsfläche | Anteil der Dachhöhe, der zur Wandhöhe zählt |
| Giebelseite | Abstandsfläche | Anteil der Giebelhöhe, entlang der Giebellinie oder über die ganze Breite |
| Dachneigung | Abstandsfläche | größte Neigung, für die beide Anteile gelten |
| Ecken | Abstandsfläche | Radius des Bogens als Anteil der größeren angrenzenden Tiefe |
| Dachüberstand | Grenzabstand, Baugrenze, Wegerecht, Schutzstreifen, Grundflächenzahl | Maß, bis zu dem er außer Betracht bleibt. Darüber zählt er ganz |
| Untergeschosse | dieselben, dazu Geschossflächenzahl | eigener Abstand, eigene Breite oder Anteil der Fläche |

## So wird geprüft

- Dachflächen, Traufe, First, Wände und Geschosse stammen aus dem Gebäudemodell. LAND-14 zeichnet kein eigenes Dach.
- Ohne Ansatz bleibt die Auflage **offen**, wenn das Ergebnis davon abhängt. Steht die Abweichung schon ohne ihn fest, wird sie gemeldet.
- Ein Ansatz gilt nicht mehr, wenn das Regelprofil abgewählt oder geändert ist.
- Balkone, Vordächer und Wintergärten zählen getrennt vom Haus. Für sie gibt es noch keinen Ansatz. Ändern sie das Ergebnis, bleibt die Auflage offen und nennt sie.
- Bei mehreren Häusern im Projekt wird das gezeichnete geprüft. Jede Auflage ohne Abweichung bleibt offen und nennt die übrigen Häuser.
- Steht ein Teil des Hauses außerhalb des Baugrundstücks, sperrt das die Freigabe. Eine Ausnahme von einer Auflage hebt das nicht auf.
- Alle Änderungen laufen über die Fachoperation aus LAND-04 mit einem Rücknahmeschritt. Ältere Projekte bleiben lesbar.

## Was die Tests vergleichen

| Fall | Sollwerte |
| --- | --- |
| Traufseite Süd | 5,10 m Wandhöhe, 4,08 m Tiefe |
| Giebelseite West | 3,12 m am Rand, 4,72 m am First |
| Gebäudeecke | Bogen mit 4,08 m Radius, 13,074 m² |
| Abstandsfläche | 2,268 m² auf fremdem Grund, Abweichung |
| Grenzabstand | Haus 4,00 m, eingehalten. **Keller 1,50 m jenseits der Grenze, Abweichung** |
| Baugrenze, Schutzstreifen | Haus eingehalten, Keller mit 27,00 m² und 1,00 m abweichend |
| Ausnutzung | Grundflächenzahl 0,06798, Geschossflächenzahl 0,07945 |
| Fehlende Ansätze, Walm- und Pultdach, Dachüberstand | nach den Abwandlungen im Prüfblatt |
| Zeltdach, Mansarddach | Zeltdach wie Walmdach. Mansarddach mit 3,92 m Tiefe am Knick und 2,916 m² auf fremdem Grund |
| Tonnen- und Sheddach, Balkon, Loggia, Wintergarten, zweites Haus | offen oder eingehalten nach dem Prüfblatt |
| Ausnahme für den Keller | ohne Beleg wirkungslos und Sperre, mit Beleg bleibt der Teil über der Grenze gesperrt |
| Speichern, Rücknahme, KI-Agent | gleicher Stand nach dem Laden, ein Schritt zurück und vor, Vorschau mit Quelle je Ansatz |

## Gegenüber LAND-04 geändert

- Der Abstand zählt ab der **Außenflucht der Wände**. Bisher lag der Umriss auf den Wandachsen und das Haus stand um eine halbe Wanddicke zu weit von der Grenze.
- Der Dachüberstand zählt nicht mehr ungefragt zu Abstand, Baugrenze und Grundfläche.
- Jenseits der Grenze ist der Abstand negativ, vorher war er null.
- Die Anzeige rechnet neu, sobald sich das Modell ändert. Bisher reagierte sie nur auf Grundstück und Regelwerk.

## Grenzen

- Pult- und Sheddächer mit ungleich hohen Traufen, Krüppelwalme und Tonnendächer bleiben offen und werden benannt.
- Balkone, Vordächer und Wintergärten haben keine eigene Abstandsfläche. Solange sie da sind, bleibt die Auflage dazu offen, wenn keine Abweichung feststeht. Der Schnitt zeigt sie nicht.
- Gauben sind nicht berücksichtigt und halten die Abstandsfläche ebenfalls offen.
- Schornsteine, Lichtschächte, Fundamentüberstände und Dachöffnungen sind nicht berücksichtigt.
- Dächer bis 5° zählen nicht als Dachhöhe. Eine Attika zählt als Wandoberkante.
- Ein Dachgeschoss zählt nur zur Geschossfläche, wenn es als Geschoss gezeichnet ist.
- Ragt ein Untergeschoss neben dem Haus über das Gelände, bleibt die Abstandsfläche offen.
- Die Baulinie wird nur für die Wände über Gelände geprüft. Ein Untergeschoss ohne Haus darüber ist nicht abgedeckt.
- Bögen werden in Schritten von 1° angenähert.
- Das Ergebnis ist eine Vorprüfung und ersetzt keinen Nachweis im Verfahren.

## Offen

Ansätze für Balkone, Vordächer und Wintergärten, eine gemeinsame Prüfung mehrerer Häuser, Übersetzung und Testlauf, die Prüfbilder `Abstandsflaechen-Lageplan` und `Abstandsflaechen-Schnitt`, echte örtliche Vorgaben mit EUR-08 und die Fachabnahme.
