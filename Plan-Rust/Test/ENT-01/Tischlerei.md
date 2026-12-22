# ENT-01 · Küche und Tischlerei

[Hanghaus mit geöffneter Küche starten](../../KIONOV-Tischlerei.cmd) · [Einrichtung](Moebel.md) · [Wandbaustoffe](../BIM-10/Baustoffe.md) · [Roadmap](../../Roadmap.md)

## Wand, Elektro und Küche in einem Auftrag

[Möbliertes Hanghaus mit Auftrag öffnen](../../KIONOV-Hanghaus-Werkstatt.cmd). Der Starter öffnet den synthetischen EG-Entwurf im lokalen Modus mit Glow. Für die italienische Fassung `KIONOV-Hanghaus-Werkstatt.cmd --italiano` verwenden. **Senden** startet die Bearbeitung ohne weitere Freigabe. Der Einstieg aktiviert weder Konto noch Mikrofon.

> Mach aus der Wand zwischen Küche und Wohnen im EG eine tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und prüfe den Anschluss an die Decke, dann verlege die Leitung neben den Sturz, danach Küche im EG Modul drei mit vier Holzschubkästen und Kastentiefe 45 cm und Front U702 und Rahmen WISA-Birch Premium 15 mm und Boden Garnica Efficiency Poplar 8 mm.

1. Der [Raumbezug](../../src/begleitung/gespraech/raumbezug.rs) braucht eine eindeutige gemeinsame Trennwand und eine modulare Küchenzeile auf demselben Geschoss. Vor der ersten Änderung baut CAD die gewünschten Küchenteile probeweise im Speicher auf. Ungültige Plattendicken, fehlende Geschosse und doppelte Modulaufträge stoppen den gesamten Ablauf.
2. Der Monitor zeigt den Elektroschritt und das anschließende Küchenmodul. Beim Wechsel ins OG bleibt das EG gebunden. Im KI-Modus erhält die Wandplanung den Wandteil mit seinem Modellkontext. Die Zuordnung der Räume, die Elektrokoordination und die Auslegung der Küchenteile bleiben lokal.
3. Die [Auftragsfolge](../../src/begleitung/gespraech/folge.rs) akzeptiert eine mitverschobene Küche nur mit dem dokumentierten Vorher-Nachher-Paar der Wandänderung. Manuelle Änderungen während der Umleitung stoppen die ausstehenden Schritte. Bereits übernommene Schritte bleiben erhalten. Am neuen Stellplatz prüft die Werkstatt nochmals den Auszugsraum. Wenn dieser fehlt, bleiben Wand und Leitung bearbeitet und die Schubkästen unverändert.
4. „Und dort wie viel Stauraum?“ fragt die Innenmaße von M03 ab. „Küche zurück“ nimmt nur den Küchenschritt zurück. „Letzten KI-Schritt zurück“ arbeitet die hier ausgeführten Änderungen in umgekehrter Reihenfolge ab. Nach jeder Rücknahme bleibt die Zeichnung im OG bestehen.

Die drei Gewerke werden nacheinander übernommen. Eine Durchbruchsanfrage bleibt offen. Der Wandfuß trägt die Planungsabsicht, die Tragfähigkeit und die Bemessung des Sturzes müssen fachlich geprüft werden. Der Küchenteil verwendet die im Katalog definierten Formulierungen. Der Ablauf unterstützt keine beliebige Reihenfolge.

## Herstellerplatten für Rahmen und Boden

[Hanghaus öffnen](../../KIONOV-Holzschubkaesten.cmd) und **Konstruktion → 03 → Kasten und Freiräume** wählen. Rahmen bezeichnet die beiden Seiten sowie die vordere und hintere Kastenwand. Die Möbelfront bleibt separat. Für den Rahmen und den untergesetzten Boden lassen sich verschiedene Platten wählen. In der freien Konstruktion stehen die Produkte unter **Material** am Einzelteil bereit.

| Produkt und Primärquelle | Gewähltes Referenzformat | Beispiel M03 |
|---|---|---|
| [WISA-Birch Premium](https://www.wisaplywood.com/products/wisa-birch-premium/) | 2.500 × 1.250 mm | 16 Rahmenteile mit 15 mm Dicke |
| [Garnica Efficiency Poplar, Class I interior, B/BB](https://www.garnica.one/uploads/fb496f37-cbc0-488d-84e0-f7fcd79b7e09/fb496f37-cbc0-488d-84e0-f7fcd79b7e09.pdf#page=4) | 2.500 × 1.220 mm | 4 Böden mit 8 mm Dicke |

Der [Katalog](../../src/moebel/werkstatt/lieferanten.rs) enthält eine Auswahl ganzzahliger Nenndicken bis 30 mm. Die Materialwahl ändert keine Maße von selbst. So bleibt ein 8-mm-Boden nach dem Wechsel auf WISA bis zur Wahl einer passenden Dicke gesperrt. Die Quellen in Teile.csv verweisen auf die Produktangaben. Lieferbarkeit, tatsächliche Dicke, Faserrichtung, Belastbarkeit und Eignung für den Einbauort im Betrieb prüfen. Die Produktauswahl weist keine Herstellerfreigabe nach.

Im Zeichendialog nach dem Einsetzen der Holzkästen funktioniert „Küche im EG Modul drei Rahmen WISA-Birch Premium 15 mm und Boden Garnica Efficiency Poplar 8 mm“. Italienisch „Cucina al piano terra modulo tre telaio WISA Birch Premium 15 mm e fondo Garnica Efficiency Poplar 8 mm“. Beide Teile des Auftrags werden gemeinsam übernommen oder verworfen. Auch bei ausgewähltem KI-Agenten verarbeitet der lokale Katalog diese festen Produktangaben. Die Herstellerbezeichnungen wurden als Text getestet.

## Holzschubkästen

[Hanghaus mit vier Holzschubkästen starten](../../KIONOV-Holzschubkaesten.cmd). Die App legt die synthetische Einrichtung an und setzt den lokalen Auftrag für M03 um. Der Einstieg benötigt weder Mikrofon noch Konto. Im Schnitt den Kasten über die Nummer wählen und **Auszug** verschieben. Grün markiert die bewegten Teile. Die übrigen Teile behalten ihre Lage. **Front** kehrt zur Ansicht der ganzen Zeile zurück.

Für eigene Möbel im Modul **Auszüge → Holzschubkästen** einschalten. **Kasten und Freiräume** steuert die Dicke der Seiten und des Bodens, den Raum seitlich, unten und oben und die Kastenhöhe. Bei Höhe 0 nutzt jeder Kasten den verfügbaren Platz hinter seiner Front. Eine andere Höhe ist ein Festmaß. Die Frontaufteilung läuft von unten nach oben. Über **In Teile auflösen** lassen sich die Platten einzeln anpassen. Dann entfallen die automatische Nachführung, die Baugruppenzuordnung und die Bewegungsprüfung.

Sechs zusätzliche Varianten enthalten die Holzbaugruppe bereits beim Einsetzen. Dazu gehören die Küchenzeile, die Insel, die Teeküche, der Auszugschrank, die Kommode und der Nachttisch. Beim Kochfeld bleiben die Auszüge offen, bis der tatsächliche Einbauraum des Geräts geklärt ist. Die bisherigen Vorlagen und einfache Fronten bleiben separat wählbar.

| Auftrag im Zeichendialog | Wirkung |
|---|---|
| Küche im EG Modul drei mit vier Holzschubkästen und Kastentiefe 450 mm und Front U702 | Vier Kästen aus 20 Platten und vier Fronten. Insgesamt 46 Teile in der Zeile. |
| Und dort wie viel Stauraum? | Lichte Breite und Tiefe, Höhen je Kasten und Summe der Innenvolumina aus dem Modell. |
| Und dort Kastentiefe 40 cm | Alle fünf Teile je Kasten neu ableiten und die Tiefe prüfen. |
| Und dort nur Fronten | Die Kastenbaugruppen von M03 entfernen. Die Fronten bleiben erhalten. |
| Letzte Küchenänderung zurück | Die letzte Änderung an der Küche zurücknehmen. |

Italienisch etwa „Cucina al piano terra modulo tre con quattro cassetti in legno e profondità cassetti 45 cm e frontale U702“ und „E nello stesso modulo misure interne?“. Die Maße werden lokal aus den Platten berechnet. Für die Textaufträge mit dem KI-Agenten wertet der Rust-Kern nur die vorgesehenen Datenfelder aus.

**Rechenbeispiel** für M03 mit 900 mm Breite und 630 mm Tiefe. Die beiden 19-mm-Korpusseiten und je 15 mm seitlicher Freiraum ergeben 832 mm Kastenbreite. Nach Abzug von je 15 mm für die beiden Kastenseiten bleiben innen 802 mm. Die 450 mm Kastentiefe ergeben 420 mm innen. Die lichten Höhen betragen 135, 153, 152 und 136 mm. Die 194,0 Liter sind das geometrische Volumen vor Beschlägen und Einsätzen.

Die [Holzkonstruktion](../../src/moebel/werkstatt/schubkasten.rs) verwendet als Vorgabe frei gewählte Beispielmaße und Birkensperrholz mit untergesetztem Boden. Der Auszugsweg entspricht in der Vorschau der Kastentiefe. Im Grundriss wird der Weg für dieses Modul gegen Raumkanten, Wände, Türen, Treppen und andere geschlossene Möbel geprüft. Das ist eine zweidimensionale Platzreserve. Gleichzeitig geöffnete Auszüge, mögliche Höhenversätze, Griffüberstände und der tatsächliche Beschlaghub sind gesondert zu prüfen.

## Im Grundriss

1. **Möbel und Materialien → Küche & Tischlerei** öffnet die Bibliothek. Für ein bestehendes Werkstattmöbel das Möbel anklicken und **Tischlerei öffnen** wählen. Die Texteingabe „Küchenplanung“ oder „Falegnameria“ öffnet bei genau einer Küche auf dem Geschoss deren Konstruktion. Sonst öffnet sie die Bibliothek.
2. **Konstruktion** zeigt alle Module. Das aktive Modul in der Ansicht oder über die Nummer wählen. **+ Modul** kopiert es ans Ende. Pfeile ändern die Reihenfolge. **Front** und **Innen** zeigen die gleiche Konstruktion. Maße gelten in Millimetern. Die Tiefe enthält die Front. Zur Korpushöhe kommen Sockel und Abdeckung.
3. **Material** führt zu den Dekoren von Korpus, Front, Rückwand und Abdeckung sowie zur Beschlagauswahl. **In Teile auflösen** löst die Bindung an die Module. Die bis dahin erzeugten Platten bleiben einzeln bearbeitbar. Bei offenen Gerätenischen entfällt dabei die Reservierung. Alte Zukaufhinweise danach überprüfen. Gekaufte Korpusse lassen sich nicht in erfundene Einzelteile zerlegen.
4. **Im Plan platzieren** legt ein neues Möbel an. Bei einer bestehenden Auswahl ersetzt **Übernehmen** die Konstruktion am bisherigen Mittelpunkt und fixiert das Möbel. Bei einem Konflikt bleibt der Entwurf im Editor. Bei einem alten vereinfachten Küchenobjekt öffnet sich die neue Standardvorlage. Vor Übernahme die bisherigen Maße abgleichen. Im Werkstatteditor nimmt **Zurück** lokale Änderungen zurück. Nach Übernahme gelten der gemeinsame Verlauf und die Raumprüfung.
5. Die **Werkstattmappe** lässt sich auch vor der Übernahme in den Grundriss erzeugen. Das ist eine Ausgabe des aktuellen Möbelentwurfs ohne Bestätigung von Einbausituation, Anschlüssen und Aufmaß. **‹ Möbel** verlässt die Bearbeitung ohne Übernahme. Für spätere Verwendung vorher die Mappe ausgeben oder das Möbel ins Projekt übernehmen.

## Von Null beginnen

In **Bibliothek → Von Null beginnen** zuerst über **+ Platte** eine Seite anlegen. X läuft nach rechts, Y nach vorne und Z nach oben. Der Ursprung liegt hinten links unten. Je Teil sind Lage, Abmessungen, Dickenachse, Name, Träger, Dekor, Faserrichtung, vier Kanten und manuelle Rundbohrungen frei belegbar. Im frei aufgebauten Möbel bestimmt der größte Endpunkt in jeder Achse die Außenabmessung. Für ein Möbel im Grundriss sind mindestens 100 mm in jeder Richtung erforderlich. Einzelteile können kleiner sein.

| Teil | Start X / Y / Z | Maß X / Y / Z | Dicke |
|---|---|---|---|
| Seite links | 0 / 0 / 0 | 19 / 550 / 720 | X |
| Seite rechts | 581 / 0 / 0 | 19 / 550 / 720 | X |
| Boden | 19 / 0 / 0 | 562 / 550 / 19 | Z |

Das Beispiel zeigt die Maßprüfung eines offenen Korpus. Verbindungen und Aussteifung sind noch zu konstruieren. Doppelte Platten nach dem Kopieren verschieben. Überschneidungen verhindern die Übernahme.

**Bodenträger** erzeugt bei Modulen mit Fachböden auf Wunsch zwei Bohrungen je Seite und Boden. Beispielwerte für Randabstand, Versatz zur Bodenunterkante, Durchmesser und Tiefe sind 37 / 5 / 5 / 10 mm. Diese frei gewählten Maße müssen zum tatsächlichen Beschlag passen. Die linke Seite erhält die Bohrungen auf A, die rechte auf B. Änderungen der Bodenanzahl, der Tiefe und der Höhe berechnen das Muster neu.

## Bibliothek und Quellen

Der [Startbestand](../../src/moebel/werkstatt/lieferanten.rs) enthält vier Küchenanordnungen, sechs einzelne Küchenmodule, fünf Kaufkorpusse und 16 weitere Vorlagen für Wohnen, Büro, Bad, Garderobe und Werkstatt. Die eigene Plattenkonstruktion ergänzt die einfachen Möbel des Grundrisskatalogs. Sofa, Sanitärobjekte und Geräte besitzen weiterhin keine vollständige Fertigungskonstruktion.

- Für **IKEA METOD** sind weiße Unterschrankkorpusse mit den Systembreiten [200](https://www.ikea.com/de/de/p/metod-unterschrank-weiss-30212562/), [300](https://www.ikea.com/de/de/p/metod-unterschrank-weiss-50417195/), [400](https://www.ikea.com/de/de/p/metod-unterschrank-weiss-80213432/), [600](https://www.ikea.com/de/de/p/metod-unterschrank-weiss-50205626/) und [800 mm](https://www.ikea.com/de/de/p/metod-unterschrank-weiss-10205633/) hinterlegt. Die Produktnummer gehört zum Kaufkorpus. Dargestellt wird der Platzbedarf mit Systemtiefe 600 mm und Höhe 800 mm. Fronten, Sockel, Aufhängung und Arbeitsplatte sind separat zu prüfen.
- Die zwölf **EGGER**-Dekore sind namentliche Planungsreferenzen. Beispiele sind [W1000 ST9](https://www.egger.com/de/moebel-innenausbau/dekore/W1000_9?country=DE), [H1180 ST37](https://www.egger.com/de/moebel-innenausbau/dekore/H1180_37?country=DE) und [U604 ST9](https://www.egger.com/de/moebel-innenausbau/dekore/U604_9?country=DE). Die Farbfelder sind eigene Näherungen. Dekor, Träger, passende Kante, lieferbare Stärke und regionales Sortiment vor Bestellung abgleichen.
- Beschlagfamilien sind [Blum CLIP top BLUMOTION](https://www.blum.com/de/de/produkte/scharniersysteme/clip-top-blumotion/uebersicht/), [MOVENTO](https://www.blum.com/de/de/produkte/fuehrungssysteme/movento/uebersicht/), [LEGRABOX](https://www.blum.com/de/de/produkte/boxsysteme/legrabox/uebersicht/), [Hettich Sensys](https://www.hettich.com/de-de/produkte/scharniere/sensys) und [AvanTech YOU](https://www.hettich.com/de-de/produkte/schubkastensysteme/avantech-you). Ausführung, Anzahl, Einbaumaße, Belastung und Lochbilder sind offen.

Die Quellen werden nur beim bewussten Öffnen der Links aufgerufen. Es gibt keinen automatischen Katalogabgleich. Eigene Vorlagen und Konstruktionen bleiben lokal.

## Ein Küchenmodul ändern

Im geöffneten Editor unter **Konstruktion** das Modul auswählen. **Eigenes Frontdekor** überschreibt nur seine Fronten. Ausschalten stellt die Bindung an das gemeinsame Dekor wieder her. Zum Wechsel in den Zeichendialog den Entwurf zunächst übernehmen und die Möbelansicht verlassen.

| Auftrag am Hanghaus | Ergebnis |
|---|---|
| Küche im EG Modul drei Maße? | Breite, Fronten, Dekor und Teilezahl ohne Änderung abfragen |
| Küche im EG, Modul drei mit vier Auszügen und Front in Kaschmirgrau. | Vier Fronten U702 statt drei mit gemeinsamem Dekor. Die Teilezahl der Zeile steigt von 25 auf 26. |
| Und dort 80 cm breit. | Breite von 900 auf 800 mm ändern. Die ganze Zeile wird um 100 mm kürzer und behält ihren Mittelpunkt. Anschlüsse erneut prüfen. |
| Letzte Küchenänderung zurück. | Nur die letzte Änderung dieser Folge zurücknehmen. Ein zweiter Aufruf stellt den Ausgangszustand wieder her. |

Italienisch funktioniert zum Beispiel mit „Cucina al piano terra, modulo tre con quattro cassetti e frontale U702.“ und „E nello stesso modulo largo 80 cm.“. Zurück mit „Annulla l'ultima modifica della cucina.“. Lokal funktionieren diese festen Formulierungen mit ganzzahligen cm oder mm. Für andere Formulierungen nach Geschoss und Modulnummer das KI-Gespräch verwenden.

Das Geschoss kann entfallen, wenn die Küche im sichtbaren Geschoss liegt. Der [Dialog](../../src/moebel/werkstatt/kueche.rs) braucht dort genau eine modulare Küchenzeile. Pro Auftrag ist ein Modul möglich. Gerätenischen und Kaufkorpusse sind ausgenommen. Fachböden sind nur für dafür vorgesehene Korpusse verfügbar. Das gezielte Rückgängigmachen merkt sich höchstens 24 Schritte in der aktuellen Sitzung und prüft erneut die Möbelfassung und den Stellplatz.

Bei aktivem KI-Agenten gehen der Änderungstext hinter der Modulnummer, Sprache, Modulnummer, Typ, Breite, Anzahl und die Dekorauswahl an das im CAD gewählte Konto. Keine Pläne oder Projektdateien. Im Parallelmodus müssen Planung und Kontrolle übereinstimmen. Die Anwendung prüft erkennbare lokale Befehle zusätzlich gegen den Modellvorschlag. Die [Dialogtests](../../src/begleitung/gespraech/kuechenprobe.rs) prüfen auch widersprüchliche Antworten und nachträglich geänderte Möbel. Der über das CAD-Konto separat gestartete Test `kueche_live_astra_h1` prüft den Textweg mit einem synthetischen Auftrag.

## Zuschnitt vorbereiten

**Zuschnitt** zeigt die Aufteilung nach Träger, Dekor und Dicke. Die Pfeile blättern durch die Rohplatten. Der Mauszeiger zeigt Teilenummer, Name und Rohmaß. Rand und Sägefuge gelten für die gesamte Mappe. Bei den beiden Herstellerplatten ersetzt das Referenzformat die allgemeinen Maße. Die CSV dokumentiert das verwendete Format je Teil. Die Vorlage speichert die Konstruktion einschließlich der Plattenwahl.

Die Voreinstellung von 2.800 × 2.070 mm, 10 mm Rand je Seite und 3,2 mm Sägefuge dient dem Rechenbeispiel. In der Eingabe entsprechen 32 Zehntelmillimeter einer Sägefuge von 3,2 mm. Vor Verwendung die tatsächlich verfügbaren Plattenformate für alle Materialgruppen prüfen. Die Faser liegt entlang der Plattenlänge. Der [Algorithmus](../../src/moebel/werkstatt/zuschnitt.rs) richtet jeden Rohling danach aus, sortiert nach absteigender Streifenbreite und belegt freie Streifen vor neuen Platten. Es gibt keine Garantie für minimalen Verschnitt. Bei Übergröße bleibt die Position ausdrücklich offen. Reststücke im Lager, Spannflächen und Mindestbreiten für die Säge sind nicht berücksichtigt.

## Übergabe prüfen

| Datei | Inhalt |
|---|---|
| Werkstatt.html | Offline-Verzeichnis, Modulbreiten und Teilblätter. Im Browser auf A4 drucken oder als PDF sichern. |
| Entwurf.kmoebel | Wiederverwendbare Konstruktion mit Prüfsumme. Über **Bibliothek → Vorlage laden** in weitere Projekte übernehmen. |
| Teile.csv | Fertig- und Rohmaße je Teil, Dickenachse über das Achsenpaar, Faser, Position, Dekor, Quelle und Kantenstärken in mm. In der Eingabe entsprechen 10 Zehntelmillimeter einer 1-mm-Kante. |
| Material.csv | Rohfläche und summierte Kantenlängen je Träger, Dekor und Dicke. Ohne Verschnitt und Sägefuge. |
| Schubkaesten.csv | Nur bei Holzschubkästen. Außen- und Innenmaße, Dicken, Freiräume, Einbauposition und fünf Teilnummern pro Kasten. Die Explosionsansichten in Werkstatt.html verlinken jedes Teil. |
| Zuschnitt.html und Zuschnitt.csv | Plattenbelegung mit Links zum Einzelteil. X und Y ab linker oberer Plattenecke in mm. Eine Zeile je Rohling. OFFEN bedeutet, dass ein anderes Format erforderlich ist. |
| Bohrungen.csv und T001.dxf usw. | U und V beziehen sich auf das Fertigteil. DXF enthält das Fertigrechteck und Kreise auf getrennten Ebenen je Bohrseite und Tiefe. A liegt auf der positiven, B auf der negativen Dickenachse. Beide sind aus derselben Richtung projiziert. |
| Zukauf.csv | Kaufkorpusse, Beschlagfamilien und offene Positionen. |
| Pruefen.txt und SHA256.txt | Maßkonvention und Prüfpunkte, anschließend Prüfsummen aller Nutzdateien. Bei fehlendem Manifest ist die Mappe unvollständig. |

**Keine Maschinenfreigabe.** Die Ausgabe enthält keine Werkzeugwege. Vor einem realen Fertigungsversuch fehlen unter anderem die genaue Verbindungstechnik, Führung und Beschlagartikel, Frontbefestigung, Toleranzen, Geräteausbrüche, räumliche Kollisionsprüfung der bewegten Fronten und der Betriebssatz der Zielmaschine. Die automatische Küche reserviert die Funktionen innerhalb einer geraden Zeile. Für Eck- und Hängeschränke, freie Konturen und das Zusammenspiel mit den Fachanschlüssen ist weiterer Ausbau nötig.

## Lokale Prüfung

Die [Rust-Tests](../../src/moebel/werkstatt/tests.rs) verwenden synthetische Daten. Bei gesetztem `KIONOV_ENT01_DEMO_DIR` schreiben die Prüffälle vier Mappen in den angegebenen vorhandenen Ordner. [Werkstatt.cjs](Werkstatt.cjs) prüft die Mappen offline mit Playwright, vergleicht den Zuschnitt und die Kastenliste mit dem Entwurf und erzeugt PDF-Dateien und Bildschirmproben. Der frühere Vergleich A bis C verwendet nur die drei Mappen ohne Holzschubkästen.

```powershell
cargo test --locked --offline -p kionov-plan -- werkstatt_
node Test/ENT-01/Werkstatt.cjs --edge "$Mappe"
python Test/ENT-01/Platten.py "$Mappe"
```

`$Mappe` bezeichnet den erzeugten Ordner mit der Datei `Werkstatt.html`. Die [Gegenprobe](Platten.py) verwendet ezdxf 1.4.5 aus der lokalen Prüfumgebung. Sie liest jede DXF-Datei getrennt vom Rust-Generator ein, prüft die Maßeinheit, vergleicht die vier Linien mit der Teileliste und die Bohrkreise samt Seite und Tiefe mit der Bohrliste.

## H1 mit vier Holzschubkästen in M03

Der [Einstiegstest](../../src/moebel/werkstatt/tests.rs) vergleicht den lokalen Dialogauftrag mit der direkt im Rust-Modell konstruierten Zeile. Für die 450-mm-Variante verwendet der untere Kasten die Teile T017 bis T021. Der Boden misst 832 × 450 × 8 mm. Die beiden Seiten messen 450 × 135 × 15 mm. Vorder- und Rückstück messen 802 × 135 × 15 mm. Alle vier Kästen benötigen zusammen 1,4976 m² Birkensperrholz mit 8 mm und 1,442304 m² mit 15 mm ohne Verschnitt.

Die Werkstattmappe mit dem Entwurfsstand `f01415d1ce` enthält vier verlinkte Explosionsansichten, 46 Teile und 56 im Manifest erfasste Dateien. Mit Manifest und zwei PDFs hat das geprüfte ZIP 59 Dateien. In der PDF-Ausgabe von [Werkstatt.cjs](Werkstatt.cjs) sind die vier Kastenblätter auf den Seiten 4 bis 7 der 53-seitigen A4-Mappe. Der Zuschnitt umfasst neun A4-Seiten mit einer Übersicht und acht Plattenblättern. Format, Seitenzahl und die Verweise auf alle 46 Teilnummern wurden nach der Ausgabe geprüft. Die Bohrliste ist in diesem Beispiel leer.

Die Gegenprobe in Edge liest Einbaupositionen, Dicken und Rohmaße für jeden Kasten aus den Ausgabedateien getrennt vom Rust-Generator nach. Sie verfolgt auch den Link von der Explosionsansicht zum Boden. Die vier Werkstattmappen bestanden die Offline-Prüfung bei je fünf Breiten. Der unabhängige DXF-Leser prüfte insgesamt 106 Teile und acht Bohrkreise ohne Reparatur. Die acht Kreise stammen aus dem separaten Unterschrank mit Bodenträgern.

Der lokale Test [fachfolge_h1_kueche_wand_leitung_og](../../src/begleitung/gespraech/folge/tests.rs) arbeitet auf Deutsch und Italienisch im eingerichteten Hanghaus. Der Wandauftrag zwischen Küche und Wohnen erzeugt den 250-mm-Kern mit beidseitig 15 mm Putz, die tragende Planungsabsicht, eine mittige 900-mm-Tür und den Sturzbereich. Die Leitung wechselt von 1,400 m auf 1,860 m. Die Durchbruchsanfrage bleibt offen. Drei Möbel bewegen sich mit der Wand. Der anschließende Küchenauftrag ändert nur eine Zeile. Die gespeicherte Projektdatei enthält nach dem Einlesen dieselben Möbel und Leitungen. Im laufenden Projekt bleiben beim gezielten Zurücknehmen der Küchenänderung die vorherigen Wand- und Leitungsänderungen sowie Zeichnung, Auswahl und Zeichenpunkt im OG erhalten.

Beim separat aufgerufenen Live-Test `kueche_live_astra_holz` bestätigte das im CAD ausgewählte ChatGPT-Konto GPT-6.3 Astra. Planung und Kontrolle lieferten nach rund 4,4 Sekunden dieselbe Änderung. Die 450 mm tiefen Holzschubkästen und vier Fronten in U702 wurden übernommen und gezielt zurückgenommen. Die Live-Probe verwendete synthetischen Text. Die lokalen Tests laufen auch über den Eingang für transkribierte Sätze. Eine akustische Abnahme mit echtem Mikrofon und Lautsprecher steht aus.

## H1 mit Zuschnitt und zwei Küchenvarianten

Nach den Rust-Tests zuerst die drei erzeugten Mappen mit [Werkstatt.cjs](Werkstatt.cjs) und [Platten.py](Platten.py) prüfen. Anschließend kann [Hanghaus.cjs](Hanghaus.cjs) daraus einen eigenständigen lokalen Vergleich erstellen. Die drei Quellordner dürfen in beliebiger Reihenfolge angegeben werden. Der Vergleich ist ein Prüfmittel für die drei synthetischen Referenzentwürfe mit den gespeicherten Prüfsummen. Andere Möbel und abweichende Entwurfsstände weist er zurück.

```powershell
node Test/ENT-01/Werkstatt.cjs --edge "$A" "$B" "$C"
python Test/ENT-01/Platten.py "$A" "$B" "$C"
node Test/ENT-01/Hanghaus.cjs --edge "$NeuerOrdner" "$A" "$B" "$C"
```

In `index.html` führt jede Front zum entsprechenden Einzelteil. Die Materialien sind farblich angenähert. Der freie Platz unter den Korpussen entspricht dem für den Sockel reservierten Bereich. Die Nische ist kein Gerät. Die Werkstattmappen und die beiden PDF-Ausgaben je Variante liegen neben der Einstiegsseite.

| Prüfmodell | Einzelteile | Rohplatten | Bohrungen | Seiten der Teilmappe | Seiten des Zuschnitts |
|---|---:|---:|---:|---:|---:|
| A · H1 mit drei Auszügen in M03 | 25 | 5 | 0 | 27 | 6 |
| B · H1 mit vier Auszügen in M03 und U702 | 26 | 6 | 0 | 28 | 7 |
| C · Unterschrank mit zwei Fachböden | 9 | 3 | 8 | 10 | 4 |

Der Vergleich verwendet das voreingestellte Plattenformat. Das abweichende Dekor in B benötigt 0,681228 m² Rohfläche und 8,708 m Kanten. Für den Bedarf an ganzen Platten macht es einen Unterschied, ob ein passendes Reststück vorhanden ist. Die vier Fronten ersetzen das bisherige Dekor nur an M03. Schubkästen und Beschlagbohrungen sind in A und B offen.

Die drei Mappen wurden offline in Edge bei 390, 720, 900, 1024 und 1440 Pixeln geprüft. Die zusätzliche Übersicht bestand den Test bei fünf Breiten mit 27 Verweisen und einem Klick bis zu Teil T016. Der DXF-Gegenleser erkannte 60 Teile und acht Bohrkreise ohne Reparatur. Im ZIP wurden alle 97 Dateien mit den Originalen und die drei Manifeste mit den enthaltenen Daten verglichen.

## Beispiele vor der Erweiterung um den Zuschnitt vom 16. Dezember 2026

| Prüfmodell | Platten | Bohrungen | Mappe ohne Manifest | A4-Seiten |
|---|---:|---:|---:|---:|
| Küche H1 · 2.700 × 630 × 920 mm | 25 | 0 | 32 Dateien | 27 |
| Unterschrank links · 600 × 600 × 880 mm | 9 | 8 | 16 Dateien | 10 |

Der Unterschrank mit zwei Fachböden hat die Bohrungen an U = 37 und 536 mm sowie V = 248 und 502 mm. Der Test setzt 5 mm Durchmesser und 10 mm Tiefe an. Je vier Bohrungen liegen auf der linken und rechten Innenseite. Die Küche hat keine freigegebenen Geräte- oder Beschlagbohrungen. Beide Beispiele ließen sich in Edge offline bei fünf Breiten prüfen und als PDF ausgeben. Die erste Plattenansicht wurde je Mappe visuell geprüft. Der unabhängige Leser erkannte alle 34 Konturen und acht Bohrkreise in mm ohne Reparaturen.

Die Werkstattvorlagen besitzen kein eigenes Lieferbarkeitsdatum und keine Herstellerfreigabe. Die Quellenauswahl gilt für den dokumentierten Softwarestand. Lokale Mappen, PDFs und ZIP-Dateien gehören zu den Prüfausgaben und bleiben außerhalb des Repositorys.

## Windows-Tests am 16. Dezember 2026

### Gemischte Plattenformate und lokaler Sprachdialog

Für den Rust-Stand `705fc5d` bestanden unter Windows in Debug und Release jeweils 1.146 Tests. Auf CAD entfielen 1.032, auf die drei weiteren Kerne 46, 18 und 50. Von 46 ausgelassenen Sondertests wurde die lokale Sprachprobe separat ausgeführt. Die automatisierte Bedienprobe der Werkstatt lief bei vier Größen. Der echte Einstieg über `KIONOV-Holzschubkaesten.cmd` öffnete ein ansprechbares Fenster mit `--moebel --holzschubkaesten --cpu`. Der reguläre WGPU-Start gelang nicht. Das reale CAD-Fenster und die neuen Auswahllisten wurden nicht visuell abgenommen. Linux und eine physische Fertigung wurden nicht geprüft.

Das Hanghaus mit vier Kästen und Herstellerplatten hat den Entwurfsstand `e449610b19`. Die Werkstattmappe enthält 46 Teile, davon 16 Rahmenteile mit 1,442304 m² Rohfläche und vier Böden mit 1,497600 m². Die 53 A4-Seiten enthalten die vier Explosionsansichten, der Zuschnitt auf neun Seiten belegt acht Rohplatten. Alle Teile fanden Platz. Beide PDF-Dateien und die Mappe wurden nach dem Verpacken im lokalen ZIP mit den 59 Originaldateien verglichen. Das erste Kastenblatt und die WISA-Platte wurden im PDF visuell geprüft.

Mit [Werkstatt.cjs](Werkstatt.cjs) liefen alle fünf Beispielmappen offline in Edge bei fünf Breiten. [Platten.py](Platten.py) las insgesamt 152 Teile und acht Bohrkreise ohne Reparatur ein. Sämtliche Bohrungen stammen aus dem separaten Unterschrank. Im Herstellerbeispiel fehlen weiterhin die Bohrbilder. Die manuelle Materialzuweisung sowie deutscher und italienischer Text führten zur gleichen Konstruktion. Unzulässige Dicken, doppelte Angaben und ein ungültiges zweites Material ließen das Modell unverändert. Die Projektdatei ließ sich mit denselben Möbeln wieder öffnen. Die freie Standardvariante behielt die bisherige Prüfsumme `f01415d1ce`.

Die separate [Sprachprobe](../../src/begleitung/gespraech/kuechenprobe.rs) benötigt die lokalen Stimmen und das lokale Whisper-Modell. Mit `cargo test -p kionov-plan --locked --offline -- kueche_whisper_werkstatt --ignored --nocapture` startet sie ohne Mikrofon, Lautsprecher und Netz. Bei gesetztem `KIONOV_ENT01_AUDIO_DIR` speichert sie die synthetischen Testaufnahmen und die aus den CAD-Ergebnissen erzeugten Antworten im angegebenen Testordner.

| Deutsch | Italiano |
|---|---|
| In der Küche im Erdgeschoss, Modul Nummer drei, vier Holzschubladen. | Cucina al piano terra, modulo numero tre, quattro cassetti in legno. |
| Und dort Kastentiefe fünfundvierzig Zentimeter. | E nello stesso modulo profondità cassetti quarantacinque centimetri. |
| Und dort wie viel Stauraum? | E nello stesso modulo misure interne? |
| Letzte Küchenänderung zurück. | Annulla l'ultima modifica della cucina. |

Im ersten vollständigen Lauf scheiterte die deutsche Rücknahme am Transkript „Letzter Küchenänderung zurück“. Nach Erweiterung des eindeutigen Küchenbefehls gelangen alle acht Schritte. Die Antworten nennen unter anderem die 450 mm Kastentiefe und die 194,0 Liter Innenvolumen. Die Rücknahme stellte den Zustand mit vier Kästen bei 500 mm Tiefe wieder her. Zeichnung, Auswahl und aktueller Zeichenpunkt im OG blieben unverändert. Unter paralleler Build- und Testlast benötigte Whisper rund 12 bis 27 Sekunden pro Satz. Das ist zu langsam für ein flüssiges Gespräch. Die Prüfung umfasst synthetisches Audio mit lokaler Verarbeitung und Rückgabe als WAV. Alltagssprache, Raumgeräusche, die Geräte und Astra mit Audio wurden hier nicht geprüft.

### Vor der Herstellerwahl

Für den Rust-Stand `9c26715` bestanden in Debug und Release jeweils 1.144 Tests. Davon entfielen 1.030 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. 45 Sondertests je Lauf blieben ausgenommen. Die native Bedienprobe wählte M03, Holzschubkästen und Schnitt bei vier Größen. Der echte Einstieg über `KIONOV-Holzschubkaesten.cmd` ergab ein ansprechbares Fenster mit `--moebel --holzschubkaesten --cpu`. Der reguläre WGPU-Start gelang nicht. Das reale CAD-Fenster wurde nicht visuell abgenommen. Linux und eine physische Fertigung wurden nicht geprüft.

### Prüfung vor dem Einbau der Holzschubkästen

Für den Rust-Stand `b1c38f0` bestanden in Debug und Release jeweils 1.141 Tests. Im CAD waren es 1.027, in den drei weiteren Kernen 46, 18 und 50. 44 Sondertests je Lauf blieben ausgenommen. Ein erster paralleler Debug-Build konnte die laufende Prüfdatei nicht ersetzen. Nach deren Umbenennung fanden drei ältere Dateitests ihr eigenes Programm für den Kindprozess nicht. Die drei Einzelprüfungen und der vollständige erneute Lauf mit unverändertem Dateinamen bestanden.

Die separate Live-Probe mit GPT-6.3 Astra und dem im CAD aktiven Konto ergab nach rund 4,7 Sekunden zwei übereinstimmende Antworten. Das synthetische Modul M03 im EG erhielt vier Auszugsfronten in U702. Die restliche Einrichtung und die im OG gezeichnete Wand blieben auch bei der gezielten Rücknahme erhalten. Die deutsche und italienische lokale Folge wurde mit simulierten Texteingaben getestet. Weder Mikrofon noch Audioausgabe gehörten zur Live-Probe.

Die native UI-Prüfung bediente auch **Zuschnitt** an den vier unten angegebenen Größen. Der Einstieg über `KIONOV-Tischlerei.cmd` ergab ein ansprechbares Fenster mit `--moebel --tischlerei --cpu` und dem Glow-Renderer. Der reguläre WGPU-Start gelang in diesem Lauf nicht. Die Offline-Plattenansicht wurde nach der Korrektur der Plattenränder visuell geprüft. Die visuelle Abnahme am realen CAD-Fenster, der native Ordnerdialog, Linux und die Werkstattabnahme bleiben offen.

### Frühere Prüfung

Für den Quellstand `1386cf8` bestanden in Debug und Release jeweils 1.136 Tests im Workspace. Davon entfielen 1.022 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. Pro Lauf waren 43 Tests ignoriert. In der ersten Fassung fehlten Werkstattmöbel in der Variantenzählung. Der korrigierte Test zählt alle Objekte und trennt gleiche Außenmaße mit verschiedener Konstruktion.

Der Oberflächentest bediente die native App mit simulierten Klicks bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 620. Der Start über `KIONOV-Tischlerei.cmd` ergab ein ansprechbares Fenster mit `--moebel --tischlerei`. Die Offline-Roadmap bestand die Prüfung in Edge bei fünf Breiten. Nicht geprüft wurden die visuelle Darstellung des echten CAD-Fensters, der native Ordnerdialog, Linux, eine physische Maschine und ein gefertigtes Möbel.
