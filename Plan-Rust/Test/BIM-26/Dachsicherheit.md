# BIM-26 · Absturzsicherung und Schneefang

Stand 27. Dezember 2026

Das Programm prüft nur die Geometrie. Das Ergebnis ist kein Nachweis der Absturzsicherung und keine Bemessung. Dieser Satz steht auch im Arbeitsbereich, in der Mengentabelle und in jeder Vorschau des KI-Agenten.

## Plan

### Umfang

- Anschlagpunkte, Seilsysteme, Geländer, Wartungswege und Schneefänge auf einem Dach des Dachmodells ([BIM-13](../BIM-13/Dach.md)).
- Randabstand der Anschlagpunkte, erreichbare Bereiche aus der Seillänge, nicht abgedeckte Dachränder und unterbrochene Wege.
- Vorschläge für Anschlagpunkte und Schneefang aus der Dachgeometrie, mit Vorschau vor der Übernahme.
- Dachaufsicht, 3D, Gebäudeschnitt und Mengen zeigen denselben Stand.
- Eine Lesefunktion liefert je Dach die Flächen, die Wartungswege und Anschlagpunkte belegen.

### Datenmodell

| Angabe | Inhalt | Quelle |
|---|---|---|
| Grenzwerte je Dach | Randabstand, Seillänge, Mindesthöhe der Umwehrung, Freiraum um Anschlagpunkte | Pflicht je Wert, mit Stand. Ohne Angabe bleibt der Wert offen. |
| Anschlagpunkt | Lage im Grundriss und Dachfläche | Entwurfsangabe |
| Seilsystem | Reihenfolge der Anschlagpunkte | Entwurfsangabe |
| Geländer | Höhe und Abschnitte am Dachrand | Entwurfsangabe |
| Wartungsweg | Breite und Wegpunkte | Entwurfsangabe |
| Schneefang | Anfang und Ende | Entwurfsangabe |

Vorgabewerte gibt es nicht. Maßgebend ist die Lage im Grundriss. Bekommt eine Dachfläche eine andere Nummer, ordnet das Programm die Bauteile der Fläche an derselben Stelle zu. Jede Dachänderung nennt neue Mängel in ihrer Meldung. Projekte ohne diese Angaben bleiben in der Datei unverändert.

### Abnahme

1. Randabstand, Reichweite, offene Ränder und Teilung am Satteldach und am Flachdach mit Attika von Hand gerechnet.
2. Ein zweiter Rechenweg prüft die vorgeschlagenen Punkte mit dichten Prüfstellen am Dachrand.
3. Gaube, Solarmodule und Dachrand unterbrechen einen Wartungsweg mit Ort, Länge und Grund.
4. Eine geänderte Dachfläche, eine neue Gaube und ein gelöschtes Dach führen die Bauteile nach.
5. Handbedienung und Fachauftrag liefern dasselbe Ergebnis. Jede Änderung ist mit Strg+Z rücknehmbar.
6. Bedienung mit echten Eingabeereignissen in vier Fenstergrößen.
7. Prüfbilder aus dem echten Fenster, selbst angesehen.

## Umsetzung

Der Code liegt in [`src/dachsicherheit.rs`](../../src/dachsicherheit.rs) mit [Dachhaut und Rändern](../../src/dachsicherheit/flaeche.rs), [Kontrolle](../../src/dachsicherheit/kontrolle.rs), [Vorschlägen](../../src/dachsicherheit/vorschlag.rs), [Fachoperation](../../src/dachsicherheit/vorgang.rs), [3D und Schnitt](../../src/dachsicherheit/koerper.rs), [Aufsicht, Mengen und belegten Flächen](../../src/dachsicherheit/ansicht.rs), [Arbeitsbereich](../../src/dachsicherheit/fenster.rs) und [Fachauftrag](../../src/dachsicherheit/fachauftrag.rs).

- **Einstieg.** Befehl „Dachsicherheit“ in der Suche, Zeile „Dachsicherheit …“ im Projektbrowser und Rechtsklick auf das Dach. Der Rechtsklick wählt die getroffene Dachfläche oder das Bauteil.
- **Reichweite.** Der Weg läuft im Grundriss gerade und folgt der Dachhaut in wahrer Länge, auch über First und Kehle. An Gauben, Höhenversätzen und am Dachrand endet er. Die Reichweite fällt damit eher zu klein als zu groß aus.
- **Dachrand.** Abgedeckt ist ein Abschnitt, den ein Anschlagpunkt oder ein Seil erreicht, an dem ein Geländer steht oder über dem die Attika die belegte Mindesthöhe erreicht. Ohne Seillänge gibt es bei Anschlagpunkten kein Urteil. Der Ortgang zählt je Dachseite mit seiner Neigung, der Knick am First bleibt erhalten.
- **Anschlagpunkte vorschlagen.** Die Punkte liegen im geforderten Randabstand r. Mit der Seillänge L beträgt ihr Abstand untereinander höchstens 2 · √(L² − r²). Belegte Stellen lässt der Vorschlag aus und nennt ihre Zahl. Ist das Seil kürzer als √2 · r, erreicht kein zulässiger Punkt eine Dachecke. Die offenen Stücke stehen dann als Mangel in der Vorschau.
- **Schneefang vorschlagen.** Er liegt parallel zur Traufe im eingegebenen Abstand und setzt an Gauben und Solarmodulen aus.
- **Tür unter der Traufe.** Fehlt über einer Tür in der Außenwand ein Schneefang, erscheint ein Hinweis. Er zählt nicht als Mangel.
- **Belegte Flächen.** [`belegte_flaechen`](../../src/dachsicherheit/ansicht.rs) nennt Wartungswege als Vieleck und Anschlagpunkte mit ihrem Freiraum. Ohne belegten Freiraum bleibt nur die Lage des Punkts.
- **KI-Agent.** Der Fachauftrag „Absturzsicherung und Schneefang“ nutzt dieselbe Fachoperation. Fehlende Werte und Quellen benennt er. Vorhandene Quellen verlassen den Rechner nicht.

## Handrechnung

Alle Grenzwerte sind frei gewählte Prüfwerte.

Flachdach 12 × 8 m mit 2 % Gefälle und Attika, innen 11,28 × 7,28 m. Randabstand 2 m, Seil 3 m.

| Fall | Sollwert |
|---|---|
| Umlaufender Dachrand | 2 · 11,28 + 2 · 7,28 · 1,0002 = 37,12 m |
| Einzelner Punkt 2 m vor dem Rand | erreicht 2 · √(9 − 4,0016) = 4,47 m Rand, offen 32,65 m |
| Größte Teilung | 2 · √5 = 4,47 m |
| Vorschlag | 6 Punkte, längs alle 3,64 m, quer 3,28 m, kein Rand offen |
| Vorschlag mit Randabstand 2,5 m | je Ecke zweimal 2,5 − √(9 − 6,25) = 0,84 m offen, zusammen 6,73 m |
| Seil zwischen zwei Punkten im Abstand 7,28 m | lange Kante ganz erreicht, ohne Seil 2,81 m offen |
| Attika 0,25 m, Mindesthöhe 0,30 m | zählt an der tiefen Kante ganz, an den Seiten auf 4,78 m |

Satteldach 10 × 8 m, Neigung 3 : 4, Überstand 0,5 m. Eine Dachfläche misst 11 × 5,625 m. Randabstand 2 m, Seil 4 m.

| Fall | Sollwert |
|---|---|
| Umlaufender Dachrand | 2 · 11 + 4 · 5,625 = 44,50 m |
| Randabstand 0,5 m neben dem First, waagrecht 1,5 m zum Ortgang | 1,50 m |
| Reichweite über den First, Punkt 1 m daneben | 1,25 m bis zum First, dahinter 2,75 m = 2,20 m im Grundriss |
| Vorschlag für eine Dachfläche | 5 Punkte, davon 3 an der Traufe und je einer am Ortgang 4,42 m über der Traufe |
| Offener Rand danach | 11 + 2 · 3,37 = 17,74 m |
| Vorschlag für beide Flächen | 10 Punkte, kein Rand offen |
| Weg quer durch eine 2 m breite Gaube | 1 Unterbrechung, 2,00 m |
| Weg über den First, 4 m im Grundriss | 5,00 m |
| Schneefang 0,5 m über der Traufe, 0,2 m Seitenabstand | 10,60 m |
| Schneefang 3 m über der Traufe mit Gaube | 2 Abschnitte zu 4,10 m |

## Prüfstand

Release-Lauf vom 27. Dezember 2026 auf dem Stand 579c7e0 mit diesem Paket: 2.414 Tests bestanden, keiner gescheitert, 71 übersprungen. 32 Tests gehören zu diesem Paket.

- Alle Sollwerte der Handrechnung.
- Vorgeschlagene Punkte bei vier weiteren Wertepaaren, geprüft an 4.004 Stellen je Paar ohne die Geometrie des Programms.
- Neue Traufhöhe, neue Gaube, andere Flächennummer und gelöschtes Dach.
- Punkt und Weg unter Solarmodulen.
- Dateiformat, Projekte ohne Angaben und Rücknahme.
- Bedienung mit echten Eingabeereignissen, erreichbar bei 1440, 1280, 1024 und 720 px Breite.
- Fachauftrag: jeder Vorgang mit fehlender Angabe, abgelehnt, veraltet, übernommen und zurückgenommen. Es lief kein Sprachmodell.

Im ersten Lauf scheiterten vier Tests dieses Pakets. Drei zeigten einen Fehler im Programm: Der Ortgang lief als gerade Kante von Traufe zu Traufe, der Randabstand nahe dem First war dadurch zu groß. Der Rand ist jetzt an jedem Knick geteilt, ein eigener Test prüft das. Beim vierten war der Sollwert falsch, weil das Seil für die Dachecken zu kurz war. Auch dieser Fall hat jetzt einen eigenen Test.

## Prüfbilder

Die sechs Bilder aus [dachsicherheitbild.rs](../../src/fensterprobe/dachsicherheitbild.rs) entstanden am 27. Dezember 2026 im echten Fenster bei 1440 px und wurden einzeln angesehen. Aufruf: `kionov-plan.exe --fensterprobe=1440 --pruefab=286`. Kommen vorher Bilder hinzu, verschiebt sich die Nummer. Alle Grenzwerte und Quellen darin sind erfunden.

Satteldach mit vorgeschlagenen Anschlagpunkten, Schneefang, Seil und Wartungsweg über zwei Kehlen. Die Westseite ist abgedeckt, der übrige Rand bleibt rot.

![Arbeitsbereich mit Satteldach](Dachsicherheit-Satteldach.png)

Flachdach mit Attika, zwei Punkten, Geländer an der Ostseite und Weg mit Knick.

![Arbeitsbereich mit Flachdach](Dachsicherheit-Flachdach.png)

Formular zum Wartungsweg. „Übernehmen“ bleibt gesperrt, solange nichts geändert ist.

![Formular zum Wartungsweg](Dachsicherheit-Formular.png)

Grundriss mit den Bauteilen auf dem Dach.

![Bauteile im Grundriss](Dachsicherheit-Aufsicht.png)

3D-Ansicht des Flachdachs.

![Flachdach in 3D](Dachsicherheit-3D.png)

Schnitt durch die Westtraufe. Schneefang und Belag stehen auf der Dachhaut, das Seil ist quer geschnitten.

![Schnitt durch das Satteldach](Dachsicherheit-Schnitt.png)

- Im Grundriss verdecken Raumschilder stellenweise den Wartungsweg, und das Schild des Schneefangs liegt über dem Seil.
- Bei 720 px ist die Aufsicht im Arbeitsbereich klein und zeigt keine Namen. Die Liste darunter nennt sie.
- Bei 1024 und 720 px wurden je vier der sechs Bilder angesehen. Die Bilder bei 1280 px entstanden ohne Fehler, sind aber nicht angesehen.

## Offen

- **Freihalteflächen.** Solaranlage (BIM-22) und Gründach (BIM-23) lesen die belegten Flächen noch nicht. Umgekehrt meldet die Kontrolle schon jetzt Punkte und Wege, die unter Solarmodulen liegen.
- **Blitzschutz** gehört nicht zu diesem Paket.
- **Nachweis.** Lastannahmen, Befestigung, Auffangsystem, Pendelsturz, Freiraum unter der Kante und Schneelast sind nicht geprüft.
- **Seilumlenkung.** Hinter Gauben und Kanten rechnet das Programm keine Reichweite. Der tatsächlich begehbare Bereich kann dort anders aussehen.
- **Höhenversätze.** Ränder an Höhenversätzen zwischen Dachteilen sind nicht bewertet. Der Bereich nennt ihre Länge als offenen Punkt.
- **Öffnungen.** Lichtkuppeln, Dachfenster und andere Durchsturzstellen kennt die Kontrolle nicht.
- **Gehwege** gibt es im Modell nicht. Der Hinweis zum Schneefang bezieht sich nur auf Türen.
- **Darstellung.** In 3D und Schnitt ist nur die Höhe des Geländers eine Angabe. Anschlagpunkt, Seil, Schneefang und Belag sind Sinnbilder. Das Geländer steht genau auf dem Dachrand, eine Einrückung lässt sich nicht eingeben.
- **IFC.** Der Export enthält die Bauteile nicht. Die [Übersicht der Schemata](../IFC-09/Schemata.md) nennt sie als ausgelassen.
- **Sprache.** Der Arbeitsbereich ist nur auf Deutsch vorhanden, die Mengentabelle in vier Sprachen.
- **Ortgang im Mengenbericht des Dachs.** `linien` in [`dach/flaechen.rs`](../../src/baukoerper/dach/flaechen.rs) fasst die beiden Ortgangstücke eines Satteldachs über den First hinweg zusammen. Der Mengenbericht aus BIM-13 nennt dadurch die Länge im Grundriss statt der wahren Länge. Die Dachsicherheit teilt den Rand selbst und ist nicht betroffen.
- **Praxistest** und fachliche Gegenprobe stehen aus.
