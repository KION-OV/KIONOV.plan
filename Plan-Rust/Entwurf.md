# KIONOV CAD NG · Vom Entwurf zum Bauanschluss

Öffne im Einstieg „Haus am Hof“. Wähle die drei Wände 1, 2 und 4 mit ihren Fenstern für die Gruppenübung. Die [Roadmap](Roadmap.html) und ihre [Arbeitsdatei](Roadmap.md) führen den aktuellen Stand, alle Arbeitspakete und die Reihenfolge der nächsten Schritte. Die einzelnen Gewerke arbeiten mit denselben Geschossen und Bauteilen.

**Was die KI für eine Auswahl entscheiden darf**

Das Modell erhält den eingegebenen Auftrag und die Zahl der betroffenen Objekte. Seine Antwort enthält eine Aktion und zwei relative Abstände in Metern. Die Anwendung akzeptiert nur Verschieben oder Kopieren. Unklare Antworten, zusätzliche Felder, ein leerer Versatz sowie nachträglich geänderte Auswahl oder Geometrie verhindern die Übernahme des Vorschlags. Die Vorschau und alle geometrischen Prüfungen sind bei direkter Eingabe und beim Agenten identisch. Eine plausible, aber falsch verstandene Richtung bleibt möglich. Deshalb zeigt die Anwendung sowohl die Richtung im Plan als auch die Zahlen und wartet auf eine Entscheidung.

**Wie ein Fenster seine Identität behält**

Beim Verschieben wandert das Fenster mit der Wand. Die bestehende Detailzuordnung bleibt erhalten. Kopieren erzeugt ein neues Paar mit eigenen Kennungen und übernimmt vorhandene Detailwerte. Eine aktive Auswahl oder Vorschau ändert das Projekt erst mit der Übernahme. Änderungen können die bestehende Detailprüfung anstoßen. Ein alter Detailvorschlag darf nicht für ein neu eingesetztes, gleich aussehendes Fenster mit derselben lokalen Nummer freigegeben werden.

Das Projektformat 1 führt je Objekt den lokalen Verweis, den Typ und einen dauerhaften Schlüssel. Die Projektkennung bildet den gemeinsamen Namensraum. Alte IFC-Schlüssel bleiben bei der Migration erhalten. Eine Neuanlage erhält einen eigenen Schlüssel, auch nach Rücknahme und erneuter Bearbeitung. Die Ebenenreihenfolge bleibt in dieser Stufe fest. Es gibt je Ebene eine Platte, Treppen verbinden benachbarte Ebenen. Das spätere Einfügen mittlerer Geschosse erfordert in BIM-05 eine explizite Neuzuordnung der lokalen Verweise.

Raumkennungen leiten sich aus Geschoss und Begrenzungswänden ab. Ein geänderter Raumzuschnitt kann daher eine neue Kennung ergeben. Das Verfahren braucht für Raumteilungen und Zusammenlegungen noch eine fachliche Entscheidung. Die Projektdatei hält frühere Prüfnotizen separat von den gültigen Objektverweisen. Die Löschvorschau weist auf den Verlust betroffener Einträge hin.

**Ein Pilot mit zwei Büros**

Für den ersten Praxistest würde ich ein deutschsprachiges und ein italienischsprachiges Büro dasselbe synthetische Haus bearbeiten lassen. Ein Büro korrigiert die Tür T-15, begründet die Entscheidung zu F-23 und gibt beide Geschosse einmal auf Deutsch und einmal auf Italienisch aus. Das zweite Büro öffnet die IFC-Dateien im gewohnten Fremdprogramm. Gemeinsam kontrollieren beide Büros Geschosshöhen, Türen, Treppenloch, Flächen und Bauteilkennungen. Ein ausgedruckter 2-m-Balken muss bei 1:50 genau 40 mm messen.

Der Pilot ist bestanden, wenn sich beide Pläne bei 100 % maßhaltig drucken lassen, die geänderten Mengen stimmen und das andere Büro die Geometrie ohne manuelle Reparatur übernehmen kann. Dazu die Arbeit einmal mit Direkteingabe, einmal mit der lokalen KI vorbereiten und inklusive Kontrolle stoppen. Offen bleibt besonders, ob Objektkennungen bei Modellumbauten, Kopien und Geschosswechseln ausreichend stabil bleiben.

Für den weiteren Ausbau würde ich zuerst einen nachvollziehbaren Vergleich von Geometrie und Eigenschaften sowie editierbare Raumbezeichnungen ergänzen. Nationale Regeln brauchen pro Land eine geprüfte Quelle, Gültigkeitsbereich, Versionsstand und fachliche Abnahme. Die heutigen frei gesetzten Projektziele sind ein eigener Arbeitsschritt.

**Eine durchgehende Höhenkette**

Die Oberkante des fertigen Bodens im EG bildet den Nullpunkt. Die nächste Bezugshöhe ergibt sich aus der lichten Höhe darunter, der tragenden Decke und ihrem Bodenaufbau. Im Beispiel ergeben 3,00 m Raumhöhe, 220 mm Beton und 110 mm Aufbau genau +3,330 m. Eine neue Raumhöhe verschiebt die Unterkante der Decke. Wände, die bis dorthin reichen, folgen ihr. Eine halbhohe Wand behält ihre eigene Höhe. Eine Änderung, bei der ein Fenster aus seiner Wand ragen würde, wird abgewiesen.

Der Deckenrand D05 gehört zur Geschossplatte. Die Vorschau zeigt deshalb auch die Wirkung auf die darüberliegenden Bezugshöhen. Die KI erhält den betroffenen Anschluss mit Objektkennung, Höhenbezug und Schichten. Für den kurzen Versuch in der 3D-Ansicht gibt die App die Zielmaße ausdrücklich vor. Der Agent setzt sie in einen strukturierten Änderungsvorschlag um. Die Rechenarbeit für Kontur, Höhen und Folgeänderungen übernimmt Rust. Eine eigenständige konstruktive Bemessung wäre ein wesentlich weitergehender Auftrag. Im Detailfenster kann der Planer den Auftrag selbst formulieren oder direkt zeichnen.

Beim Wechsel der Ebene bleibt jede Bauteilkennung eindeutig. Eine Kopie des oberen Grundrisses bekommt neue Kennungen, einschließlich der Wandbezüge für Fenster und Türen. Eine verschobene Wand verändert die Plattenkante nur auf ausdrücklichen Wunsch. So bleibt ein eigens gezeichneter Überstand erhalten. Ein bereits vorbereiteter Auftrag verliert seine Gültigkeit, wenn seine Bezugshöhe oder Platte inzwischen geändert wurde.

**Vom Schnitt bis zur Entscheidung**  
Die endliche Schnittlinie trifft die echten Wandrechtecke. Der Zeichenkern ermittelt pro Strecke, ob sie durch Vollwand, Öffnung oder Raum läuft. Schräg angeschnittene Wände zeigen die längere Strecke durch ihre Schichten. Die Maßkette wird für jeden Modellstand neu berechnet. Der Punkt an der Brüstung verschiebt das Fenster, der Punkt am Sturz ändert seine Höhe. Beide Werkzeuge verwenden denselben Änderungsbefehl wie der Grundriss.

Für den gemeinsamen Auftrag „60 mm Überstand und 6° Gefälle“ ermittelt die App die bearbeitbaren Anschlüsse im Schnitt. Fenster 19 und 24 bekommen getrennte Aufträge mit ihrer jeweiligen Bezugswand, Geometrie, aktuellem Aufbau und Schnittkoordinaten. Ein Auftrag in der Warteliste behält seinen Bauteilbezug, auch wenn die planende Person die Schnittlinie verschiebt. Ändert sich die zugehörige Wandgruppe, muss der Vorschlag neu berechnet werden. Das gemeinsame Schnittblatt enthält den übernommenen Stand und die ausdrücklich gekennzeichneten Vorlagen.

**Wenn die KI parallel arbeitet**  
Die KI kennt bei einem Detailauftrag die Kennung, Geometrie und aktuellen Parameter der Baugruppe. Sie schlägt strukturierte Änderungen vor und benennt einen offenen Prüfpunkt. Die fünf Schnitte entstehen aus Zeichenregeln des Rust-Kerns. Das Modell erfindet keine frei ausführbaren Befehle. Die Änderungsliste ergibt sich aus den tatsächlichen Werten im Entwurf. Nach einer Korrektur bleiben der ursprüngliche KI-Vorschlag und die von Hand geänderten Werte im Verlauf unterscheidbar.

Ein Beispiel für die Auswirkung auf andere Planinhalte ist der Wechsel von 160 auf 180 mm Dämmung. Bei unveränderten übrigen Schichten wächst die Gesamtwand von 360 auf 380 mm. Die Achse bleibt stehen. Das Detail zeigt vor der Übernahme die neue Dicke, die betroffenen Öffnungen und bei eindeutig zuordenbaren Innenflächen die Änderung der angrenzenden Räume. Das Beispiel lässt sich ohne KI über das Maß in der Zeichnung ausprobieren.

**Wie tief reicht die Prüfung?**

Für den Höhenunterschied der Fensterbank nutzt die Anwendung die Geometrie der Zeichnung. Die waagerechte Strecke ist die Summe aus Rahmeneinrückung und Überstand. Die Multiplikation mit dem Tangens der Neigung ergibt den Höhenunterschied. Die Prüfung berechnet das Ergebnis bei jeder Korrektur neu. Im Verlauf bleibt der Stand nach der Übernahme nachvollziehbar. Beim Wandfuß werden entsprechend die Schichten des Bodenaufbaus summiert und die Unterkante der Platte ausgewiesen.

Der erste Versuch zeigte eine Schwäche der Modellantwort. Als Prüfpunkt wiederholte sie die Eingabegrenzen der Zeichenwerkzeuge. Diese Grenzen sind keine fachlichen Belege. Die neue Anweisung fordert eine offene Frage zum Zusammenspiel zweier Bauteile. Bei erkannten Floskeln über Wertebereiche zeigt die Anwendung eine als Vorlage gekennzeichnete Anschlussfrage. Eine solche Frage ersetzt keine technische Prüfung.

**Produktentscheidung**  
KIONOV.plan soll ein Zeichenprogramm sein, das sich auf Wunsch beauftragen lässt. Das wichtigste Ergebnis eines KI-Auftrags ist ein Bauteil, dessen Maße, Lage und Beziehungen man unmittelbar mit den üblichen Zeichenwerkzeugen verändern kann. Die einfachste Probe dafür ist eine Wand, die der Mensch zeichnet. Die KI setzt ein Fenster ein. Der Mensch ändert die Breite und verschiebt anschließend die Wand. Eine einzige Zeichnung muss alle vier Schritte tragen.

## Was aus Forma in den Entwurf einfließt

Für die Referenz „Forma“ habe ich zwei naheliegende Projekte betrachtet. Die Oberfläche, die Zeichnung und der Code dieses Prototyps sind eigenständig.

| Bezug | Idee | Entscheidung für KIONOV.plan |
| --- | --- | --- |
| [Autodesk Forma](https://www.autodesk.com/products/forma/product-details) | Gebäude aus einer frühen Skizze entwickeln und Varianten untersuchen | Kurzer Weg vom ersten Punkt zum räumlich überprüfbaren Entwurf. Wandzüge, direkt gezeichnete Räume und eine jederzeit sichtbare Gebäudeperspektive. |
| [Forma Building Design](https://blogs.autodesk.com/forma/2026/04/07/introduction-to-forma-building-design/) | Einen Entwurf in zusammengehörigen Ansichten bearbeiten | Grundriss, Gebäudeschnitt, Raumbild und fünf vordefinierte Details greifen auf gemeinsame Bauteile zu. |
| [Sculta, vormals Forma](https://github.com/wrong-nebula/sculta) | Objekte gezielt ansprechen und Änderungen mit strukturierten Befehlen erzeugen | Stabile Kennungen im Dokument, typisierte Rust-Befehle, prüfbare Änderungen und ein rücknehmbarer Planstand. Die KI darf nur bekannte Zeichenoperationen vorschlagen. |

## Ein Auftrag, zwei gleichwertige Wege

| Arbeit | Direkt am Plan | Mit Agent |
| --- | --- | --- |
| Deckenaufbau ändern | In D05 die Trittschalldämmung auf 40 mm setzen und die Höhen prüfen. | Eine Variante zum Deckenrand im 1. OG anfordern, 65 mm Estrich auf 60 mm korrigieren und die Folgen für alle höheren Ebenen prüfen. |
| Außenwände aufziehen | R, Startpunkt, `6;4`, Enter | „Zeichne vier Wände für einen Raum von 6 × 4 m Achsmaß. Linke obere Ecke bei 0 und 0.“ |
| Fenster einsetzen | F, Breite, Fangpunkt Mitte | Wand auswählen. „Setze mittig ein zwei Meter breites Fenster mit 90 cm Brüstung und 1,50 m Höhe.“ |
| Raum verändern | V, Wand ziehen oder Endpunkt verändern | „Verschiebe die gewählte Wand um 40 cm nach oben.“ Die Vorschau zeigt auch die mitgezogenen Anschlüsse. |
| Leuchte verschieben | Symbol ziehen oder Koordinaten setzen | „Verschiebe die gewählte Leuchte um 40 cm nach rechts.“ |

Die Formulierungen sind Auftragsbeispiele. Das Fenster und die Verschiebung wurden tatsächlich mit einem lokalen Modell erprobt. Eine plausible Formulierung garantiert kein richtiges Resultat. Wer eine Position bereits vor Augen hat, ist mit dem Mausgriff oft schneller. Den größeren Vorteil der KI erwarte ich bei einer Folge abhängiger Änderungen. Das ist im Pilot zu messen.

## Fachlicher Kern

Ein Dokument enthält Wände, Öffnungen und weitere Objekte mit Kennung, Geometrie in Metern und Eigenschaften. Ein Fenster benennt seine Wand. Die Wand kennt keine eigene Kopie des Fensters. Grundriss und 3D verwenden diese Beziehung. Die Bauteile bleiben nach einer KI-Änderung einzeln greifbar.

Der Agent kann `add`, `set`, `move` und `delete` vorschlagen. Im Auswahlmodus sieht er das Objekt und gegebenenfalls die zugehörige Wandgruppe. Die Anwendung löst lokale Kennungen im Gesamtplan auf. Erst der Zeichenkern ergänzt die direkten Wandanschlüsse, sofern aktiviert. Dann prüft er den resultierenden Plan. Alle Folgewirkungen erscheinen in der Änderungsliste. Das Modell hat keinen Zugriff auf die Dateifunktionen.

**Beispiel für einen prüfbaren Auftrag**  
Eingabe ist die 8 m lange Wand 1 zwischen (0, 0) und (8, 0). Ein Fenster von 2 m Breite erhält die Endpunkte (3, 0) und (5, 0), 0,90 m Brüstung und 1,50 m Höhe. Erwartet werden 36 unveränderte Bestandsobjekte und genau ein neues Fenster. Ein Mensch prüft unter anderem Lage, gewünschte Ansicht und Kollisionen im Gesamtkontext. Eine Prüfung der Tragfähigkeit findet hier nicht statt.

## Wie daraus eine integrale Planung wird

1. **Treppen weiterentwickeln.** Die gerade Treppe und ihre Öffnung sind im Modell. Als Nächstes sollen zwei Läufe mit gemeinsamem Podest, der Anschluss an den fertigen Boden, das Geländer und die räumliche Prüfung entlang der Lauflinie zusammenwirken. Danach folgen geneigte Dächer und freie Aussparungen.
2. **Offener Austausch.** IFC4-Ausgabe, Vergleich von Kennungen und Klassen, geometrische 3D-Referenz und Übernahme einzelner rechteckiger Vollwände sind vorhanden. Die nächsten Schritte sind unabhängige Referenzmodelle, überprüfbare Lagebezüge und der Änderungsvergleich. Eine Freiform aus Blender sollte als referenzierte Geometrie mit Herkunft, Maßstab und Einfügepunkt geführt werden.
3. **Gewerke im selben Modell.** An der vorhandenen Leuchte Stromkreis und Anschluss ergänzen. Aus einem Luftauslass einen Strang mit Systemzuordnung, Anschlusspunkten, Höhen und Durchbrüchen machen. Die Oberfläche zeigt jeweils nur die Werkzeuge des gewählten Gewerks. Simulationen folgen, sobald die benötigten Randbedingungen sauber erfasst sind.
4. **Ausführung und Baustelle.** Einen freigegebenen Modellstand als Planblatt bereitstellen. Auf der Baustelle am selben Bauteil einen Befund erfassen und dem Tagesbericht oder Protokoll zuordnen. Das ältere Baustellenkonzept (`../Integral/Start.html`, lokal) bleibt ein eigener Entwurf. Zwischen den Prototypen fließen keine Daten.

**Projektgrenze**  
Core bleibt die Quelle für Kunde, Projekt, Rechte und Dokumentbezug. Plan würde später einen geprüften Modellstand, Planblätter und einen Änderungsnachweis zurückgeben. Die mögliche Rolle von GRAT wäre die Beauftragung auf genau diesem Stand. Hier läuft alles lokal mit einem synthetischen Beispiel. Es gibt keine technische Integration.

## Pilot mit drei Planerinnen und Planern

**Treppe und Deckenöffnung**

Zuerst sollen die Teilnehmenden die Laufbreite direkt ändern. Danach geben sie 19 Steigungen und ein eigenes Ziel von 2,10 m für das freie Maß vor. Einmal erledigen sie dies über die Maßfelder und einmal mit einem gesprochenen Auftrag. Sie vergleichen die Flächen im oberen Grundriss und die lichte Strecke im Schnitt. Die zweite Person muss am gespeicherten Stand erkennen können, welche Breite von Hand korrigiert wurde.

Für die KI ist die Aufgabe bewusst begrenzt. Sie überträgt die Absicht aus dem Text in Steigungszahl und Zielmaß und benennt einen offenen Anschluss. Die Anwendung berechnet aus dem Höhenunterschied die Steigung und aus der festen Lauflänge den Auftritt. Sie sucht dann die größte Zahl überdeckter Auftritte, bei der das Zielmaß erhalten bleibt. Das verkleinert die Öffnung innerhalb des Stufenrasters. Die Öffnung endet am Austritt und geht auf beiden Seiten um die gewählte Zugabe über den Lauf hinaus. Im oberen Geschoss sinkt die Betonmenge um Öffnungsfläche mal Plattendicke. Auch die geometrische Raumfläche verliert diesen Ausschnitt. Die benötigte Grundfläche der Treppe im unteren Raum ist separat zu bewerten.

**Aufgabe am Gesamtmodell**

Die drei Personen erhöhen das EG um 15 cm und ändern den Aufbau der Geschossdecke einmal direkt und einmal mit einem vorbereiteten KI-Entwurf. Während die KI arbeitet, ergänzen sie eine unabhängige Linie im EG. Eine zweite Person öffnet den gespeicherten Stand und nennt die Höhe des Bodens im OG, die Dachoberkante und den endgültigen Estrichaufbau. Erwartet werden +3,485 m, +6,435 m und 60 mm Estrich bei weiterhin sichtbarer Linie. Wer den Agenten ablehnt, muss sicher erkennen können, dass die vorab bestätigten 15 cm bestehen bleiben.

Die wichtigste Beobachtung ist, ob eine Person den Unterschied zwischen einer lokalen Wandänderung und einer Änderung der ganzen Geschossplatte vor der Freigabe erkennt. Bei einer einzigen Schicht ist die direkte Eingabe voraussichtlich schneller. Den größeren Zeitgewinn erwarte ich bei einer Gruppe voneinander abhängiger Detailänderungen. Die Pilotaufgabe soll diese Vermutung prüfen.

**Aufgabe am Gebäudeschnitt**  
Die Planerin hebt die Brüstung von Fenster 19 auf 1,05 m an. Die Oberkante muss bei unveränderter Öffnungshöhe anschließend auf 2,55 m liegen. Fenster 24 bleibt unverändert. Dann gibt sie einen gemeinsamen Auftrag für die beiden Fensterbänke, ergänzt während der Bearbeitung eine Linie im Grundriss und korrigiert nur den ersten Vorschlag auf 65 mm. Beim zweiten Fenster entscheidet sie sich für den Bestand. Zum Abschluss kontrolliert eine zweite Person das gespeicherte Projekt und das Schnittblatt ohne mündliche Hinweise. Kann sie für jedes Fenster erkennen, was übernommen wurde und welcher Stand lediglich als Vorlage eingezeichnet ist?

Das ist ein Test für die Verlässlichkeit des Arbeitsablaufs. Die Maße stammen aus dem synthetischen Beispiel. Ob ein vorgeschlagener Anschluss konstruktiv geeignet ist, muss separat beurteilt werden.

**Aufgabe im Grundriss**

Jede Person beginnt ohne Schulung mit einem leeren Blatt. Zuerst entsteht ein kleiner Grundriss mit Tür, Fenster und Trennwand. Dann folgt dieselbe Änderungsaufgabe einmal manuell und einmal per KI. Die Reihenfolge wechselt zwischen den Personen. Die Aufgabe endet erst, wenn der Plan vollständig überprüft wurde. Eine abschließende Handkorrektur am KI-Ergebnis ist Pflicht.

Erheben würde ich die Zeit bis zur ersten korrekten Wand, die Gesamtzeit einschließlich lokaler Modelllaufzeit, die Zahl der nötigen Korrekturen und die Frage, ob jemand im Ergebnis noch einmal von vorn anfangen musste. Für den nächsten Schritt sollten alle drei Personen selbstständig zeichnen und die KI-Änderung rückgängig machen können. Den weiteren Ausbau des Agenten würde ich an einen messbaren Zeitvorteil bei einer Aufgabe mit mehreren Bauteilen knüpfen. Ein verlässlicher lokaler Direktbetrieb hat Vorrang.
