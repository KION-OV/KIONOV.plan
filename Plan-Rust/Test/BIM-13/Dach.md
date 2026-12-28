# BIM-13 Dach und Gaube

Stand 2026-12-18 · Paket BIM-13 · Arbeitsweise laut Koordination direkt auf `main`, nicht gepusht.

## Was neu ist

Das Dach ist jetzt ein eigenes Bauteil mit eigenem Werkzeug im Grundriss. Das Modul liegt unter [`src/baukoerper/dach.rs`](../../src/baukoerper/dach.rs) mit [Flächen und Linien](../../src/baukoerper/dach/flaechen.rs), [Umriss und Zerlegung](../../src/baukoerper/dach/umriss.rs), [Gauben](../../src/baukoerper/dach/gaube.rs), [Fachoperation](../../src/baukoerper/dach/vorgang.rs), [Werkzeug](../../src/baukoerper/dach/werkzeug.rs), [Abnahmetests](../../src/baukoerper/dach/tests.rs) und [Bedientests](../../src/baukoerper/dach/bedientest.rs).

- **Werkzeug.** Palette „Dach“ oder Taste U. Ein Klick ins Gebäude übernimmt den Umriss der Außenwände, außen bündig mit der halben Wanddicke. Alternativ wird der Umriss als Polygon gezeichnet, ein Klick auf den ersten Punkt, Enter oder Rechtsklick schließt ihn. Am Zeiger getippte Zahlen gelten für Neigung, Traufhöhe oder Überstand, Tab wechselt das Feld. Enter ändert das eben angelegte Dach, sonst die Vorgabe für das nächste. Die Infoleiste zeigt Form, Neigung, Traufhöhe, Überstand und Dachtyp.
- **Formen.** Flach (2 % Gefälle), Pult, Sattel, Walm und kombiniert. Jedes Dach besteht aus konvexen Dachteilen, jede Kante eines Teils hat eine Rolle: Traufe, Giebel, Pultfirst oder Anschluss. Jede Traufe spannt eine Ebene auf. Im Teil gilt die tiefste, zwischen Teilen die höchste Ebene. Daraus ergeben sich Grat, Kehle, First, Ortgang und Versatz ohne eigene Eingabe. Ein rechtwinkliger Umriss wie das L-Haus wird in Haupthaus und Flügel zerlegt, die Flügel laufen bis zur Mitte des Haupthauses.
- **Gauben.** Schlepp- oder Satteldachgaube auf einer Traufkante mit Breite, Höhe, Abstand und eigener Neigung. Sie schneidet eine Öffnung in die Dachfläche und liefert eigene 3D-Flächen, Schnittlinien und Mengen.
- **Abläufe.** Punkte mit Namen. Geneigte Teilflächen gehen ganz an den Ablauf, der ihrer Traufmitte am nächsten liegt. Flachdächer werden nach dem nächsten Ablauf aufgeteilt.
- **Wandanschluss.** Das Dach führt die Außenwände selbst bis an seine Unterseite, siehe [Wandanschluss, Auflager und Attika](#wandanschluss-auflager-und-attika). Innenwände unter einer einzelnen Dachfläche erhalten über „Wände bis zum Dach führen“ weiter den Dachanschluss aus BIM-10, unter First, Grat und Kehle [führt das Dach auch sie](#innenwände-unter-first-grat-und-kehle). Alle Wände zusammen sind ein Verlaufsschritt.
- **Darstellung und Mengen.** Jede Dachfläche wird als Körper (Kind::Roof) mit Schräge im Bauwerksbuch abgelegt. Dadurch zeigen 3D, Schnitt, Mengen und IFC das Dach ohne eigene Pfade. Die Dachaufsicht im Grundriss zeichnet Flächen mit Gefällepfeil, Linienarten und Abläufe. Der Bericht nennt Flächen je Teil, Linienlängen, Schichtmengen des Dachtyps, Gauben und Einzugsflächen.
- **Dachtypen.** Fünf Aufbauten (Ziegel auf Sparren, Blech auf Sparren, Flachdach Beton warm, extensives Gründach, Warmdach auf Dachplatte) in der Typwahl mit Schichtvorschau.
- **Eine Fachoperation.** `Aenderung` deckt Neu, Neigung, Form, Kantenrolle, Traufhöhe, Überstand, Typ, Gaube, Ablauf, Wandanschluss, Attika, Giebelöffnung und Löschen ab. `anwenden` prüft den vollständigen Endstand. `Plan::dach_setzen` übernimmt ihn als einen Verlaufsschritt, Strg+Z nimmt ihn zurück. Kontextmenü, Infoleiste und Werkzeug nutzen nur diese Operation, ein Agent kann sie genauso aufrufen.

## Wandanschluss, Auflager und Attika

Stand 26. Dezember 2026. Bisher endeten Giebelwände an der Wandkrone, sobald sie über den First liefen, und in 3D fehlte der Anschluss ganz. Das Dach schwebte dort über dem Haus.

- **Wandköpfe** ([wand.rs](../../src/baukoerper/dach/wand.rs)). Über der Krone jeder Außenwand entstehen je Wandschicht senkrechte Körper bis zur Dachunterseite. Die Dachebenen schneiden sie an First, Grat und Kehle. Die Wand bleibt im Grundriss ein Bauteil und muss nicht geteilt werden. Ecken laufen auf Gehrung wie im Wandmodell, Gaubenöffnungen sind ausgenommen.
- **Welche Wände.** Außenwände sind Wände, deren Seite in der Gebäudeflucht oder im Dachumriss liegt. Wände mit eigener Form aus BIM-10, Wände unter der Decke und Wände unter einem weiteren Geschoss führt das Dach nicht. Innenwände führt es erst auf „Wände bis zum Dach führen“.
- **Beginn.** Im obersten Geschoss beginnt der Kopf auf OK Dachplatte, weil die Fassade nach BIM-21 schon bis dorthin läuft. Ohne Haus beginnt er auf der Wandkrone.
- **Ein Modell für alle Ausgaben.** 3D, Gebäudeschnitt, Materialauszug, Kosten, Mengenliste („W-03 Wand bis Dach“) und IFC (eine geschlossene `IfcWall` je Wand) lesen dieselben Körper.
- **Auflager.** Das Werkzeug schlägt die Traufhöhe so vor, dass die Dachunterseite in der Wandflucht auf der Dachplatte liegt. Bisher waren es pauschal 30 cm über der Platte, das Ziegeldach mit 35° schnitt dabei 21 cm tief ein. Ein aufliegendes Dach bleibt aufliegend, wenn sich Neigung, Form oder Dachtyp ändern. Eine eigene Traufhöhe bleibt stehen. Schneidet das Dach ein, steht das in der Meldung und das Rechtsklickmenü bietet „Traufe auf Auflager setzen“.
- **Attika.** Am Flachdach bis 5° über das Rechtsklickmenü, 15, 25, 40 oder 90 cm über der höchsten Dachhaut. Das Dach endet an der Innenseite der Außenwand, die Wandschichten laufen bis zur Oberkante der Attika.
- **Warmdach auf Dachplatte.** Der neue Dachtyp hat keine eigene Betonschicht. Das Werkzeug wählt ihn für Flachdächer auf Häusern mit Dachplatte, damit der Beton nicht doppelt in Schnitt und Mengen steht.
- **Bestehende Projekte.** Neue Dächer führen die Außenwände von Anfang an. Gespeicherte Dächer bleiben unverändert, bis „Wände bis zum Dach führen“ gewählt wird.

| Prüfung | Sollwert | Ergebnis |
|---|---|---|
| Rechteckhaus 10,36 × 6,36 m, Wand 36 cm, Satteldach 35° | Wandinhalt über dem Auflager tan 35° · (10,36 · 6,36² / 4 − 9,64 · (6,36² / 4 − 0,36²)) = 5,973 m³ | bestanden |
| Dasselbe Haus, Höhe der Köpfe | Giebel 3,18 · tan 35° = 2,227 m, Traufwand 0,36 · tan 35° = 0,252 m | bestanden |
| L-Haus mit allen fünf Dachformen, mit und ohne Dachplatte | Inhalt gegen ein unabhängiges 2-cm-Raster, Abweichung unter 1 %. Jeder Körper geschlossen, Schichten ergeben den ganzen Querschnitt | bestanden |
| Attika 25 cm am L-Haus | Dachfläche 80,93 m², Wandquerschnitt 14,40 m² bis OK Attika | bestanden |
| Dachdicke | 415 mm senkrecht zur Fläche, 507 mm lotrecht bei 35° | bestanden |
| Neigung 35° → 45°, Typ Ziegel → Blech | Dach liegt weiter auf, Rücknahme in einem Schritt | bestanden |
| Zwei Geschosse, Dach auf das untere gesetzt | Kein Wandkopf im Geschoss darüber | bestanden |

Aufgenommen am 27. Dezember im Programmfenster mit 1440 Pixeln Breite, Haus am Hof:

| Giebel und Kehle, Satteldach | Kombiniertes Dach |
|---|---|
| ![Giebel](Dachgiebel.png) | ![Kehle](Dachkehle.png) |

| Schnitt längs durch den Giebel | Schnitt durch die Traufen |
|---|---|
| ![Giebelschnitt](Giebelschnitt.png) | ![Traufschnitt](Traufschnitt.png) |

![Attika](Attika-3D.png)

## Fenster im Giebel

Stand 27. Dezember 2026. Über der Dachplatte oder der Wandkrone nimmt jede geführte Außenwand Fenster und offene Öffnungen auf ([giebel.rs](../../src/baukoerper/dach/giebel.rs)).

- **Bedienung.** Rechtsklick auf die Wand, „Fenster im Giebel einsetzen“. Das Fenster entsteht an der Klickstelle. Reicht dort der Platz nicht, rückt es unter die höchste Stelle des Giebels oder wird kleiner, bis 40 × 40 cm. Danach öffnet sich ein Fenster mit Art, Lage, Unterkante, Breite, Höhe und Sturzhöhe. Es prüft jede Eingabe sofort und übernimmt sie als einen Schritt.
- **Prüfung.** Öffnung und Sturz müssen über die ganze Wanddicke im Giebel liegen. Die Meldung nennt, was fehlt, zum Beispiel „Bis zur Dachunterseite fehlen 3 cm für Öffnung und Sturz“. Öffnungen dürfen sich nicht überschneiden. Eine Dachänderung, die einem Fenster den Platz nimmt, lehnt das Programm mit dessen Namen ab.
- **Sturzhöhe.** 20 cm sind ein Entwurfsmaß als Vorgabe, änderbar von 0 bis 1 m. Es ist kein Normwert und keine Bemessung.
- **Ein Modell.** Die Öffnung teilt die Wandköpfe. 3D, Schnitt, Ansicht im Planbuch, Mengenliste mit Abzug und Öffnungszeile, Materialauszug und IFC (`IfcOpeningElement` und `IfcWindow` in der `IfcWall`) lesen dieselben Körper. Die Ansicht zeigt dafür erstmals die Wände über der Wandkrone. Wand und Sockel darunter reichen dort bis zur Außenkante statt nur bis zur Wandachse.
- **Agent.** Der [Fachauftrag „Wände und Attika am Dach“](../../src/baukoerper/dach/fachauftrag.rs) setzt, ändert und entfernt Öffnungen führt die Wände bis zum Dach und deckt die Attika ab, über dieselben Fachoperationen wie von Hand.
- **Bestehende Projekte.** Ohne Giebelöffnung und ohne geführte Innenwand steht nichts Neues in der Projektdatei.

## Innenwände unter First, Grat und Kehle

„Wände bis zum Dach führen“ schließt jetzt auch Innenwände an, die unter mehreren Dachflächen stehen ([innenwand.rs](../../src/baukoerper/dach/innenwand.rs)). Das Dach führt sie wie eine Außenwand, sie bleiben im Grundriss ein Bauteil. Wandfläche und Wandvolumen folgen in Mengenliste und Materialauszug. Ändert sich das Dach, folgt die Wand.

Die Raumhöhe ändert sich dadurch nicht. Mit Dachplatte endet der Raum unter der Platte, ohne Haus an der Wandkrone. Ein Raum bis unter die Dachschräge ist ein eigenes Thema.

## Dachrand, Verschattung und Gaubenfläche

- **Grauer Streifen.** Im eingeschossigen Haus trägt dieselbe Wand Sockel und Dachrand. Der Putz am Dachrand bekam deshalb die graue Farbe des Sockels. Grau ist jetzt nur noch der Sockel unter dem Fußboden.
- **Verschattung.** Wandköpfe, Giebel und Attika werfen Schatten. Fenster im Giebel lassen Licht durch, Rahmen und Glas zählen nicht.
- **Satteldachgaube.** Hinter den beiden Kehlen läuft das Hauptdach weiter. Die Öffnung im Dachkörper ist ein Rechteck, deshalb fehlten diese zwei Dreiecke bisher in Körpern und Mengen. Beide nennen jetzt dieselbe Nettofläche. Die Form des Dachkörpers bleibt unverändert, in IFC steht weiter die Fläche des Körpers mit der ganzen rechteckigen Öffnung.
- **Ortgang und Grat.** Der Mengenbericht nennt die wahre Länge. Bisher wurden zwei Stücke über den First oder die Walmspitze hinweg zu einer Linie, und es blieb nur die Länge im Grundriss.

| Prüfung | Sollwert | Ergebnis |
|---|---|---|
| Ortgang am Satteldach 10 × 6 m, 35°, ohne Überstand | 2 · 6 / cos 35° = 14,649 m statt bisher 12 m | bestanden |
| Giebel des Rechteckhauses, 36 cm Wand, Dach 35° | tan 35° · (3,18² − 0,36² / 3) = 7,051 m² | bestanden |
| Dasselbe mit Fenster 1,00 × 1,00 m | Abzug 1,00 m² und 0,36 m³, Körper geschlossen, Schichten ergeben den ganzen Querschnitt | bestanden |
| Fenster 70 cm über der Krone, 20 cm Sturz | Am Rand liegt die Dachunterseite 2,68 · tan 35° = 1,877 m hoch, nötig sind 1,90 m. Abgelehnt mit „fehlen 3 cm“ | bestanden |
| Innenwand 12 cm quer unter dem First | tan 35° · (3,18² − 0,36²) = 6,990 m² | bestanden |
| Innenwände 7 bis 12 im L-Haus unter Sattel-, Walm- und kombiniertem Dach, mit und ohne Dachplatte | Jede Wand genau einmal angeschlossen, Inhalt gegen ein unabhängiges 5-mm-Raster unter 1 % | bestanden |
| Satteldachgaube 1,80 m breit, 60 cm hoch, 30° auf 35° | Abzug (1,80 · 1,599 − ½ · 1,80 · 0,742) / cos 35° = 2,698 m² | bestanden |
| Schatten einer 25 cm hohen Attika bei 30° Sonnenhöhe | 0,25 / tan 30° = 43,3 cm | bestanden |

Aufgenommen am 27. Dezember im Programmfenster mit 1440 Pixeln Breite, Haus am Hof mit Satteldach. Auch die Bilder [oben](#wandanschluss-auflager-und-attika) sind vom selben Stand.

| Fenster im Südgiebel | Schnitt durch das Fenster |
|---|---|
| ![Giebelfenster in 3D](Giebelfenster-3D.png) | ![Giebelfenster im Schnitt](Giebelfenster-Schnitt.png) |

| Südansicht im Planbuch | Angaben zum Fenster |
|---|---|
| ![Giebelfenster in der Ansicht](Giebelfenster-Ansicht.png) | ![Angaben zum Giebelfenster](Giebelfenster-Angaben.png) |

Die Flurwand läuft ungeteilt unter dem First des Haupthauses und der Kehle zum Anbau durch:

![Innenwand unter First und Kehle](Innenwand-First-Schnitt.png)

## Rinne, Fallrohr und Attikaabdeckung

Stand 28. Dezember 2026. Die Traufe erhält vorgehängte Rinnen und Fallrohre, die Attikakrone eine Abdeckung. Die Geometrie steht in [rand.rs](../../src/baukoerper/dach/rand.rs), der Arbeitsbereich „Traufe und Attika“ in [randfenster.rs](../../src/baukoerper/dach/randfenster.rs).

- **Kein zweites Modell.** Rinnen und Fallrohre sind die Einträge der Dachentwässerung (REG-01), Abläufe bleiben am Dach. Neu sind dort nur freigestellte Maße. Flächen, Abflüsse und Einleitstellen rechnet weiter REG-01.
- **Rinne.** Halbrund oder Kasten mit Zuschnitt oder Nennmaß, Breite, Tiefe, Gefälle und Lage unter der Dachhaut. Sie folgt der sichtbaren Traufe, Ecken laufen auf Gehrung, freie Enden erhalten Endstücke. Das Gefälle zeigt zum nächsten Ablauf derselben Rinne. Ohne Ablauf ist die Richtung offen und die Rinne liegt waagerecht.
- **Fallrohr.** Durchmesser, Lage der Rohrachse und unteres Ende. Steht das Rohr neben dem Ablauf, zeichnet und zählt das Programm einen Versatz unter 45°.
- **Attikaabdeckung.** Blech oder Platte mit Dicke, Überstand außen und innen, Tropfkante und Gefälle nach innen. Je gerader Kante ein Stück, an Außen- und Innenecken auf Gehrung geschlossen. Beim Blech ist die Tropfkante die Höhe der Abkantung an beiden Rändern.
- **Offen bleibt offen.** Kein Maß ist vorbelegt. Ohne Querschnitt steht vor der Traufe nur eine gestrichelte Linie, ohne vollständige Höhen bleibt die Rohrlänge offen, ohne beide Überstände die Fläche der Abdeckung. Zum Zuschnitt schlägt das Programm keine Breite vor, weil dafür keine geprüfte Quelle vorliegt.
- **Bedienung.** Rechtsklick am Dach, Suche oder Projektbaum. Der Bereich zeigt die Aufsicht mit Vorschau und nimmt den letzten Schritt mit „Rückgängig“ oder Strg+Z zurück.
- **Agent.** Der Fachauftrag Dachentwässerung setzt die Maße von Rinne und Fallrohr, „Wände und Attika am Dach“ die Abdeckung. Nicht genannte Maße bleiben erhalten.
- **Alte Projekte.** Dateien ohne die neuen Angaben laden und speichern unverändert.

| Prüfung | Sollwert | Ergebnis |
|---|---|---|
| Rechteckhaus 10,36 × 6,36 m, Satteldach, Überstand 0,50 m | Je Traufe 11,36 m, zusammen 22,72 m, vier Endstücke | bestanden |
| L-Haus, Kastenrinne 200 × 100 mm umlaufend | 3 · 9,36 + 2 + 2 · 4 = 38,08 m, drei Außenecken, eine Innenecke, zwei Endstücke. Blechinhalt 0,001568 m² · 38,48 m und zwei Endböden | bestanden |
| Rinne 11,36 m, Ablauf bei 2,00 m, 5 mm/m | Hochpunkt am fernen Ende, 46,8 mm über dem Ablauf, nahes Ende 10 mm über dem Ablauf | bestanden |
| Fallrohr mit 0,40 m Versatz | Länger um 0,40 · (√2 − 1) = 0,166 m | bestanden |
| Abdeckung am Rechteckhaus, Attika 36 cm, je 3 cm Überstand | Länge 32,00 m, Grundfläche 32 · 0,42 = 13,44 m², bei 5 % Gefälle · √1,0025 | bestanden |
| Dieselbe Abdeckung am L-Haus mit Innenecke | Länge 41,44 − 8 · 0,18 = 40,00 m, Grundfläche 16,80 m² | bestanden |
| Blech mit 40 mm Abkantung | 13,44 + 2 · 32 · 0,04 = 16,00 m² und 16,80 + 2 · 40 · 0,04 = 20,00 m² | bestanden |
| Platte 40 mm im Schnitt | 0,42 m breit, Unterseite 1,5 mm unter bis 19,5 mm über der Krone | bestanden |

Die Inhalte stammen aus der Oberfläche der 3D-Körper. Sie stimmen nur, wenn die Körper an den Ecken geschlossen sind.

Aufgenommen im Programmfenster mit 1440 Pixeln Breite, Haus am Hof. Die Maße sind Prüfwerte.

| Rinne und Fallrohre in 3D | Dachaufsicht mit Gefällerichtung |
|---|---|
| ![Traufe in 3D](Traufe-3D.png) | ![Dachaufsicht](Traufe-Aufsicht.png) |

| Schnitt durch beide Traufen | Arbeitsbereich |
|---|---|
| ![Schnitt an der Traufe](Traufe-Schnitt.png) | ![Traufe und Attika](Traufe-Angaben.png) |

| Attikaabdeckung in 3D | Schnitt durch die Abdeckung |
|---|---|
| ![Abdeckung in 3D](Attikaabdeckung-3D.png) | ![Abdeckung im Schnitt](Attikaabdeckung-Schnitt.png) |

## Fußpfette und Traufbrett

Stand 28. Dezember 2026. An den Traufen eines Sparrendachs gibt es jetzt eine Fußpfette und ein Traufbrett. Die Geometrie steht in [traufe.rs](../../src/baukoerper/dach/rand/traufe.rs), die Eingabe im Arbeitsbereich „Traufe und Attika“.

- **Angaben.** Fußpfette mit Breite, Höhe, Kerventiefe, Abstand von der Außenwandflucht und Überstand am Giebel. Traufbrett mit Dicke und Höhe. Beide gelten für alle sichtbaren Traufen des Dachs. Kein Maß ist vorbelegt.
- **Lage der Fußpfette.** Sie steht lotrecht. Ihre äußere obere Kante greift um die Kerventiefe in den Sparren, rechtwinklig zu ihm gemessen. Daraus folgen Oberkante und waagerechte Auflagerbreite. Die Traufhöhe des Dachs ändert sich dadurch nicht.
- **Lage des Traufbretts.** Es sitzt an den Sparrenköpfen, seine Außenseite liegt in der Dachkante. Die Oberkante schließt außen an die Schicht über dem Sparren an. Die Rinne hängt wie bisher vor der Dachkante und damit vor dem Brett.
- **Ecken und Enden.** An Außen- und Innenecken laufen beide auf Gehrung, Traufen in einer Flucht ergeben ein Stück. Am Giebel endet die Pfette in der Wandflucht oder um ihren Überstand davor. Das Brett reicht bis zur Dachkante.
- **Wand.** Eine bis zum Dach geführte Wand endet unter der Fußpfette. 3D, Schnitt, Mengen und IFC lesen dieselbe gekürzte Wand.
- **Offen bleibt offen.** Ohne Querschnitt oder Höhenlage gibt es keinen Körper. Fehlt der Überstand am Giebel, endet der Körper in der Wandflucht, Länge und Volumen bleiben offen. Am Walmdach wird er nicht gebraucht.
- **Ohne Sparren keine Fußpfette.** Dachtypen ohne Sparren und Dächer mit Attika lehnen beides ab. Wechselt der Dachtyp später, bleiben die Angaben erhalten und werden als nicht dargestellt genannt.
- **IFC.** Je gerader Traufe ein `IfcMember` mit Querschnitt, Länge, Unterkante und Volumen, die Fußpfette als `PURLIN`.
- **Agent.** Der Fachauftrag „Wände und Attika am Dach“ kennt „fusspfette“ und „traufbrett“ und nutzt dieselbe Fachoperation wie die Eingabe. Nicht genannte Maße bleiben erhalten.
- **Alte Projekte.** Dateien ohne die neuen Angaben laden und speichern unverändert.

Handrechnung vor dem ersten Lauf. Ziegeldach mit 170 mm über dem Sparren und 200 mm Sparren, 35°, Überstand 0,50 m. Pfette 140 × 100 mm, Kerve 30 mm, 60 mm hinter der Wandflucht, 400 mm Überstand am Giebel. Brett 24 × 180 mm. T ist die Traufhöhe in der Wandflucht.

| Prüfung | Sollwert |
|---|---|
| Rechteckhaus 10,36 × 6,36 m, Satteldach | Pfette 2 · (10,36 + 0,80) = 22,32 m und 22,32 · 0,014 = 0,31248 m³. Brett 2 · 11,36 = 22,72 m und 0,09815 m³ |
| Oberkante der Pfette | T + 0,06 · tan 35° − (0,370 − 0,030) / cos 35° = T − 0,37305 m |
| Auflager in der Kerve | 30 / sin 35° = 52,30 mm |
| Oberkante des Bretts | T − 0,50 · tan 35° − 0,170 / cos 35° = T − 0,55764 m |
| L-Haus, Pfettenachse 0,13 m hinter der Wandflucht | 41,44 − 6,36 = 35,08 m Wandflucht, drei Außenecken und eine Innenecke − 2 · 0,26 m, am Giebel + 0,80 m, zusammen 35,36 m in fünf Stücken. 0,49504 m³ |
| L-Haus, Traufbrett | 38,08 m an der Dachkante, Achse 38,08 − 4 · 0,012 = 38,032 m. 0,16430 m³ |
| Walmdach ohne Angabe zum Giebel | 2 · (10,36 + 6,36) − 8 · 0,13 = 32,40 m, nichts offen |
| Wand unter der Pfette, deren Unterkante 5 cm über der Wandkrone liegt | Es entfallen im Mittel 0,07 · tan 35° − 0,075 / cos 35° + 0,100 = 57,456 mm auf 0,14 · 20,72 m², zusammen 0,16667 m³. Die Wandkörper bleiben geschlossen |
| Schnitt quer durch das Haus | Pfette 6 bis 20 cm hinter der Wandflucht, Brett 0 bis 24 mm hinter der Dachkante |

Die Inhalte rechnet der Test zusätzlich aus der Oberfläche der 3D-Körper nach. Dazu kommen Mengenliste, IFC, eine Rücknahme je Änderung, abgelehnte Maße, Dateiformat, Eingabe mit echter Tastatur und der Auftrag des Agenten ([traufetest.rs](../../src/baukoerper/dach/traufetest.rs)). Die Tests übersetzen. Gelaufen sind sie noch nicht, das geschieht im gemeinsamen Lauf. Dort entstehen auch die Bilder „Traufholz-Schnitt“ und „Traufholz-Angaben“.

## Abnahmefall L-Haus mit Rücksprung

Haupthaus 8 × 8 m, Anbau 4 × 6 m östlich, um 2 m hinter die Hausfront gesetzt: Umriss (0|0), (8|0), (8|2), (12|2), (12|8), (0|8). Traufhöhe 3,0 m, Neigung 35°, Überstand 0,5 m. Haupthaus als Walm, Anbau als Sattel mit Giebel nach Osten. Die Sollwerte sind von Hand gerechnet.

| Prüfung | Ergebnis |
|---|---|
| Zerlegung | Haupthaus (0…8)², Anbau (4…12) × (2…8), Anbaukante zum Haupthaus als Anschluss |
| Grundfläche | 81 + 28 = 109 m² |
| Teilflächen | Haupthaus Süd 20,25, Ost 8,0 (bis auf den Rücksprung verdeckt), West 20,25, Nord 20,25 m²; Anbau Süd 20,125, Nord 20,125 m² |
| Rücksprung in der Aufsicht | Bei (10\|1) kein Dach, bei (10\|1,6) Dach |
| Kehle | (8,5\|1,5) bis (5\|5) |
| First Anbau | (5\|5) bis (12,5\|5) auf T + 3·tan 35° |
| Grate | Vier Linien bis zur Walmspitze (4\|4), projiziert zusammen 14,5·√2 = 20,506 m, wahre Länge 14,5·√(2 + tan² 35°) = 22,882 m |
| Ortgang | 7 m im Grundriss am Anbaugiebel bei x = 12,5 |
| Traufen | 9 + 9 + 9 + 2 + 4 + 4 = 37 m |

### Zwei Schnitte

| Schnitt | Ergebnis |
|---|---|
| A–A bei y = 1 durch den Rücksprung | Dach nur von x = 1,5 bis 10,5. Höhe T − 0,5·tan 35° an beiden Traufen, T + tan 35° an den Graten bei x = 1 und 7 sowie auf der Südfläche dazwischen. Kein Dach vor dem Anbau. |
| B–B bei x = 10 durch den Anbau | Dach von y = 2,5 bis 9,5, First bei y = 5 auf T + 3·tan 35° |

### Abläufe und Teilflächen

| Ablauf | Zugeordnete Teilflächen | Grundfläche |
|---|---|---|
| Fallrohr Südost bei (12,5\|1,5) | Haupthaus Süd und Ost, Anbau Süd und Nord | 68,5 m² |
| Fallrohr Nordwest bei (−0,5\|8,5) | Haupthaus West und Nord | 40,5 m² |

Die Summe ergibt wieder 109 m². Die Dachfläche ist die Grundfläche geteilt durch cos 35°. Beim Flachdach ohne Überstand mit Abläufen bei (2\|4) und (10\|4) liegt die Grenze bei x = 6: 48 und 40 m².

## Tests

`cargo test -p kionov-plan -- baukoerper::dach`: 34 Tests bestanden (27. Dezember 2026, Release-Profil).

- Abnahme ([tests.rs](../../src/baukoerper/dach/tests.rs)): Zerlegung, Aufsicht mit Rücksprung und Linien, zwei Schnitte, Abläufe am L-Haus, Flachdach-Einzug, alle Formen auf dem Rechteck, Dachkörper je Ebene, rücknehmbare Operation, Gauben mit Mengen, Wandanschluss über BIM-10, Bericht.
- Wandanschluss, Auflager und Attika ([wandtest.rs](../../src/baukoerper/dach/wandtest.rs)): die sieben Prüfungen aus der Tabelle oben, dazu 3D, Mengen und IFC.
- Giebelfenster, Innenwände und Gaubenfläche ([giebeltest.rs](../../src/baukoerper/dach/giebeltest.rs)): die Prüfungen aus der zweiten Tabelle, dazu Mengen, IFC, Ansicht, 3D, Agentenauftrag und gelöschte Wände. Den Umriss der Ansicht prüft [ansicht.rs](../../src/baukoerper/dach/ansicht.rs), den Schatten der Attika `attika_wirft_schatten` in der [Analyse](../../src/analyse/tests.rs).
- Bedienung mit echter Eingabe ([bedientest.rs](../../src/baukoerper/dach/bedientest.rs)):
  - Rechtsklick auf den Südgiebel, „Fenster im Giebel einsetzen“, Maße ändern, zu hohes Fenster wird nicht übernommen, zweimal Strg+Z bis zum Dach ohne Fenster.
  - U, Klick ins L-Haus, 4 2 Enter für 42°, Tab, 3,4 Enter für die Traufhöhe, dreimal Strg+Z bis zum leeren Bauwerksbuch, Esc.
  - Carport als Polygon mit vier Klicks und Schließen am ersten Punkt, Rechtsklick auf den Überstand öffnet das Dachmenü, „Ablauf hier setzen“, der Ablauf erhält die ganzen 30 m², Strg+Z.

Gemeinsamer Release-Lauf am 26. Dezember 2026: 2.382 Tests bestanden, keiner gescheitert, 71 übersprungen. Neu darin sind zwei Tests zur Zerlegung: Eine Dachfläche wird nur geteilt, wo ein Anbau sie berührt. Eine Gaube über der Anbautraufe liegt damit in einer durchgehenden Fläche. Ändert sich dadurch die Nummer einer Fläche in einem gespeicherten Projekt, folgt der Wandanschluss der Fläche nach ihrer Lage.

Beim Bedientest fiel auf, dass egui bei Tab ohne Fokus dem ersten Bedienelement den Fokus gibt. Das Werkzeug gibt diesen frisch per Tab erhaltenen Fokus wieder ab und wechselt stattdessen das Feld am Zeiger, wie die Maßeingabe der Wand.

## Offen

- Eine Öffnung, die unter der Wandkrone beginnt und in den Giebel hineinreicht, ist nicht möglich. Dafür müssten Geschosswand und Wandkopf dieselbe Öffnung führen.
- Unter einer Gaubenöffnung endet auch eine geführte Innenwand an der Wandkrone.
- Die Ansicht im Planbuch zeigt Giebel und Traufwände, aber noch keine Dachfläche und keine Gaube. Steht hinter einem höheren Bauteil ein niedrigerer Giebel, zeichnet sie ihn darüber statt verdeckt.
- Gauben fehlen im IFC-Export. Die Dachfläche dort enthält die ganze rechteckige Gaubenöffnung.
- Kerve und Sparrenkopf werden vom Sparrenholz nicht abgezogen. Zwischen Pfettenoberkante und Dachunterseite kann innen ein schmaler Keil offen bleiben.
- Fußpfette und Traufbrett gelten für alle Traufen eines Dachs gemeinsam. Eine Gaube in der Wandflucht unterbricht sie nicht. Liegt die Pfette tiefer als die Wandkrone, meldet das Programm das nicht. Die Mengenliste nennt ihre Unterkante.
- Die Wanddämmung endet an der Dachunterseite und schließt nicht an die Sparrendämmung an.
- Der Attika fehlt die innere Bekleidung. Ein Flachdach mit 2 % Gefälle behält eine gleichmäßige Dicke, zur hohen Seite bleibt Luft über der Dachplatte. Eine [Gefälledämmung auf ebener Platte](../BIM-25/Flachdach.md) vermeidet das.
- Die Rinne liegt mit der Rückseite an der Dachkante, Rinnenhalter und Einlaufblech fehlen.
- Hinter der Attika gibt es keine vorgehängte Rinne, vorhandene Einträge der Dachentwässerung werden dort nur in den Mengen als offen genannt.
- Fallrohre haben einen Versatz unter 45° ohne einzelne Bögen. Hängen mehrere Abläufe an einem Rohr, ist nur der erste gezeichnet.
- Die Wandung der Rinne ist mit 4 mm gezeichnet und keine Blechdicke.
- Der Keil unter der geneigten Attikaabdeckung ist nicht modelliert. Bei der Platte steht die Wassernase nur in den Daten.
- Rinnen, Fallrohre und Attikaabdeckung fehlen in IFC. Der Export nennt sie als nicht enthalten.
- In der Aufsicht überlagern sich Beschriftungen von Rinne, Ablauf und Fallrohr mit Maßketten, wenn Abläufe eng beieinanderliegen.
- Gauben nur auf achsparallelen Traufen.
- Mehrteilige Dächer brauchen einen rechtwinkligen oder konvexen Umriss. Schräge Grundrisse gehen als Flach- oder Pultdach.
- Der alte Hausausbau (H1) erwartet weiterhin genau einen Dachkörper.
- Die Fensterprobe liegt für 1440 Pixel Breite vor, die schmaleren Fenster und der Praxistest durch den Nutzer stehen aus.

## Berührungspunkte

- `Body.check` erlaubt `ridge` bis 1,0 statt 0,5, damit eine Dachfläche als einseitig geneigter Körper abgelegt werden kann.
- `Fit.daecher` im Hausausbau, `Rahmen.dach` für den Werkzeugzustand, `Ziel::Dach` im Kontextmenü.
- Einhängepunkte in `flaeche.rs`, `palette.rs`, `infoleiste.rs` und `kontext.rs` sind je eine Zeile oder ein Zweig und mit „BIM-13“ markiert.
