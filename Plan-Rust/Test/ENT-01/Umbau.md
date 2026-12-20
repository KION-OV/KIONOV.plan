# H1 · Eine Innenwand und eine Tür versetzen

Das bisherige Hanghaus war ein synthetischer Ausbauentwurf. Die Variante **KIONOV-Hanghaus-Umbau-H1.kplan** nutzt den Ausbau als Arbeitsreferenz. Es gibt keinen zugehörigen genehmigten Bestand und keine reale Bauparzelle. Die Beispieldatei bleibt lokal.

## Im Projekt arbeiten

1. **Bestand und Umbau** öffnen. Bei einem neuen Umbauprojekt Plannummer und Datum der Referenz eingeben und **Bestand festhalten** wählen. Der Stand umfasst Wände, Türen, Fenster, Leuchten und Luftauslässe auf allen vorhandenen Geschossen. Eine Quellenangabe wird als Freitext gespeichert. Die App prüft keine Bescheide.
2. **Umbau zeichnen** öffnet den bearbeitbaren Grundriss. Neue Wände, Türen und Fenster lassen sich dort mit den bekannten Werkzeugen zeichnen. Der Vergleich hebt Abbruch gelb und neue Elemente rot hervor. Der Grundriss behält die normalen Zeichenhilfen.
3. Im Vergleich auf eine Wand klicken, **Abbruch planen** und die Liste der mit entfernten Öffnungen prüfen. Erst die Bestätigung entfernt das Bauteil im Zielstand. Eine einzelne Bestandsöffnung lässt sich über **Öffnung schließen** aus dem Zielmodell nehmen. Eine neu eingezeichnete Öffnung in einer erhaltenen Wand erzeugt einen Durchbruch.
4. Über **Bestand und Umbau** zwischen Bestand, Gelb-Rot und Endstand wechseln. Die weiteren Ansichten Rückbau und Neubau zeigen jeweils ihren Anteil. **Rückgängig** nimmt die letzte Projektänderung zurück. Beim Wechsel der Referenz wird der bisherige Vergleich nach Bestätigung ersetzt.
5. Über **Alle Pläne und CSV sichern** entstehen A3-SVGs, eine Mengenliste und Hinweise. Der Druckmaßstab gilt bei 100 Prozent Ausgabegröße. Achse A–A übernimmt die im Projekt gewählte Schnittlinie oder die Modellmitte. B–B verläuft senkrecht dazu durch die erste betroffene Abbruchwand oder die Modellmitte.

## Kontrollfall

Die Wand 7 wandert im EG um 0,65 m nach Osten, die Tür 12 in Wand 5 um 1,20 m nach Westen. Für Abbruch und Neubau ergeben sich je 1,115692 m³ Wand und 0,226800 m³ für Durchbruch bzw. Schließung. Die Tür wird separat als Stück gezählt. UG und OG bleiben unverändert. Die Bestandsreferenz bleibt bei der Rücknahme und Wiederholung der Änderungen erhalten.

Die Rust-Probe `h1_umbau_datei` verwendet bei gesetzter Variable `KIONOV_UMBAU_ORDNER` den Ordner mit der lokalen Datei `KIONOV-Hanghaus-Ausbau-H1.kplan`. Sie schreibt eine neue Umbauvariante oder prüft eine vorhandene. Sie lädt die Variante und vergleicht den Export mit dem Stand vor dem Speichern. Der zusätzliche lokale Prüfdruck über `node Test/ENT-01/Umbau-Druck.cjs <Exportordner>` ist speziell für diesen synthetischen Testfall ausgelegt. Er verwendet die Referenzmaße und erzeugt fünf Vergleichsblätter und 15 Einzelblätter. Der allgemeine App-Export liefert SVG und CSV.

## Geltungsbereich

Die [Stadt Bozen, Anlage 1 der Bauordnung, Art. 5 Abs. 1 Buchstaben b bis d](https://www.comune.bolzano.bz.it/ocmultibinary/download/9828/245541/2/d356adfa58ebdfd2215aea6c91acd73f.pdf/file/7f20d25bbbbc3221c85a3dbe5989d32e.pdf#page=4) dient als örtliche Referenz für die beeidigte Baubeginnmeldung. Die Gemeinde, das Verfahren und der genehmigte Ausgangsstand müssen projektbezogen geklärt werden. Die drei Darstellungen allein ergeben keine einreichfähige Planung.

Die Grundrisse sind symbolische Wand- und Öffnungspläne. Wandachsen gelten für die Mengen ohne Eckzuschläge. Geänderte Wände werden als vollständiger Ersatz behandelt. Bei teilüberlappenden Öffnungen berücksichtigt die Menge die Differenz. Die gestrichelte Kennzeichnung bezieht sich auf die ganze Öffnung. Die Schnitte zeigen die Änderung des geschnittenen Wandmaterials. Gleichbleibende Geometrie bleibt dort schwarz, auch wenn ein Austausch am selben Ort vorgesehen ist. Öffnungsflügel, Technikpunkte, Geschossdecken, Dach, Treppen, Gelände und Ansichtslinien sind im Wandschnitt ausgeblendet. Für eine Einreichung fehlen unter anderem vollständige Baukörper, Bemaßung, Raumnutzung, Flächen, Fensterangaben und die Prüfung durch die zuständige Fachperson.

## Prüfung am 14. Dezember 2026

Im abschließenden Workspace-Lauf bestanden 905 Tests, davon 791 in der App, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern. Die sieben gezielten Rust-Tests liefen mit aktivierter H1-Dateiprobe. Sie prüfen unter anderem den Mengenabzug, die Türverschiebung, das Schließen einer Öffnung, eine nach Rücknahme ungültige Bestätigung und die Grundrisswerkzeuge. Der Dialog wurde im egui-Test mit 1024 × 620 und 1440 × 900 erzeugt. [Umbau-Pruefen.py](Umbau-Pruefen.py) bestätigte im unabhängigen SQLite-Vergleich alle 53 Ausgangsobjekte samt Kennungen und die beiden Verschiebungen. Der Export enthält 21 SVGs und die Mengenliste. Im [H1-Prüfdruck](Umbau-Druck.cjs) entstanden 20 A3-Seiten. Die erste Seite vergleicht das EG im Maßstab 1:125. Das einzelne Gelb-Rot-Blatt liegt auf Seite 7 in 1:100. Die gerenderten Blätter 1, 2 und 7 wurden visuell kontrolliert.

Unter Windows war der bisherige Einstieg durch die laufende Anwendung belegt. Der neue Build wurde aus dem aktuellen Linkergebnis separat als KIONOV-plan-Umbau.exe gestartet. Inhaltsgleichheit wurde über den Hash geprüft. Das Fenster reagierte und die Anwendung bestätigte den Umbaupfad nach dem Laden über zuletzt.json. Für die zusätzliche EXE war die direkte Windows-Fenstersteuerung nicht freigegeben. Die abschließende Sicht- und Bedienprobe in diesem Fenster sowie die Fachprüfung der Pläne sind offen. Die ursprüngliche EXE und die bisherige H1-Ausbaudatei blieben erhalten.

## Erweiterte Umbauakte am Hanghaus H1

Über **Bestand und Umbau** öffnet sich bei einem Projekt mit Akte die Standübersicht. Bei älteren Projekten führt **Umbauakte** zur ersten Aufnahme. Für die spätere Bearbeitung das Projekt nach dem Festhalten mit Strg+S speichern. Die fiktive Akte illustriert das Verfahren in Bozen. Es liegen keine genehmigten oder vermessenen Originaldaten vor.

| Revision | Quelle und Unterschied |
|---|---|
| R1 | Fiktiver Genehmigungsplan P01 mit UG, EG und OG |
| R2 | Synthetisches Aufmaß M01, Tür 11 liegt 120 mm weiter östlich. Die offene Entscheidung lautet „Nachmessen“. |
| R3 | Küche, Teilabbruch Wand 9 von 1,10 bis 2,60 m ab Wandanfang |
| R4 | Innenumbau, Wand 7 um 650 mm nach Osten, Tür 12 um 1200 mm nach Westen versetzt |
| R5 | R4 zuzüglich Ostanbau mit 3,30 m Länge, 3,00 m Tiefe, drei Wänden, Tür, Fenster, Bodenplatte und Flachdach |

1. **Plan ↔ Aufmaß** wählt R1 und R2. Die Entscheidung ist an Quellrevision, Zielrevision und Objektschlüssel gebunden. Sie ändert keine Geometrie. **Von als Bestand setzen** bestimmt die Arbeitsreferenz. **Von als Entwurf laden** lädt den linken Stand nach Bestätigung und legt den bisherigen Entwurf als zusätzliche Variante ab.
2. **Eingriffe** arbeitet immer im aktiven Geschoss des aktuellen Entwurfs. Nummern im aufklappbaren Verzeichnis nachschlagen. Für die Wiederholung im EG R2 laden. Teilabbruch an Wand 9 eintragen, prüfen und übernehmen. Danach Versatz und Anbau ergänzen. Für H1 liegt der Anbaubeginn 5,30 m nach dem Anfang von Wand 2. Die allgemeine Zeichenfunktion für ergänzende Wände, Fenster, Öffnungsschließung und vollständigen Abbruch ist unter **Planwerkzeuge** erreichbar.
3. **Lokal vorschlagen** sendet Auftrag und bis zu 120 Wände und Öffnungen des Geschosses an das lokale Modell. Der Agent ergänzt eine editierbare Liste. Zeilen korrigieren, abwählen oder verwerfen. **Auswahl prüfen** erzeugt die Vorschau. Erst **Geprüfte Schritte anwenden** ändert das Modell. Die gemeinsame Rücknahme erfolgt im Plan mit Strg+Z. Ein zweiter Anbau an derselben Stelle und Teilabbruch durch vorhandene Öffnungen werden zurückgewiesen.
4. **3D und Fassaden** zeigt die gewählten Stände im selben Koordinatensystem. Modell in 3D ziehen, Dach ausblenden oder Geschosse trennen. A–A übernimmt die aktuelle Schnittlinie, B–B die dazu senkrechte Achse. Die senkrechten Projektionen nutzen die Projektrichtungen. Gelände dient als neutraler Hintergrund.
5. **Ausgabe** schreibt eine lokale, eigenständige Umbauakte.html, SVG-Arbeitspläne und CSV-Dateien. Die HTML-Mappe in A3 quer mit 100 Prozent und Hintergrundfarben drucken. Der separate Prüflauf erstellt daraus ein PDF. Raumflächen und Außenachsmaße werden aus dem gewählten Modellpaar neu berechnet. Die Eingriffsmengen betreffen Wandvolumen, Öffnungen und Planobjekte. Abbruchvolumen auf der Wandachse, ohne Eckkorrektur.

### Reichweite

Die Akte umfasst bis zu 48 Teilmodelle mit Zeichnung, Geschossen, Gelände, Baukörpern, Wand- und Fensteraufbauten, Raumdaten und Kennungen. Weitere Fachinformationen, Medien und Dokumente sind kein Teil des Revisionsarchivs. Der Import erwartet denselben Koordinatenbezug und fortgeführte Bauteilkennungen. Unabhängig neu gezeichnete Bestände müssen vor dem Vergleich zugeordnet werden. Der Ostanbau setzt eine gerade, nach Süden orientierte EG-Ostwand und freie Grundstücksfläche voraus. Gründung, Baugrube, Anschlüsse und Statik bleiben fachlich zu planen.

Der räumliche Vergleich wertet sichtbare Oberflächen mit 2 mm Tiefentoleranz aus. Ein Bauteiltausch am exakt gleichen Ort und verdeckte Schichten lassen sich auf diese Weise nicht sicher erkennen. Fassaden und Gebäudeschnitte sind Rasteransichten ohne Maßstab. Geschnittene Wand- und Deckenkörper haben Schnittflächen, freie Dachkörper und Geländemodelle erscheinen als angeschnittene Oberflächen. Für maßstäbliche Wandschnitte gibt es die SVG-Ausgabe. Vollständige Maßketten, Höhenkoten, Regelprüfung und unabhängige Abnahme sind offen.

### Reproduktion der Umbauakte

Für den lokalen Test auf einem freigegebenen synthetischen H1-Stand den Ordner mit KIONOV-Hanghaus-Ausbau-H1.kplan in KIONOV_H1_AKTE setzen. Der Test lässt das Original und eine bereits vorhandene Umbauakte unangetastet. Jeder Ausgabelauf erhält einen eigenen Ordner. Ohne diese Variable werden nur die unabhängigen Beispiele geprüft. KIONOV_AKTE_LIVE aktiviert zusätzlich den echten lokalen Modellaufruf.

```powershell
$env:KIONOV_H1_AKTE=(Resolve-Path ../../output).Path
$env:KIONOV_AKTE_LIVE='1'
cargo test --locked --offline -p kionov-plan -- akte_ --nocapture
node Test/ENT-01/Umbauakte-Druck.cjs ../../output/H1-Umbauakte-Plaene
```

Der Drucktest benötigt Playwright und Edge. Bei einem weiteren Lauf den neu gemeldeten Ordner verwenden. Kontrollwerte für R2 → R5 sind 0,504 m³ Teilabbruch von Wand 9, ein Fenster 61 in Wand 59 und 8,100 m² Fläche im Anbau bis zur Innenkante. Die zusammengelegte Fläche im EG ist mit 44,664 m² bis zur Achse ausgewiesen. Diesen Wert vor der Nutzung als Nettofläche prüfen.

Die Offline-Druckprobe vom 14. Dezember 2026 ergab 19 A3-Seiten, sieben geladene räumliche Ansichten und 36 Flächenbeschriftungen. Der automatisierte Test prüft die Seitenbegrenzung und die Revisionsangaben. Sichtprobe an den Seiten 5, 6, 10, 15, 16 und 17. Der Anbau hat eine Bodenplatte, die Gründung im Hang ist noch offen.

### Ablauf der Gegenproben

Beim ersten Wiederherstellen der Wand nach Teilabbruch hing eine Tür vorübergehend am verkürzten Wandstück. Der Kern setzt jetzt zuerst die Wandachse zurück und hängt die Öffnung dann um. Der Test vergleicht das ganze Zeichnungsdokument mit dem Ausgangszustand. Eine veraltete Vorschau muss nach einem Standwechsel abgewiesen werden.

Der erste KI-Vergleich nutzte ein zu ähnliches Beispiel in der Modellanweisung. Nach dem Wechsel auf eine neue Tür als Beispiel vertauschte das lokale Modell die Achsen. Der Kern leitet die Achse bei einem einzelnen Versatz mit „nach Norden“, „nach Süden“, „nach Osten“ oder „nach Westen“ aus dem Auftrag ab. Er prüft erkennbare Bauteilnummern, separat geschriebene Maße in mm, cm und m sowie den tatsächlich erreichten Versatz. Die Regeln ersetzen keine vollständige Prüfung natürlichsprachiger Aufträge. Andere Formulierungen und komplexe Aufträge erfordern besondere Aufmerksamkeit.

Beim erneuten lokalen Modellaufruf ergab „Versetze Tür 12 um 120 cm nach Westen, Y bleibt gleich.“ denselben Zeichnungsstand wie die manuelle Änderung mit ΔX = −1,20 m und ΔY = 0. Die sechs gezielten Tests bestanden. Beide Ausgaben der H1-Akte für R2 und R5 hatten denselben SHA-256-Wert für die HTML-Mappe.

### Ergänzung zu Treppen und Platten

In den Grundrissen der Umbauakte zeigen dünne Linien die Treppenläufe mit Stufen und Richtung. Gestrichelte Umrisse zeigen Platten, Aussparungen und Dachprojektionen. Die separate Bauteilflaechen.csv unterscheidet erhaltene, entfallende und neue Flächen. Bei geänderten Konturen werden die Bauteile als Ganzes verglichen. Deckungsgleiche Linien können sich überdecken. Für die Flächenbilanz die Liste verwenden. Im H1-Test ergeben sich je 9,900 m² für Bodenplatte und Flachdach des Anbaus und 8,100 m² für den Raum bis zur Innenkante. Die Treppenläufe haben je 4,500 m² Projektionsfläche.

Die vollständige Regression vor der letzten Darstellungsänderung bestand mit 797 App-Tests und 114 Tests der drei Bibliotheken. Am Windows-Einstieg wurden das H1-Modell, der Gelb-Rot-Vergleich, die räumliche Ansicht und der manuelle Teilabbruch geprüft. Der Eingriff an Wand 1 zwischen 1 und 2 m wurde wegen Öffnung 16 abgelehnt und verworfen. Ein Prüfhinweis blieb zunächst nach dem Verwerfen sichtbar. Die überarbeitete Fassung löscht ihn beim Entfernen der Zeile. Nach dem Wechsel zur erweiterten Grundrissdarstellung wurden die EG-Pläne erneut auf A3 gesichtet.

Nach dem Einbau der Konturen bestanden alle 13 Tests im Modul phasen mit aktivem H1-Dateitest. Zwei neu erzeugte HTML-Mappen für R2 und R5 waren bytegleich. Die letzte Windows-Fassung öffnete das H1-Modell im EG. Die erneute Bedienprobe im letzten Fenster endete wegen paralleler Benutzereingabe. Der erweiterte Vergleich wurde zusätzlich im Druck und im automatisierten Dialogtest kontrolliert.

## H1 · Maßketten und Bauablauf

Der Test h1_bauzeit lädt die bisherige Akte mit fünf Ständen und legt eine separate Datei an. **Bestand und Umbau → Bauablauf** arbeitet am aktuellen Entwurf im aktiven EG. Unter **Modellstände** wählt man die Vergleichsstände. **Maßketten** stellt die Wandabschnitte beider Stände in Millimetern gegenüber. **Ausgabe** schreibt das Planpaket. Für die gezeigte Gesamtänderung R2 mit R11 vergleichen.

| Stand | Inhalt |
|---|---|
| R6 | Sicherung des Anbaus vor der Gründung |
| R7 | Fundamentstreifen an W58, W59 und W60 |
| R8 | Ausgangslage vor dem temporären Eingriff |
| R9 | Ab Tag 1 ist die Öffnung von Tür 11 vorübergehend geschlossen |
| R10 | Ab Tag 3 wird Fenster 16 bei gleicher Mitte von rund 1,523 auf 1,250 m geändert. Die Tür bleibt geschlossen. |
| R11 | Ab Tag 6 ist die Tür wieder in ihrer ursprünglichen Lage vorhanden. Die geänderte Fensterbreite bleibt. |

Die Zeitangaben gelten je Baufolge. Ein Tag vor Beginn zeigt die Ausgangslage. Der Wechsel erfolgt einschließlich des angegebenen Tages. Jede Folge erzeugt nach der Vorschau vier zusammenhängende Revisionen. Strg+Z nimmt die Übernahme als Ganzes zurück. Die Provisorien werden geometrisch als geschlossene Öffnung dargestellt. Es erfolgt keine Planung der Schutzeinrichtung oder Freigabe der Rettungswege. Der Fenstertausch ist eine Änderung der Öffnungsgeometrie unter gleicher Kennung.

### Geometrie und Gegenprobe

Die Parameter sind synthetische Entwurfsannahmen. Die gemeinsame Oberkante liegt an der Unterseite der Bodenplatte bei −0,220 m. Die Unterkante liegt im Beispiel bei −3,120 m. Die Achsen laufen mit den drei Außenwänden mit. Im Anschlussbereich bleiben 0,200 m ab der Bestandsachse frei. Zwei Streifen von je 3,100 m und ein Streifen von 2,700 m schließen ohne doppeltes Eckvolumen aneinander an. Mit 0,600 m Breite und 2,900 m Höhe ergibt die unabhängige Volumenrechnung 15,486 m³. Die vorhandene Platte mit 2,178 m³ wird nur einmal gezählt. Im Test verschiebt eine zusätzliche Plattendicke von 50 mm die Oberkante um 50 mm nach unten.

Der Assistent prüft die Eckpunkte und die Achsmitte jedes Streifens am Bestandsgelände sowie die Grundstücksgrenzen. Der tiefste der 15 Stichprobenpunkte liegt bei rund −0,634 m. Diese Kontrolle ersetzt weder ein Baugrundgutachten noch eine Bemessung oder die Prüfung der bestehenden Fundamente. Die Höhen und Breiten sind frei änderbare Testwerte. Der Assistent ist auf die rechteckige H1-Ostplatte und ihre Wandrichtungen ausgelegt.

Die A3-Mappe enthält die Maßketten an allen vier Seiten von Bestand und Ziel, Höhen ab Projekt-Null und Wandprotokolle. Der Achsanfang bestimmt die Richtung. Öffnungsbreiten werden zuerst auf Millimeter gerundet. Die anschließenden Wandabschnitte gleichen Rundungsreste aus. Die Summe der daraus gebildeten Abschnitte muss die gerundete Wandlänge ergeben. Die Maße beziehen sich auf das Modell. Die zusätzliche A2-Ausgabe enthält den Gründungsplan mit Schnitt und Mengen.

### Prüfprotokoll vom 14. Dezember 2026

Aus dem Ordner Plan-Rust mit dem vorhandenen synthetischen H1-Ausbau zuerst die Ausgangsakte erzeugen. Falls diese schon vorliegt, genügt der zweite Testlauf. Die Ausgabe des Tests nennt den neu angelegten Ordner. Den Pfad im letzten Befehl für jeden Lauf anpassen.

```powershell
$env:KIONOV_H1_AKTE=(Resolve-Path ../../output).Path
cargo test --locked --offline -p kionov-plan -- akte_h1_gesamt --nocapture
cargo test --locked --offline -p kionov-plan -- phasen:: --test-threads=3 --nocapture
node Test/ENT-01/Umbauakte-Druck.cjs ../../output/H1-Bauzeit-02
```

Im vollständigen Workspace-Lauf bestanden 913 Tests, davon 799 in der App, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern. Der separate Lauf mit den H1-Dateien bestand alle 15 Phasentests. Die Gegenprobe mit der alten Druckmappe scheiterte wie erwartet an der um einen Millimeter zu kleinen Breite von Fenster 16. Beim Wiederöffnen stimmen Zeichnung und Register mit den gespeicherten Daten überein. Die Tage 0, 1, 2, 3, 5 und 6 liefern R8, R9, R9, R10, R10 und R11. Ein zweites Fundament auf derselben Platte, zu geringe Tiefe und widersprüchliche Termine wurden abgewiesen. Rücknahme und Wiederherstellung wurden für beide Maßnahmen geprüft.

Der Offline-Drucktest in Edge prüft 58 lückenlose Wandmaßketten und 54 Öffnungseinträge über beide Modellstände. In W1 ergeben Fenster 16 und 17 im Bestand 1523 und 1553 mm. Das Protokoll im PDF bestätigt diese Maße. Der Test berechnet zusätzlich aus den exportierten Endpunkten, Breiten und Höhen die Streifenvolumina und prüft auf doppelt belegte Eckflächen.

24 Seiten A3 quer, sieben geladene Modellbilder, sechs Höhenmarken und 36 Raumstempel. Kein Blatt überschreitet im Drucklayout seinen Rahmen. Sichtproben an EG, Schnitt A–A, Wandprotokoll, Bauablauf und dem separaten A2-Gründungsblatt. Poppler meldete lokal eine fehlende Anzeigeschrift Symbol. Der Gründungsplan verwendet Helvetica und Helvetica-Bold und war in der gerasterten Vorschau lesbar. Ein Papierausdruck und die unabhängige fachliche Abnahme stehen aus.
