# ENT-03 · Von der Handskizze zum bearbeitbaren Entwurf

**Stand 31.12.2026 · In Prüfung.** Für eine Vorstudie genügt eine Raumzeichnung oder ein Grundriss mit einem verlässlichen Bezugsmaß. PLAN erzeugt daraus Wände, Öffnungen und Räume, die sich nach der Übernahme einzeln bearbeiten lassen. Für das Aufmaß aus mehreren Fotos, Videos und Laserscans dient KIONOV.survey.

## Direkt beginnen

Ziehe eine einzelne PNG- oder JPEG-Datei auf die lokale Verknüpfung **PLAN - Einzelraum** oder **PLAN - Gebäude**. Ohne Bild öffnet ein Doppelklick ein leeres Blatt zum Zeichnen. Die Verknüpfungen gehören zum lokalen Windows-Prüfpaket. Eine bestehende PLAN-Installation und die Dateizuordnungen unter Windows bleiben unverändert.

Der entsprechende Aufruf aus dem Ordner der Anwendung funktioniert mit oder ohne Bildpfad. Die maximal zulässige Bildgröße beträgt 20 MiB. Leerzeichen im Pfad sind mit Anführungszeichen möglich.

```text
kionov-plan.exe --handskizze --einzelraum "Küche Erdgeschoss.jpg"
kionov-plan.exe --handskizze "Haus.png"
```

Der Bildleser öffnet die gewählte Datei im Hintergrund. Bei einer Vorlage ohne erkennbare Kontur bleibt das Bild zum Nachzeichnen im Fenster. Ein zweites Blatt kann anschließend im Entwurfsstudio gewählt werden. Mehrere gleichzeitig übergebene Bilder werden zurückgewiesen. Vor dem Übernehmen entstehen keine Bauteile im Projekt.

## Ein Zimmer zeichnen oder fotografieren

1. **Datei → Handskizze** oder **Strg+K → Handskizze** öffnen. Im Entwurfsstudio ist derselbe Befehl verfügbar. Für den direkten Start gibt es `--handskizze`. **Einzelraum** wählen.
2. Mit Stift oder Maus zeichnen, die Ecken nacheinander setzen oder eine lokale PNG- oder JPEG-Datei ablegen. Ein Smartphonefoto wird anhand seiner gespeicherten Drehung aufgerichtet. Den Raum bei mehreren Zeichnungen auf demselben Blatt durch Anklicken oder über einen Ausschnitt wählen.
3. Bei einem schrägen Foto die vier Blattecken im Uhrzeigersinn ab links oben markieren. Das Seitenverhältnis der fotografierten Fläche angeben, falls bekannt. Die perspektivische Korrektur setzt eine ebene Zeichnung voraus. Eine räumliche Ansicht des Zimmers ist dafür ungeeignet.
4. Über **Wände vorschlagen** die Striche auswerten. Bei schwacher Zeichnung **Bleistift verstärken** einschalten. Das verändert nur die Darstellung. Alternativ die Ecken grob setzen und mit **Linien an meinen Ecken suchen** an einzelne Striche anpassen. **Blasse Wandachsen suchen** nutzt Paare paralleler Striche. Einzelne grüne Eckpunkte vor der Übernahme abwählen, wenn sie nicht zur Zeichnung passen.
5. Zwei Punkte eines bekannten Maßes angeben. Für Innenkanten **Lichte Raummaße** wählen, damit PLAN die Wandachsen um die halbe Wandstärke nach außen versetzt. Ein zweites, unabhängiges Maß quer zur ersten Strecke zeigt eine Verzerrung. Die Korrektur erst übernehmen, wenn die Bezugspunkte stimmen. Die Breite einer Tür nur dann als Bezug verwenden, wenn ihre Breite bekannt ist oder die Annahme bewusst gekennzeichnet wird.
6. Ist der Raum rechteckig, die vier Ecken setzen und bei Bedarf **Rechteck aus vier Ecken …** wählen. Die erste Ecke und die Richtung von Wand 1 bleiben fest. Breite und Tiefe eingeben. Die grüne Vorschau zeigt die beabsichtigte Änderung samt größter Verschiebung. Innenwände und Öffnungsmitten folgen den Wandachsen. **Rechteck verwenden** übernimmt die Änderung in die Skizze. **Skizze behalten** verwirft sie. Eine fixierte Kontur oder ungeklärte Öffnungen vorher prüfen.
7. In der Vorschau die Kontur, Wandstärken und Öffnungen prüfen. Für ein Fenster Breite, Höhe und Brüstung bestimmen. Bei Türen lassen sich Bandseite und Öffnungsrichtung umkehren. Unklare Lücken einzeln beurteilen. Ein orange markierter Bereich erzeugt keine ungeprüfte Tür.
8. Einen Raumnamen, bei Bedarf eine Sollfläche und die gewünschte Einrichtung angeben. Mit **Entwurf prüfen** die Vorschau aufrufen. Bei Bedarf **3D-Vorschau** einschalten. **Ins Modell übernehmen** ergänzt alle Bauteile in einem Arbeitsschritt. Mit Strg+Z und Strg+Y lassen sich Skizzenschritte vor und nach einer Korrektur vergleichen. Das Projekt enthält nach der Übernahme die Zeichnung als Vorlage, die sich im Projektbaum unter **GEBÄUDE** ausblenden lässt. Die eigentliche Geometrie bleibt separat editierbar.

## Ein Zimmer mit Rücksprung bemaßen

Bei einem L-förmigen Raum genügen oft die Teilmaße auf dem Blatt. Die **Maßketten** lassen sich auch vor dem ersten Bezugsmaß eingeben. Die Wände sollen ungefähr parallel zu den Blatträndern verlaufen. Szene und Geschoss können im Projekt gedreht sein.

1. Den Raum mit **Einzelraum** und **Lichte Raummaße** öffnen. Bei einem Gebäude die Maße auf den Wandachsen verwenden. Ecken setzen oder **Wände vorschlagen** wählen. Kleine Abstände an einer Ecke kann PLAN ausgleichen. Eine markierte Unterbrechung auf einer Wand zuerst prüfen und zuordnen.
2. **Maßketten eingeben …** öffnen. Auf dem Blatt markiert X die Abschnitte von links nach rechts. Y läuft von oben nach unten. Jeder Rücksprung ergibt einen zusätzlichen Abschnitt in seiner Richtung. Die Reihenfolge beginnt unabhängig von der ersten gezeichneten Ecke am jeweiligen Blattrand.
3. Die Einheit für beide Eingaben wählen. Unbekannte Maße ausdrücklich **als Annahme kennzeichnen**. Bei einer Vorlage ohne Bezugsmaß bleiben Einheit und Werte zunächst leer. Bei einer kalibrierten Vorlage sind die vorgeschlagenen Zahlen aus der Zeichnung abgeleitet. Bereits eingegebene Zahlen werden beim Wechsel der Einheit in der neu gewählten Einheit gelesen.
4. Eine Kette kann etwa `1,20 + 1,00 = 2,20` lauten. Das Gesamtmaß hinter `=` ist freiwillig. Ist genau ein Teilmaß unbekannt, ersetzt es ein `?`, zum Beispiel `1,20 + ? = 2,20`. In diesem Fall ist die Summe erforderlich. Die zweite Kette kann etwa `0,50 + 0,60` lauten. Dezimalkomma und Dezimalpunkt funktionieren. Die Reihenfolge richtet sich nach dem Verlauf des gezeichneten Raums.
5. Die beiden Summen, die tatsächlich berechnete Raumfläche und die größte Verschiebung der Ecken vergleichen. Die grüne Linie zeigt den Vorschlag. Die erste Ecke bleibt an derselben Stelle. Die Bearbeitung verändert das Originalbild nicht. Bei einer noch unkalibrierten Skizze bestimmen die beiden Gesamtmaße den Abgleich von Breite und Tiefe.
6. **Skizze behalten** verwirft den Vorschlag. **Maßketten verwenden** übernimmt ihn als einen rücknehmbaren Skizzenschritt. Öffnungen und Innenanschlüsse kontrollieren. Anschließend wie gewohnt **Entwurf prüfen** und bei Zustimmung **Ins Modell übernehmen**.

Die Eingabe wertet die von Hand übertragenen Maße aus. In der Vorlage sichtbare Ziffern sind keine automatisch gelesenen Längen. Bei einer absichtlich schrägen Außenkante die freie Kontur und ein gesondertes Bezugsmaß verwenden.

## Ein Gebäude aus der Hülle entwickeln

Für **Gebäude** den Grundriss ausrichten, das Zielgeschoss wählen und die Lage auf dem Grundstück prüfen. Bei einem Anbau kann Wand 1 an einer vorhandenen Wand liegen. Bei gleichen Raumnamen zählt für den Vergleich der Aufteilungen die Position der Raumbeschriftung. Die Kopfleiste nennt die Summe über das ganze Geschoss. Gemeinsam genutzte Wände und bereits passende Öffnungen bleiben erhalten. Widersprüche bei den Maßen verhindern die Übernahme.

**Außenkontur und ihre Öffnungen fixieren** schützt die Fassade. Unter **Innen aufteilen** zum Beispiel `Küche 11 m², Bad 6 m², Wohnen` eingeben. Räume ohne Flächenangabe teilen sich den Rest. Für eine Verbindung durch Innentüren die Breite im Eingabefeld prüfen. Die gezeichnete Öffnungsbreite allein belegt noch keine lichte Durchgangsbreite am fertigen Bauteil. Eine neue Aufteilung mit anderen Zielen erfordert die ausdrückliche Auswahl zum Ersetzen des Innenausbaus in der Skizze.

Für die automatische Aufteilung zwei bis acht Räume nennen. **Frei anordnen** vergleicht Reihen und abgewinkelte Raumgruppen. Bis zu drei Aufteilungen lassen sich direkt umschalten. Gemessen werden die tatsächlich entstandenen Innenflächen. Abweichungen zur Vorgabe bleiben sichtbar. Die Auswahl berücksichtigt auch die Proportionen, die Wege vom Eingang und die vorhandenen Fenster. Die Reihenfolge der eingegebenen Räume darf sich dabei ändern. Für eine feste Reihenfolge **Von links** oder **Von oben** wählen.

Steht der Eingang fest, bei einer rechteckigen Hülle die **Diele** oder den **Flur** mit in die Raumliste aufnehmen. **Räume durch Türen verbinden** aktivieren. Dann kann PLAN die Zimmer auf zwei Seiten des Flurs anordnen. Das Raumbuch zeigt über **Wege über Türen** die tatsächlich erzeugten Verbindungen. Bei enger Fassade auch die angebotenen Varianten mit versetzter Trennwand und einem Nebenraum in der Ecke des größeren Zimmers prüfen.

- Bei neuen Innentüren berücksichtigt PLAN die Flügelbreite beidseits der Wand. Der Platzbedarf wird mit umschließenden Rechtecken konservativ abgeschätzt. PLAN kann eine Tür entlang eines freien Wandabschnitts verschieben. Nicht jede mögliche Raumaufteilung oder jeder Anschlag wird durchsucht.
- Ein Zugang über Türen beschreibt die Verbindung auf diesem Geschoss. Bei einem Gebäudeteil können Außentüren fehlen. Fluchtwege, Treppen, freie Durchgänge, Mobiliar und Barrierefreiheit separat beurteilen.
- Die Tiefe vor einem Fenster wird durch dessen Mitte, senkrecht zur Wand, zwischen den Innenkanten ermittelt. Bei einer L-Form zählt nur das anliegende Teilstück. Unter 60 cm erscheint ein Hinweis für den Entwurf. Die Grenze ist eine Planungshilfe. Die Zuordnung eines Fensters zum Raum prüft weder Tageslichtversorgung noch Lüftung.
- Die Einrichtung erfolgt auf Wunsch für benannte Räume oder für einzelne Möbel aus dem Katalog. Die Zuordnung zum Raum, die Wege und die tatsächlichen Stellflächen prüfen. Eine erneute Berechnung soll die Ausstattung nicht doppelt anlegen.

Für ein neues Haus im leeren Projekt Geschosse, Höhen und Dachform festlegen. Das gezeichnete Geschoss bleibt das Erdgeschoss, auch wenn ein Keller darunter entsteht. Abgeleitete Geschosse vor der Weiterarbeit kontrollieren. Das Satteldach verwendet einen an der Gebäudeausrichtung orientierten rechteckigen Rahmen. Bei einspringenden Fassaden Dachränder und Überstände separat prüfen. Bei zwei nur punktweise verbundenen Flügeln beide Teile auf derselben Vorlage nacheinander wählen. Das Bild, der Maßstab, die Drehung und der Versatz bleiben erhalten.

### Eine fehlende Verbindung ergänzen

Im Modus **Gebäude** in der Vorschau **Raumflächen in m² → Wege über Türen** prüfen. Wenn ein Teil der Räume über den Eingang erreichbar ist und ein anderer Teil getrennt bleibt, bietet PLAN bei gezeichneten Innenwänden **Innentür vorschlagen …** an.

1. In **Innentür ergänzen** die gewünschte **Türbreite in m** prüfen. Nach einer Änderung **Türorte neu prüfen** wählen.
2. Mit **Vorige** und **Nächste** die grün eingezeichneten Positionen vergleichen. Angezeigt werden die beiden Räume, die Zahl zusätzlich erreichbarer Räume und der längste neue Weg. Die Eingangstür zählt mit.
3. Das Blatt mit dem Vorschlag vergleichen. Eine fehlende Öffnung kann Absicht sein. **Zurück zur Vorschau** belässt die Zeichnung unverändert. **Tür in Skizze setzen** trägt die gewählte Verbindung in den Entwurf ein. Danach Skizze und Einrichtung prüfen und das Ergebnis separat in das Projekt übernehmen.

Die Tür ist ein neuer Entwurfsvorschlag. Die ursprüngliche Zeichnung bleibt im Hintergrund erhalten. Die Vorschau verwirft bei einer Änderung bereits angeordnete Möbel. Für den Entwurf Position, Öffnungsrichtung, Platz, Nutzung und Wege am realen Grundriss kontrollieren. Wurde der Maßstab angenommen, muss vor der Ausführung ein verlässliches Maß vorliegen.

## Den KI-Agenten verwenden

Beispiele für einen Entwurfswunsch sind „Die Küche soll jetzt vierzehn Quadratmeter haben und das Bad acht. Lass die Fenster, wo sie sind.“ und „Im Büro brauche ich nur ein Regal.“ Das Sprachmodell erhält in diesem Eingabeweg den Wunschtext. Die Zuordnung zu Räumen, das Prüfen der Eingaben und das Entwerfen erfolgen in PLAN. Bei Mehrdeutigkeit die betreffende Nummer oder den Namen präzisieren. Die geänderten Vorgaben kontrollieren und die Aufteilung oder die Vorschau ausdrücklich anfordern. Ein zwischenzeitlich geändertes Modell oder eine geänderte Skizze erfordern eine neue Zuordnung.


## Ergebnisse mit fremden Zeichnungen

Die Vorlagen wurden vor Ort verarbeitet. Die folgenden Werte stammen aus dem PLAN-Bildleser, der Liniensuche, der Erzeugung realer CAD-Elemente und der Raumerkennung. Eine von Hand gesetzte Korrektur, eine Maßannahme und ein gemessener Wert sind im Vergleich getrennt. Es handelt sich um Entwicklungsfälle. Für die optische Kontrolle dienen die verlinkten Originale. Insbesondere Handschrift, kleine Ausschnitte und schwache Symbole erfordern Kontrolle am Blatt.

| Vorlage | Aktueller Befund | Eingabe oder offene Frage |
|---|---|---|
| [Einzelnes Zimmer](https://commons.wikimedia.org/wiki/File:BedroomHandDrawnPlan.jpg) | Acht Ecken mit beiden Versprüngen, eine Tür. Die erkannte Breite beträgt etwa 0,806 m. Mit der Vorgabe 0,80 m entstehen neun Bauteile und ein Raum mit 9,47 m². | 307 px der dekodierten Maßleiste entsprechen 1 m. Wandstärken sind Annahmen. |
| [Studio 02](https://huggingface.co/datasets/hfrun/floorplan-sketch-to-dxf-samples) | Vier Außenwände, zwei Innenwände, zwei Türen, zwei Fenster und zwei Räume. Die Möblierung wird nicht zu Wänden. | Im Ausschnitt 250/180/1020/760 der verkleinerten Vorlage weicht die zweite Richtung schon mit dem ersten Bezugsmaß von 4,80 m von den eingetragenen 3,60 m ab. Erst nach der Kontrollmessung die getrennte Anpassung beider Achsen bestätigen. Die etwa 47 cm breite Badtür prüfen. |
| [Kleinsiedlung von 1951](https://commons.wikimedia.org/wiki/File:Grundriss_Kleinsiedlung_1951.png) | Linker Plan mit sechs äußeren und sechs inneren Wänden, sieben Fenstern, vier Türen und sechs Räumen. | Linken Plan einzeln wählen. Die zwei weiteren möglichen Durchgänge müssen einzeln geklärt werden. Mit beiden auf „Ohne Öffnung“ entstehen 23 Bauteile. Rechter Plan und Dachschrägen gesondert beurteilen. |
| [Dachgeschoss Bremen](https://commons.wikimedia.org/wiki/File:Bremer_Dachgeschoss.png) | Vier Räume mit drei Innenwänden. Die Wendeltreppe erzeugt im geprüften Ausschnitt keine weitere Tür. | Die vier Türstellen wurden für die Modellprüfung eigens bestätigt. Versprung und Treppe am Original prüfen. |
| [Zwei Chalet-Skizzen](https://commons.wikimedia.org/wiki/File:Two_sketches_showing_examples_of_houses,_floor_plans_Wellcome_L0035001.jpg) | Bei der oberen Skizze sinkt der mittlere Abstand der vier grob vorgegebenen Eckpunkte zu den abgelesenen Linien von 10,34 auf 2,68 Bildpunkte. | Unten fehlt die Sicherheit für eine automatische Anpassung. Aufteilung und Öffnungen nachzeichnen. |
| [Otto Wagner, Wien Museum 139640](https://sammlung.wienmuseum.at/en/object/393086-entwurf-fuer-ein-miethaus-grundriss-einer-wohnung/) | Beim mittleren Raum sinkt die mittlere Abweichung der vier Eckpunkte mit der Suche nach blassen Wandachsen von 19,54 auf 4,51 px. | Den Ausschnitt vom Original verwenden. Im schrägen Bereich hilft die Suche nur an einer Ecke. Bei der blassen Zeichnung rechts oben gab es keinen belastbaren Vorschlag. |

Die Abstände bei Chalet und Wien beziehen sich jeweils auf die vorab abgelesenen Bildpunkte der betreffenden Zeichnung. Sie beschreiben keine Vermessungsgenauigkeit. Beim [Clark-Haus](https://commons.wikimedia.org/wiki/File:Sketch_plan_of_house_at_corner_of_Main_and_Pine,_ca._1830.jpg) bleibt der rechte Flügel Handarbeit. Beim [Bühnenbild am See](https://commons.wikimedia.org/wiki/File:Drawing,_Sketch_of_Floor_Plan_Facing_a_Lake,_for_Stage_Set,_June_13,_1922_%28CH_18479903%29.jpg) wurde der Umgang mit einer Wand verwechselt. Die [Terrasse](https://commons.wikimedia.org/wiki/File:Little_White_House_floor_plan.jpg) ist mit nur 272 Bildpunkten Breite zu unsicher für eine automatische Türzuordnung. Beim [Dachgeschoss in Waren](https://commons.wikimedia.org/wiki/File:DHGrundrissDG.jpg) zuerst die gewünschte Zeichnung eingrenzen. Die [räumliche Säulenskizze](https://commons.wikimedia.org/wiki/File:Freier_Grundriss.jpg) ist eine Negativkontrolle und wird nicht als sicherer Grundriss angeboten.

### Weitere 51 Handskizzen

Aus [ROBIN und ROBIN++](https://github.com/gesstalt/ROBIN) wurde je Kategorie eine Handzeichnung verwendet. Die Serie enthält ähnliche und gedrehte Fälle. Pro Kategorie diente `Cat…_1_wf.jpg` als Vorlage, für Kategorie 39 ersatzweise `Cat39_2_wf.jpg`. Die Vorlagen enthalten keine verlässlichen Maße. Geprüft wurde mit einer angenommenen Länge von 12 m für die längste Bildseite einschließlich Weißraum sowie getrennt mit einer angenommenen Türbreite von 90 cm.

- In den 39 Entwicklungsfällen stimmte die Raumzahl bei 38 Bildern automatisch. Die vorab zurückgestellten zwölf Bilder der Kategorien 14–17, 31–34 und 48–51 lieferten im ersten Durchlauf zehn passende Raumzahlen.
- Über die ganze Serie stimmte die Raumzahl bei 48 von 51 Bildern automatisch. In den Fällen 24, 31 und 32 berühren sich zwei Gebäudeteile nur an einem Eckpunkt. Sie wurden anschließend mit jeweils zwei Auswahlen erfolgreich nacheinander übernommen. Der zweite Durchgang bezieht die Beobachtungen aus der Gegenprobe ein.
- Bei 46, 47 und 48 fehlt für einen Teil der Räume die Verbindung zu einem erkannten Zugang. Auch bei passender Raumzahl müssen Öffnungen, Zugang und Lage geprüft werden. Der Vergleich bewertet weder die vollständige Semantik noch die Eignung für andere Zeichenstile.

### Innenausbau auf einem schrägen Grundstück

Das synthetische L hat Außenachsen von 8 × 6 m, eine Aussparung von 3 × 3 m, zwei Fenster und eine Außentür. Es ist auf dem schrägen Grundstück um 12° gedreht. Die folgende Rechnung mit geänderter Bandseite, 2,20 m Türhöhe, 73 cm Brüstung und 1,55 m Fensterhöhe wurde mit fünf Raumprogrammen für zwei bis fünf Räume durchgeführt. Die Räume ohne Sollwert erhalten die verbleibende Fläche.

| Raumprogramm | Erster Vorschlag | Bei der Prüfung beachten |
|---|---|---|
| Küche 11 m² und Bad 6 m² | Wohnen 16,40 m² | Küche und Wohnen erhalten die beiden Fenster. |
| Küche 14 m² und Bad 8 m² | Wohnen 11,59 m² | Die Haustür liegt an der Küche. Die Küche hat kein direkt zugeordnetes Fenster. |
| Schlafen 10 m², Bad 5,5 m² und Wohnen 11 m² | Küche 6,53 m² | Wohnen und Schlafen haben Fenster. |
| Schlafen 10 m², Arbeiten 7,5 m², Bad 5 m² und WC 2 m² | Wohnen 8,59 m² | Der Eingang führt in den Wohnraum. Zum Schlafzimmer geht es durch das Arbeitszimmer. Am Badfenster bleiben nur etwa 45 cm Tiefe. |
| Büro 16 m² | Wohnen 18,21 m² | Die beiden Fenster liegen beim ersten Vorschlag im Wohnraum. Auch die Alternativen prüfen. |

Der Rechenlauf mit Stand `4a958fbd` lieferte drei verschiedene Entwürfe je Raumprogramm. In allen 15 Fällen blieben die Fassadenöffnungen und die Außenwände erhalten. Die Innenflächen der bezifferten Räume lagen weniger als 0,005 m² vom jeweiligen Ziel entfernt. Eine gesonderte Auswertung ordnete 51 Raumzugänge über die gemessenen Türpositionen zu und bestätigte die Türfolge. Die 30 Fenstertiefen wurden anhand der benachbarten Wände nachgerechnet. Für 393 Vergleiche von Türflügel und Wand sowie 69 Türpaare wurden Winkel von 0 bis 90° in Schritten von 1° geprüft. Nach der Korrektur der Türpositionen gab es in dieser Stichprobe keine Überschneidung. Zuvor waren fünf der fünfzehn untersuchten Varianten betroffen.

Bei 25 m² Küche, 22 m² Bad und einem weiteren Raum sind bereits die bezifferten 47 m² größer als die 34,89 m² innerhalb der leeren Hülle. PLAN fordert eine Änderung an. Keine Wand der vorigen Variante wird dafür ersetzt. Die Varianten sind Entwürfe. Die fachliche Eignung einer Raumfolge, die Größe einer Fensteröffnung und die Einhaltung bauordnungsrechtlicher Anforderungen ergeben sich aus diesen Prüfungen nicht.


### Acht Räume an einer Diele

Die zweite synthetische Skizze enthält vier Außenachsen, sechs Fenster und einen Eingang. Die Maße auf den Wandachsen sind 12 × 9,5 m. Die Außenwände sind 30 cm dick, die Innenwände 12 cm. Das Gebäude ist um 12° gedreht. Die Außentür misst 1,10 × 2,20 m. Ihre Bandseite ist umgekehrt. Bei der ersten Fensteröffnung liegt die Brüstung auf 73 cm.

In der Skizze die Außenkontur und die zugehörigen Öffnungen fixieren, **Frei anordnen** wählen, die Innentüren auf 0,90 m setzen und unter **Innen aufteilen** diese Liste eingeben.

```text
Diele 14 m², Wohnen, Küche 13 m², Bad 7 m², WC 2 m², Schlafen 15 m², Kind 12 m², Büro 11 m²
```

Der erste Vorschlag ergibt 28,83 m² für Wohnen. Von der Diele führt zu jedem anderen Raum eine Tür. Bei der zweiten Serie sind 28 m² für Wohnen und 3 m² für das WC gesetzt, die Fläche der Diele ist frei. Für sieben Räume entfällt in beiden Serien das Büro, für sechs Räume auch das Kinderzimmer.

| Freie Fläche | Sechs Räume | Sieben Räume | Acht Räume |
|---|---:|---:|---:|
| Wohnen bei 14 m² Diele | 53,12 m² | 40,62 m² | 28,83 m² |
| Diele bei 28 m² Wohnen | 37,88 m² | 25,21 m² | 13,72 m² |

In der zweiten Serie wird die Diele mit sechs Räumen größer als der Wohnraum. PLAN weist auf eine unbemaßte Diele als größten Raum hin. Wer einen kurzen Flur wünscht, sollte dessen Fläche festlegen und die übrige Fläche den Zimmern zuweisen. Ein passendes Flächenziel allein ergibt noch keine gute Raumaufteilung.

Für jeden der sechs Fälle wurden drei Aufteilungen mit dem Rechenweg aus `b3c0af3c` untersucht. In allen 18 Varianten bleiben die sieben Fassadenöffnungen bestehen. Sämtliche 126 Räume sind vom Eingang aus erreichbar. Eine gesonderte Auswertung prüfte die Verbindungen und die 108 Tiefen vor den Fenstern an den Wandflächen einschließlich der Stirnseiten. Beim Vergleich der Türflügel mit den Wänden und untereinander ergaben sich in 1.290 bzw. 384 Paaren bei einem Winkelraster von 1° keine Überschneidungen. Diese Auswertung betrachtet die Grundrissgeometrie ohne Einrichtung.

### Korrektur von vier Ecken

Bei einem verzogenen Viereck mit zwei Trennwänden in T-Form bleiben nach der Korrektur auf 8 × 6 m die drei Räume und alle vier Öffnungen erhalten. Die lichten Raummaße 4,60 × 3,80 m bzw. 7,10 × 5,20 m ergeben 17,48 m² und 36,92 m². Die letzte Kontrolle wurde für beide Zeichenrichtungen ausgeführt. Eine gesperrte Hülle, ein einspringendes Viereck und Maße, die keinen Platz für die Öffnungen lassen, werden abgewiesen.

Beim Studio bleibt nach Vorgabe von 3,60 × 4,80 m auf den Achsen die Aufteilung mit 12,91 m² und 1,61 m² Innenfläche. Eine zusätzliche geometrische Gegenprobe mit 4,032 × 4,992 m erhält alle vier Breiten von 0,47275, 0,66743, 0,84307 und 0,98359 m. Das ist eine Veränderung im Rechenkern. Der Ausschnitt muss in der Oberfläche groß genug sein, um die geänderte Kontur vollständig aufzunehmen. Die Vorlage und die darauf angegebenen Maße werden bei der Rechteckkorrektur nicht verzerrt.

## Prüfung in PLAN

Der gemeinsame Lauf zum Stand `4a958fbd` umfasste 47 gezielt ausgewählte Prüfungen. Darunter waren die vollständigen Abläufe von der Befehlssuche über die Skizze bis zur Übernahme, der Anbau mit gemeinsam genutzter Wand, das Kontrollmaß, Geschosse, Öffnungsprofile, Möblierung, Raumaufteilung und das Rückgängigmachen. Das simulierte Zeigerereignis prüft die Freihandfunktion. Die Haptik und Stifteingabe mit einem echten Gerät bleiben zu erproben. Die Zuordnung von Änderungswünschen an den KI-Agenten wurde mit vorbereiteten Antworten und einer zwischenzeitlichen Modelländerung geprüft. Ein Live-Modell war daran nicht beteiligt.

Mit einem eigenen Build-Verzeichnis aus `Plan-Rust` ausführen.

```text
cargo test --locked --offline -p kionov-plan --bin kionov-plan -- --test-threads=1 skizze_l_form_anbau_und_ruecknahme entwurf_hanghaus_skizze_raumprogramm_und_kontrolle skizze_kontrollmass_bild_wand_oeffnung_und_speichern handskizze_aus_suche_freihand_zoom_und_abbruch entwurf_aus_befehlssuche_bis_zur_uebernahme entwurf::tests::skizzen:: hausaufbau_kopiert_ausstattung_und_freiraeume entwurf::dialog::skizzenfeld::
cargo build --offline --locked --jobs 1 -p kionov-plan --bin kionov-plan
kionov-plan.exe --cae-probe --cae-skizze --fensterprobe=2560-100
```

Der [Ablauf für die native Fensterprüfung](../../src/entwurf/dialog/skizzenfeld/probe.rs) verwendet einen eigenen, noch nicht vorhandenen Projektordner unter `PLAN_TEST_SKIZZEN_AUSGABE`. Für `PLAN_TEST_SKIZZEN` einen lokalen Eingangsordner mit den folgenden sieben Originaldateien verwenden. Die Fensteraufnahme schreibt unter `target/CAE` in das Verzeichnis der verwendeten Version und Fenstergröße. Vor einem erneuten Lauf die Aufnahmen separat sichern. Die Originalzeichnungen, erstellten Projekte und Bilder sind nicht im Quellcode enthalten.

| Datei unter dem Eingangsordner | Herkunft | SHA-256 |
|---|---|---|
| `BedroomHandDrawnPlan.jpg` | [CyberThing · 2008](https://commons.wikimedia.org/wiki/File:BedroomHandDrawnPlan.jpg) · [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) | `e7c27e7b9ab653104edffea3b9c32e5076039370f810134610923a59007d86dc` |
| `02_hand_drawn_sketch_photo.png` | [hfrun · Beispiel 02](https://huggingface.co/datasets/hfrun/floorplan-sketch-to-dxf-samples/blob/97c504b468f49a9d3e46822cbbee1736a8de51a7/inputs/02_hand_drawn_sketch_photo.png) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | `3d41ca847e39a1584e9cc6a01673b1507393c3c234a6414e1edc074db5a6adcd` |
| `Chalet-L0035001.jpg` | [Joseph Lister · Wellcome Collection · 1817](https://commons.wikimedia.org/wiki/File:Two_sketches_showing_examples_of_houses,_floor_plans_Wellcome_L0035001.jpg) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | `d4b073218fd856b5c32549dac40c6f573f2f16f9c77d4bec3bef6bae39c07cba` |
| `Grundriss_Kleinsiedlung_1951.png` | [Arbeitsgemeinschaft für zeitgemäßes Bauen e. V. · Kiel · 1951](https://commons.wikimedia.org/wiki/File:Grundriss_Kleinsiedlung_1951.png) · [CC BY-SA 2.5](https://creativecommons.org/licenses/by-sa/2.5/) | `a29d5e02d5c3876d721b9c63f3797ee5121b85ff2b7e499c3648888607f65476` |
| `Wien-139640.jpg` | [Otto Wagner · Wien Museum, Inv.-Nr. 139640 · 1909](https://sammlung.wienmuseum.at/en/object/393086-entwurf-fuer-ein-miethaus-grundriss-einer-wohnung/) · [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `ee4694e93051685bd25b4b0d358c98fa6fb5a7708631570697458a1677cdec8f` |
| `ROBIN-Hand/ROBIN_4_rooms_Cat23_1_wf.jpg` | [ROBIN · Kategorie 23 · D. Sharma, N. Gupta, C. Chattopadhyay, S. Mehta](https://github.com/gesstalt/ROBIN) · [GPL-3.0](https://github.com/gesstalt/ROBIN/blob/master/LICENSE) | `6728cae66800570649e0aa545f4b270867479cda521690ae8a5b55938aae8820` |
| `ROBIN-Hand/ROBIN_4_rooms_Cat24_1_wf.jpg` | [ROBIN · Kategorie 24 · D. Sharma, N. Gupta, C. Chattopadhyay, S. Mehta](https://github.com/gesstalt/ROBIN) · [GPL-3.0](https://github.com/gesstalt/ROBIN/blob/master/LICENSE) | `eadf6e53e8814a1ac32e76dfadc10502bee60b3cd18f1dcfa8bb42f618e38cc9` |

### Dieselbe Bildserie in PLAN wiederholen

Die [Prüfliste](Bildserie.json) führt die relativen Pfade der 51 Handzeichnungen im [Archiv ROBIN++](https://github.com/gesstalt/ROBIN/blob/master/ROBIN%2B%2B.zip), SHA-256, Raumzahl und bei getrennten Teilen beide Auswahlen auf. Die erwarteten Raumzahlen stammen aus der jeweiligen Verzeichnisgruppe im Archiv. Die Klickpositionen beziehen sich auf das von PLAN geladene Bild. Sie stehen ausschließlich im Prüfblatt. Das Projekt und die Bildauswertung brauchen keinen Zugriff auf das Archiv.

1. Das Archiv lokal entpacken. `PLAN_TEST_ROBIN` auf das Verzeichnis setzen, in dem der Unterordner `ROBIN++` mit `3_rooms`, `4_rooms` und `5_rooms` liegt.
2. In `Plan-Rust` den einzelnen Test mit den externen Vorlagen starten. Er wird beim normalen Testlauf übersprungen.

```text
cargo test --locked --offline -p kionov-plan --bin kionov-plan -- --ignored --exact entwurf::dialog::skizzenfeld::bildserie::handzeichnungen_aus_dem_archiv_ins_modell --nocapture
```

Der Lauf liest jede JPEG-Datei erneut. Der Bildleser und die Liniensuche erhalten keine Namen oder Sollwerte für die Raumzahl. Die Raumzahl wird nach der Übernahme in das editierbare PLAN-Modell geprüft. Die angenommene Bildlänge beträgt 12 m. Bei getrennten Teilen vergleicht der Test die Lage beider ausgewählten Punkte und des Bildursprungs nach 13° Drehung. In allen Fällen muss im Modell genau eine Bildvorlage mit markierter Maßannahme liegen. Die Zahl der erzeugten Türen und der Räume ohne erkannten Zugangsweg dient der Nachkontrolle. Dafür liegen keine unabhängig geprüften Sollwerte vor.

### Erreichbarkeit auf dem Geschoss

Bei 51 Handzeichnungen im Archiv wurden nach der Übernahme in PLAN 204 Räume und 223 Türen gezählt. In drei Zeichnungen, Kategorien 46, 47 und 48, sind jeweils drei der fünf Räume über die erkannten Türen vom Eingang aus nicht erreichbar. Die Zeichnungen stammen aus einer zusammengehörigen Serie. Die Raumzahl zeigt, ob die erwartete Aufteilung entstanden ist. Sie belegt keine maßliche Richtigkeit. Die neun offenen Verbindungen bleiben in diesem Ergebnis sichtbar.

In einer separaten Kopie je Fall ergänzt die Prüfung einen Entwurfsvorschlag mit 90 cm Breite und kontrolliert Raumflächen, Wandzahl, Türen und Verbindung zum Eingang. Die längste Türfolge umfasst dann vier Türen einschließlich der Eingangstür. Im gedrehten Vergleich bei 0°, 13° und −75° blieb die neu vorgeschlagene Verbindung bei gleicher Auswahl derselben Wand zugeordnet. Die Annahme der Bildlänge von 12 m gilt für das ganze Bild samt Rand.

Die zugehörige Windows-Probe verwendet zusätzlich zu den allgemeinen Einstellungen nur `PLAN_TEST_SKIZZEN_ZUGANG=1` und das Archiv unter `PLAN_TEST_ROBIN`. `PLAN_TEST_SKIZZEN_MASSE` bleibt dabei ungesetzt. `ROBIN++/5_rooms/Cat46_1_wf.jpg` hat den SHA-256-Wert `8251b129cdc21706f8977dd2334a1bf08a2112a92d968a904c59d95b0702fcaf`. Für jede Probe einen eigenen neuen Ausgabeordner verwenden.

### Zusätzlicher Prüffall mit heller Linie auf dunklem Hintergrund

Die [Handzeichnung mit Rücksprung](https://github.com/wojtek-smyczek/floorplan-digitizer/blob/main/test.jpg) von wojtek-smyczek ist als `Eckraum-Dunkel.jpg` im lokalen Eingangsordner abgelegt. Das Original heißt `test.jpg`. Der SHA-256-Prüfwert ist `b200a062da9febd2bf4c5460e6080a2f7fc021ec0b8643654e8beced0a00bec5`. Das Beispiel wird nur lokal geprüft. Das Bild und die daraus erzeugte Projektdatei gehören nicht zu den mitgelieferten Beispielen.

Mit `PLAN_TEST_SKIZZEN_MASSE=1` und einem weiteren noch nicht vorhandenen Zielordner denselben Aufruf wie oben verwenden. Für die normale Bildserie die Variable wieder entfernen. Der getrennte Ablauf zeigt die abgelehnte Summe, die gültigen Maßketten, das Modell und das wieder geöffnete Projekt.

Im Bild fehlt eine Einheit. Für die Funktionsprobe werden Zentimeter angenommen und im Modell als Annahme vermerkt. Die obere rechte Aussparung ist 1,00 m breit und 0,50 m tief. Die Grundfläche beträgt 2,20 × 1,10 − 1,00 × 0,50 = 1,92 m². Die Skizze wird sowohl über die automatische Suche als auch mit einem Klick im Raum bei (529, 699) erkannt. Bei (806, 306) bleibt die Aussparung frei. Die sechs Seitenlängen lauten 1,20 / 0,50 / 1,00 / 0,60 / 2,20 / 1,10 m. Eine Drehung um 17° und die umgekehrte Reihenfolge der Ecken verändern die Fläche im getrennten Geometrietest nicht.

Ein zweiter Rechenfall verwendet dieselbe Form als Gebäude mit frei vorgegebenen **Achsmaßen** von 12 + 10 = 22 m und 5 + 6 = 11 m. Die Wandstärke beträgt 30 cm. Die berechnete lichte Fläche beträgt 182,19 m². Die Vorgaben sind eine Variante zur Prüfung der Geometrie und lassen keine Aussage über die Größe des gezeichneten Gegenstands zu.

### Unterbrechung oder Ecke

Ein zweiter Test verwendet ein rechteckiges Strichbild mit 800 × 720 Pixeln. Eine zwölf Pixel breite Unterbrechung mitten in der oberen Wand ist bei beiden Auswahlwegen als ungeklärte Stelle markiert. Es entsteht keine Tür. Liegt derselbe Abstand am Eckpunkt, schließt sich der Umriss in diesem Prüffall. Die Erkennung hängt von Auflösung, Strichstärke und Umgebung ab.

Nach dieser Änderung wurden neun frühere Vorlagen einschließlich zehn einzelner Ausschnitte erneut eingelesen. Konturen, Innenwände, Öffnungsmarken und Rückfragen stimmen mit der Ausgabe des vorigen Vergleichslaufs überein.

### Karopapier und ein Café mit Nebenräumen

Der [Beispielplan der Stadt New Westminster](https://www.newwestcity.ca/media/file/commercial-business-application-form1#page=3) zeigt einen Cafébereich, mehrere Nebenräume und benachbarte Nutzungseinheiten. Das nächste Blatt enthält ein unbeschriebenes Raster. Beide Seiten dienen der lokalen Prüfung. Die Vorlage trägt die Nummer 2325272. Die Eingaben entstehen durch Rendern mit Poppler bei 120 dpi, ohne handgezeichnete Hilfslinien oder weitere Korrektur. Je Blatt ergeben sich 1020 × 1320 Pixel.

| Lokale Datei | Inhalt | SHA-256 |
|---|---|---|
| `New-Westminster.pdf` | Öffentliches Formular mit vier Seiten | `d53bdc15b7d6a1f3fce4d868d65bcb56e927a7d177ca749dcaa6d67604e843bb` |
| `New-Westminster-120-3.png` | Seite 3 mit der Skizze | `e1386109fa26dc5cad48922f11c56298974dad482de59b7b67e98618109af248` |
| `New-Westminster-120-4.png` | Seite 4 mit dem Raster | `d7493ba2626928ec36e4732e9d90014c1ed2b7c738fa5880a2f788b8d48825b3` |

Für die Bedienprobe **Einzelraum → Lichte Raummaße → Raum im Bild wählen** benutzen. Die Bildpunkte sind in der Reihenfolge X, Y ab links oben angegeben. Die fünf Fälle entstehen jeweils in einem leeren Modell. Die markierte Wandunterbrechung wird von Hand als Tür bestätigt. Danach unter **Maßketten eingeben …** die Einheit und die beiden Längen angeben. **Maße als Annahme kennzeichnen** einschalten. Das Raster liefert keine verbindliche Länge.

| Gewählter Bereich | Bildpunkt | Vorgabe Breite × Tiefe | Lichte Fläche |
|---|---|---:|---:|
| Angrenzendes Büro oben links | 450, 356 | 6,00 × 3,50 m | 21,00 m² |
| Oberer Sanitärraum | 682, 409 | 4,00 × 2,50 m | 10,00 m² |
| Putzraum | 732, 478 | 4,00 × 1,50 m | 6,00 m² |
| Unterer Sanitärraum | 711, 586 | 3,00 × 2,50 m | 7,50 m² |
| Büro unten rechts | 727, 1011 | 3,50 × 2,50 m | 8,75 m² |

Das gesamte Blatt enthält keine eindeutige Gebäudegrenze. Ein Klick zwischen den Tischen bei (480, 885) oder außerhalb der Cafénutzung bei (216, 881) darf keinen rechteckigen Raum erzeugen. Das unbeschriebene Blatt und die reine Rasterfläche ab (110, 110) mit 768 × 696 Pixeln dienen als Gegenprobe. Die beiden Büroausschnitte starten bei (275, 296) mit 344 × 211 Pixeln und (620, 930) mit 234 × 184 Pixeln. Nach der automatischen Auswahl muss jeweils eine offene Stelle zur Entscheidung liegen bleiben.

Im Eingangsordner mit Poppler ausführen und diesen Ordner für `PLAN_TEST_SKIZZEN` angeben. Die letzte Zeile im Ordner `Plan-Rust` ausführen. Beim Rendern mit einer anderen Poppler-Version können die Bildprüfwerte abweichen.

```text
pdftoppm -f 3 -l 4 -r 120 -png New-Westminster.pdf New-Westminster-120
cargo test --locked --offline -p kionov-plan --bin kionov-plan -- --ignored --exact entwurf::dialog::skizzenfeld::bildserie::karopapier_fuenf_raeume_und_leeres_blatt --nocapture
```

### Mehrere Planstände auf einem Blatt

In der [Anleitung des London Borough of Croydon](https://www.croydon.gov.uk/sites/default/files/articles/floorplan.pdf#page=4) erscheinen mehrere Zeichnungen eines Hauses. Die dünnen Bleistiftlinien, die mit Stift nachgezogenen Wände und die ergänzten Einbauten sind unterschiedlich gut zu lesen. Das vollständige Blatt mit **Einzelraum → Lichte Raummaße → Raum im Bild wählen** öffnen. Den hellen Boden anklicken. Ein geschlossener Türbogen ist zuerst eine Frage. Wandverlauf, Position und Anschlag prüfen und für jede Stelle einzeln entscheiden.

| Blatt | Auswahl in Bildpunkten ab links oben | Wände und offene Stellen |
|---|---|---|
| 3 | (849, 954) und (829, 1091) | Je vier Wände mit einer und zwei offenen Stellen |
| 3 | (771, 1189) und (771, 1289) | 8 und 12 Wände mit je einer offenen Stelle |
| 4, oben | (254, 180) und (509, 317) | Je vier Wände mit einer offenen Stelle |
| 4, oben | (243, 317), (177, 460), (194, 603) | 4, 8 und 12 Wände mit 2, 1 und 1 offenen Stellen |
| 4, oben | (429, 469) und (477, 609) | 8 und 12 Wände mit je einer offenen Stelle |
| 4, unten | (246, 977), (169, 1109), (194, 1249) | Dieselben drei Räume mit Einrichtung |
| 4, unten | (429, 1109) und (477, 1257) | Beide rechten Räume mit ergänzten Einbauten |
| 5 | (280, 694), (177, 826), (211, 997) | Dieselben drei Räume mit zusätzlichen Symbolen |

Auf Seite 4 wurden die Umrisse von fünf Räumen der oberen Reihe mit den entsprechenden Umrissen der unteren Reihe verglichen. Nach Verschieben auf denselben Ursprung beträgt der größte Abstand zur nächstgelegenen Ecke 2,16 Bildpunkte. Das beschreibt die Wiederholbarkeit in dieser Vorlage. Eine metrische Genauigkeit lässt sich daraus nicht ableiten. Die linke Einbauzeile stützt sich auf eine durchgehende Linie dahinter. Die Gegenwand muss an beiden Enden anschließen. Der Schachtvorsprung und der Erker haben dagegen einen eigenen Umriss.

Die [Bedienprobe](../../src/entwurf/dialog/skizzenfeld/bildserie/croydon.rs) enthält alle 19 ausgewählten Einzelfälle auf den Seiten 3, 4 und 5. Für jede Zeichnung werden die Stellen in der Bedienprobe ausdrücklich als Türen bestätigt. Vier weitere Klicks auf den Blattrand, ein leeres Raster, ein Symbol und ein leeres Feld müssen ohne Raumvorschlag bleiben. Zusammen ergeben sich 148 Wandabschnitte und 23 Öffnungen. Es handelt sich um Varianten mit wiederkehrenden Räumen. Für die geometrische Gegenprobe wurden je 2,50 m auf 100 Pixel angenommen. Die Seiten haben unterschiedliche Maßstäbe. Aus diesen Testwerten lassen sich keine wirklichen Flächen des Hauses ablesen.

Zuvor ergaben 50 explorative Klicks auf den Seiten 2 bis 6 keinen Umriss. Darunter sind auch Kontrollpunkte und wiederholte Auswahlen. Die blasse Bleistiftzeichnung auf Seite 2 braucht weiter einen engeren Ausschnitt oder nachgezeichnete Ecken. Auch bei breiten Öffnungen an der Ecke, Sanitärgegenständen und rechnerisch gezeichneten, nicht geschlossenen Türen ist eine manuelle Prüfung nötig. Ein Klick darf keinen nicht belegten Raum in das Projekt übertragen.

Die PDF und die gerenderten Blätter bleiben lokal. Nur die URL, die Prüfwerte und die Schritte zur Reproduktion gehören zur Dokumentation.

| Datei | SHA-256 |
|---|---|
| `Croydon.pdf` | `3e241d33cc4975ff3d545206fd9faa8dae3c9d443ccd41f265892d5f81d24cac` |
| `Croydon-120-2.png` | `f7179b088ab43872ab8e8b188d5f69664dabe91e88166917fb765e6817a33238` |
| `Croydon-120-3.png` | `c6ca77eda8523622926b49f255813cf3408438a029b860ac6c28fcfce2a0f43a` |
| `Croydon-120-4.png` | `781380b19d520db94fb98d50b1ea9c0ab5277c25dfb807de6ca091a0c344ee2a` |
| `Croydon-120-5.png` | `4f42571b11ea7be47790d6a05d8d171f1e0a9ba39872730920da5fe46ff919be` |
| `Croydon-120-6.png` | `5f694e856366b85edfe57f94d7acb9e97c3ad50fe41191fe896cbbde674a7122` |

Den Rasterbefehl im Ordner der Quelle ausführen. Für die Prüfung `PLAN_TEST_SKIZZEN` auf diesen Ordner setzen und im Verzeichnis `Plan-Rust` den zweiten Befehl ausführen.

```text
pdftoppm -f 2 -l 6 -r 120 -png Croydon.pdf Croydon-120
cargo test --locked --offline -p kionov-plan --bin kionov-plan -- --ignored --exact entwurf::dialog::skizzenfeld::bildserie::croydon::ausgewaehlter_raum_mit_erker_und_einbauten --nocapture
```

### Bearbeitbare Beispiele und Rechenzeiten

Im Windows-Lauf `8e76ea33` entstanden aus den gemeinsamen Vorlagen 24 überprüfte Fensteransichten und neun erneut geöffnete Projekte mit 185 bearbeitbaren Objekten, darunter sieben Möbeln. Die Projekte enthalten unterschiedliche Varianten desselben Grundrisses sowie konstruiertes Prüfmaterial. Die 24 Bilder zählen die Zustände des Arbeitsablaufs. Zusätzlich öffnete PLAN die L-Skizze mit sechs Wänden und 1,92 m² lichter Fläche nach der Maßkorrektur erneut. Für die zusätzliche Probe im eigenen Prozess `PLAN_TEST_SKIZZEN_MASSE=1` setzen, `Eckraum-Dunkel.jpg` bereitstellen und einen neuen Ausgabeordner angeben.

| Arbeitsabschnitt in der nativen Fensterprobe | `6d542f29` | `8e76ea33` |
|---|---:|---:|
| Studio, Ausschnitt bis Vorschau | 1 775 ms | 692 ms |
| Zimmer, Erkennung und Innenmaß | 5 839 ms | 754 ms |
| Siedlungshaus, Ausschnitt bis Erdgeschoss | 2 020 ms | 809 ms |
| Wien, Wandachsen | 10 269 ms | 537 ms |
| Diele, Aufteilungsvorschläge | 94 ms | 91 ms |

Die Werte sind jeweils ein lokaler Durchlauf bei 2 560 × 1 440 Pixeln mit 100 % Skalierung im nicht optimierten Entwicklungsstand. Dazu wurden die im Programm protokollierten Zeiten der genannten Schritte addiert. Die Messung schließt die Zeit für Eingaben und fachliche Entscheidungen, das Warten auf Bildschirmfotos und das manuelle Prüfen der Zeichnung aus. Parallele Builds beeinflussen die Werte.

### Lauf mit Originalvorlagen

Zum Stand `2f0409cb` sind im gemeinsamen PLAN-Test 67 ausgewählte Prüfungen bestanden. Drei Bildtests werden wegen ihrer externen Eingabedateien getrennt ausgeführt. Diese drei Prüfungen bestanden mit den jeweils angegebenen Eingaben. Die Archivserie benötigte für alle 51 Zeichnungen zusammen 9,39 s, das Blatt auf Karopapier mit dem leeren Kontrollblatt 2,36 s und die Pläne aus Croydon 6,04 s. Diese Laufzeiten beziehen sich auf einen lokalen Testdurchlauf ohne Fenster. Die unveränderten Archivbilder, die abgeleiteten Raster und die Prüfprojekte gehören nicht zum Repository.

### Das Haus mit und ohne Keller ansehen

Bei **Gebäude** mit abgeleitetem Untergeschoss beginnt die 3D-Vorschau am Erdgeschoss. Die Eingangstür sitzt dadurch im richtigen Verhältnis zur Fassade. Mit **Keller in 3D zeigen** die unteren Wände und die Bodenplatte einblenden. Die Blickrichtung bleibt erhalten. Der Schalter betrifft nur die Vorschau. Die Übernahme umfasst alle gewählten Geschosse, auch wenn der Keller ausgeblendet ist.

Für den Vergleich des Siedlungshauses steht die Zeichnung auf dem Erdgeschoss. Keller und Obergeschoss sind Annahmen des Vorentwurfs. Die Vorschau liest die originale Geschosshöhe und die im Modell verankerte Lage des Erdgeschosses. Die untere Ebene bleibt nach der Übernahme in PLAN editierbar. Ein Entwurf ohne Keller zeigt keinen Schalter.

Die native Probe verwendet für beide Direktstarts das normale Einlesen im Skizzenfenster. `--handskizze --einzelraum` öffnet die JPEG-Zeichnung des Zimmers und `--handskizze` das PNG des Siedlungshauses. Nach dem Laden ist der richtige Modus ausgewählt. Bis zur Übernahme enthält das Projekt weder Bauteile noch eine gespeicherte Bildkopie.

### Beim Öffnen den richtigen Grundriss wählen

Ein Blatt kann mehrere eigenständige Grundrisse enthalten. PLAN zeigt dann **Welchen Grundriss möchtest du übernehmen?** und schaltet auf die Auswahl des Ausschnitts um. Die vier Ecken ab oben links im Uhrzeigersinn setzen. Die erste Seite legt die waagrechte Richtung fest. Den Ausschnitt prüfen, ein bekanntes Maß angeben und erst dann Bauteile übernehmen. Die Quelldatei bleibt unverändert.

### Eine fehlende Innentür ergänzen

Im Vergleichsfall mit fünf Räumen liegen vier Türen in der Zeichnung. Von außen sind zunächst nur zwei Räume erreichbar. Die zusätzliche Tür wird getrennt vorgeschlagen. Beide Alternativen lassen sich vor der Übernahme im Raumplan und im Raumbuch vergleichen. Die erste Variante erschließt drei weitere Räume und führt über höchstens vier Türen. Die Alternative führt durch einen kleinen Nebenraum und braucht stellenweise fünf Türen. Vor dem Einsetzen den Weg am Grundriss prüfen.

Im ersten Vorschlag ist die Öffnung 0,90 m breit. Das erneut geöffnete Projekt enthält elf Wände und fünf Türen. Die kürzesten Wege von außen führen über eine, zwei, drei, vier und vier Türen. Die Längen beruhen auf einem angenommenen Maßstab. Erreichbarkeit beschreibt hier nur die Verbindungen zwischen den Räumen. Barrierefreiheit und Fluchtwege sind gesondert zu beurteilen.

### Direktstart und Auswahl reproduzieren

Für die vorbereitete Fensterprobe des Einzelraums dem Aufruf mit `--cae-probe --cae-skizze --fensterprobe=2560-100` die Argumente `--handskizze --einzelraum "BedroomHandDrawnPlan.jpg"` hinzufügen. Den vollständigen Pfad zum Bild verwenden. In einem getrennten Lauf mit `PLAN_TEST_SKIZZEN_MEHRERE=1` und `--handskizze "Grundriss_Kleinsiedlung_1951.png"` prüfen, ob PLAN den Ausschnitt anfordert und das Projekt unverändert bleibt. Die beiden Prüfläufe jeweils mit einem frischen lokalen Profil starten. Im normalen Betrieb sind nur die Direktstartoptionen und gegebenenfalls der Bildpfad nötig.

### Fachansicht eines gespeicherten Beispiels

Eine Arbeitskopie mit `kionov-plan.exe --plan-3d --check "Pfad zum Projekt.kplan"` prüfen. Der Szenenbericht nennt Objektzahl, Dreiecke und Hinweise. Prüfsummen der Projektdatei vor und nach dem Aufruf vergleichen. PLAN erzeugt die Szene in der separaten Fachansicht schreibgeschützt.

Im eingerichteten Flachdachhaus bleiben die sieben Möbel in der CAD-Ansicht und in der Vorschau des Entwurfs. Die [PLAN-Brücke der 3D-Fachansicht](../../module/ansicht3d/src/plan/datei.rs) meldet die Einrichtung gemeinsam als einen Hinweis. Die Fachansicht zeigt hier den Baukörper ohne die Einrichtung. Die Objektanzahl dieser Ansicht kann von der Zahl der in der Projektdatei gespeicherten Einzelobjekte abweichen. Zum Beispiel werden Geschossdecken und weitere abgeleitete Geometrien in der Szene zusätzlich dargestellt.

Im Windows-Lauf mit dem Programmstand `83ceee6d` wurden zehn gespeicherte Beispiele erneut eingelesen. In den Projekten sind 201 Einzelobjekte gespeichert. Die Fachansicht erzeugte zehn unterschiedliche Szenen mit zusammen 212 Objekten und 4.114 Dreiecken. Der einzige Hinweis betraf die sieben Möbel. Alle zehn Projektdateien hatten nach dem Aufruf dieselbe Prüfsumme wie davor.

Bei der Kontrolle des Entwurfs entstanden im selben Lauf 31 Aufnahmen. 24 zeigen den Ablauf vom Einlesen bis zur bearbeitbaren Geometrie, fünf die Wahl der zusätzlichen Innentür und je eine den Direktstart mit Einzelraum und die Auswahl auf einem Blatt mit mehreren Grundrissen. Die Bildserien mit den Archivzeichnungen, dem Café und dem Gebäude in Croydon wurden getrennt ausgeführt. Bei den 51 Archivzeichnungen blieben neun Zugänge offen. Diese Fälle brauchen eine fachliche Entscheidung.

<details><summary>Erste Bildprobe vom 30. Dezember 2026</summary>

Die folgenden Notizen dokumentieren den ursprünglichen Vergleich vor den hier beschriebenen Änderungen. Die offenen Fragen, Maße und Zeiten beziehen sich auf diesen früheren Stand.

Vorher lief `Photo::trace` am ganzen Bild. Nachher liefen `Photo::load`, `linien::detect`, `Sketch::floor`, `insert`, `kern::validate` und `raeume::erkennen` in einer schmalen lokalen Rust-Prüfung. Für die Wiederholungen dienten die von PLAN dekodierten Graubilder als PNG. Ausschnitte sind x/y/Breite/Höhe in der auf höchstens 1440 px verkleinerten Vorlage. Zeiten ab dekodiertem Graubild bis zum editierbaren Doc einschließlich vorgegebener Korrekturen, ohne Bedienzeit, Projektbuch oder 3D. Angaben in Metern sind Entwurfswerte. Keine DXF-Vorgaben.

| Vorlage | Vorher | Ergebnis und Korrekturen | Zeit |
|---|---|---|---|
| Studio 02 · 250/180/1020/760 | Blattrand, keine Öffnung | 4 Außenachsen, 2 Badwände, 2 Türen, 2 Fenster an den sichtbaren Stellen. 2 Räume ohne Möbelwände. 0 topologische Korrekturen. Maßstrecke 950 px für 4,80 m ergibt 662,5 × 4,80 / 950 = 3,35 m Achstiefe. Die angegebenen 3,60 m sind nicht bestätigt. Badtür mit 0,44 m auffällig, alle Breiten prüfen. | 1,30 s |
| Zimmer · ganz | keine Hülle | 8 Ecken mit beiden Versprüngen. 307 px laut Maßleiste 1 m. 2 untere Ecken auf y = 1014 korrigiert, 1 Tür ergänzt. Die beschrifteten 0,80 m lassen keinen Eckabstand. Nur als Test 195 px ≈ 0,64 m eingesetzt. | 0,67 s |
| Chalet · 135/155/430/440 | keine Hülle | Oberer Plan weiterhin zu blass. 4 Eckpunkte von Hand für die äußere Näherung. Unterer Plan, Raumteilung und Öffnungen offen. | 0,06 s |
| Gegenprobe Clark · 245/440/475/700 | keine Hülle | Keine belastbare Hülle. 4 Punkte für den rechten Flügel gesetzt. Hof, übrige Flügel und Öffnungen offen. | 0,10 s |
| Gegenprobe Seehaus · 388/226/590/365 | keine Hülle | Umgang als Wand fehlgedeutet. Vorschlag verworfen, 4 Ecken des Mittelbaus gesetzt. Rundungen, Anbauten und Öffnungen offen. | 0,17 s |

Bei den drei historischen Skizzen dienten frei gewählte Längen von 12, 10 und 12 m ausschließlich zur Prüfung der Übernahme. Die Gegenproben wurden erst nach der ersten Implementierung angesehen.

**Regression.** H1-Bild mit vier Achsen wie bisher, synthetisches L mit sechs Ecken. L mit Innenwand, Fenster und Tür ergibt zwei Räume. Schräger Anbau an umgekehrter Achse ergänzt drei Wände, alle neun bisherigen Objekte bleiben gleich. Innenaufteilung bei fester Kontur ebenfalls mit zwei Räumen geprüft. Das Skizzenfeld wurde separat mit egui typgeprüft. Noch offen sind die vollständigen App-Tests `cargo test --locked -p kionov-plan skizze_l_form_anbau_und_ruecknahme` und `cargo test --locked -p kionov-plan entwurf_hanghaus_skizze_raumprogramm_und_kontrolle`, Stift, Fenstergrößen, 3D, Geschosswechsel, Rücknahme und Wiederöffnen. Schräge Fotokanten, Handschrift und Türsymbole brauchen manuelle Kontrolle.

<details><summary>Originale, Nutzungsrechte und SHA-256</summary>

- [hfrun, Studio 02](https://huggingface.co/datasets/hfrun/floorplan-sketch-to-dxf-samples/resolve/main/inputs/02_hand_drawn_sketch_photo.png) · [CC BY 4.0](https://huggingface.co/datasets/hfrun/floorplan-sketch-to-dxf-samples) · `3d41ca847e39a1584e9cc6a01673b1507393c3c234a6414e1edc074db5a6adcd`
- [CyberThing, BedroomHandDrawnPlan](https://commons.wikimedia.org/wiki/File:BedroomHandDrawnPlan.jpg) · CC BY-SA 3.0 · `e7c27e7b9ab653104edffea3b9c32e5076039370f810134610923a59007d86dc`
- [Joseph Lister, Wellcome Collection, L0035001](https://commons.wikimedia.org/wiki/File:Two_sketches_showing_examples_of_houses,_floor_plans_Wellcome_L0035001.jpg) · CC BY 4.0 · `d4b073218fd856b5c32549dac40c6f573f2f16f9c77d4bec3bef6bae39c07cba`
- [Main and Pine, ca. 1830, Missouri Historical Society](https://commons.wikimedia.org/wiki/File:Sketch_plan_of_house_at_corner_of_Main_and_Pine,_ca._1830.jpg) · unbekannt, Public Domain Mark · `db1e2bf4758336fd35253da08b97776d8133b4496fa43df3cb759ee4b652e4d7`
- [Sketch of Floor Plan Facing a Lake, 1922, Cooper Hewitt](https://commons.wikimedia.org/wiki/File:Drawing,_Sketch_of_Floor_Plan_Facing_a_Lake,_for_Stage_Set,_June_13,_1922_%28CH_18479903%29.jpg) · unbekannt, Public Domain Mark · `ee8f3facdf5f1b1822df48f4ad83618f54f7662b083d21ac9d0662426d697363`

</details>

</details>
