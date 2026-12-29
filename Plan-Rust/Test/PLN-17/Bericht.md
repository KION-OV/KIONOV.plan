# PLN-17 · Boden-, Decken- und Dachplan

**Stand 29. Dezember 2026:** Programm, Tests und Prüfbilder sind geschrieben. Die Tests sind noch nicht gelaufen, die Prüfbilder noch nicht aufgenommen. Beides folgt im gemeinsamen Lauf der Ausführungspläne. Bis dahin hat niemand die Blätter am Bild beurteilt.

Die Sollwerte stehen im [Prüfblatt](Pruefblatt.csv), der Rechenweg in der [Handrechnung](Handrechnung.md). Beide lagen vor dem ersten Programmlauf fest.

## Vier Blattarten

| Blatt | Maßstab | Inhalt |
|---|---|---|
| Bodenplan (BP) je Geschoss | 1:50, 1:20, 1:100 | Aufbau mit Kürzel und Gesamtdicke, Belag, Fläche, Verband und Verlegerichtung, Belagswechsel an Türen und in der Fläche, Fugen, Gefälle mit Kehlen, Abläufe mit Oberkante Rost und Estrichdicke, Sockel, Roh- und Fertighöhe |
| Deckenplan (DP) je Geschoss | 1:50, 1:20, 1:100 | Bekleidung mit Kürzel, Unterkante fertig und roh, lichte Höhe, Abhängung, Raster mit vermaßten Randfeldern, Revisionsöffnungen, Leuchten und Luftöffnungen mit Maßkette je Raum |
| Dachaufsicht (DA) | 1:50, 1:100, 1:200 | Flächen mit Aufbau und Neigung, First, Grat, Kehle, Traufe und Ortgang mit Höhen, Attika, Gefälledämmung mit Dicke und Höhe an jedem Knick, Rinnen, Fallrohre, Abläufe, Notüberläufe, Dachfenster und Durchdringungen, Schornsteine, Gauben, Solarmodule, Begrünung, Absturzsicherung |
| Aufbauten (AU) | 1:10 | Alle Boden-, Wand-, Decken- und Dachaufbauten als Schichtzeichnung mit nummerierter Liste, Baustoff und Dicke. Reicht ein Blatt nicht, folgen weitere Teile. |

Alle vier sind Ausführungspläne nach PLN-18. Legende, Aufbauten mit Schichten, Nordpfeil und Höhenbezug stehen in der rechten Spalte des Blatts. Jede Maßkette geht mit ihren geschriebenen Zahlen an die Prüfung vor der Ausgabe. Abläufe, Fugen, Randfelder, Leuchten und Einbauten im Dach sind dort als Stellen gemeldet, die ein Maß brauchen. Fehlt es, nennt die Prüfung die Stelle.

Bodenplan, Deckenplan und Dachaufsicht tragen Summentabellen neben der Zeichnung. Die Dachaufsicht nennt dort auch Hoch- und Tiefpunkt jedes Dachs, weil ein höheres Dach den Rand eines tieferen verdecken kann. Was im Modell fehlt, steht auf dem Blatt unter den offenen Angaben.

## Was am Modell neu ist

**Verlegung.** Ein Fußboden kann jetzt Verlegerichtung, Verband, Format, Fugen, Gefälle und Abläufe tragen. Der Abschnitt „Verlegung“ steht im Fenster Innenausbau. Fenster und KI-Agent (Fachauftrag Innenausbau, „verlegen“) nutzen dieselbe Fachoperation. Jede Änderung ist ein Schritt für Strg+Z. Kopien, Drehung und Spiegelung von Raumtypen nehmen die Angaben mit. Ältere Projekte öffnen sich ohne diese Angaben, die Blätter nennen sie dann als offen.

**Gefälle.** Der Raumrand bleibt waagerecht auf dem Fertigfußboden. Das eingegebene Gefälle gilt auf dem längsten Weg, kürzere Wege sind steiler. Liegt der Rost tiefer, als der Estrich dick ist, lehnt das Programm die Eingabe ab.

**Treppenöffnung.** Bisher zählte der Innenausbau die Öffnung in der Rohdecke bei Boden und Decke mit. Jetzt zieht er sie ab, ebenso einen Schornstein. Damit ändern sich in Häusern mit Treppe die Mengen des Innenausbaus und die Nettofläche in der IFC-Datei. Im Referenzwohnhaus sind es im Flur 3,861 m².

## Abnahme

| Forderung | Prüfung | Stand |
|---|---|---|
| Jede Fläche trägt genau einen Aufbau oder ist als offen benannt | Test über alle Räume aller Geschosse, Boden und Decke | geschrieben, nicht gelaufen |
| Summen je Belag wie Raumbuch und Mengenliste | B1 bis B5 gegen Planfläche, Raumbuch und Mengenliste | geschrieben, nicht gelaufen |
| Ein Geschoss von Hand | B1 bis B15, D1 bis D10 | geschrieben, nicht gelaufen |
| Geneigte Dachfläche mit Hoch- und Tiefpunkt | G1 bis G8 | geschrieben, nicht gelaufen |
| Flache Dachfläche mit Hoch- und Tiefpunkt | F1 bis F12 | geschrieben, nicht gelaufen |
| Aufbautenblatt vollständig | jedes Kürzel genau einmal | geschrieben, nicht gelaufen |
| Angaben für Legende und Prüfung | jede Kette beschriftet und in der Summe richtig, jede gemeldete Stelle vermaßt | geschrieben, nicht gelaufen |

Die Tests stehen in `src/ausfuehrung/flaechentests.rs`. Die fünf Prüfbilder heißen `Flaechenplan-Boden`, `-Decke`, `-Dachaufsicht`, `-Flachdach` und `-Aufbauten`.

Raumfläche = Beläge + offene Fläche + Öffnung in der Rohdecke + Grundfläche der Wandbekleidungen. Türdurchgänge gehören wie im Raumbuch zu keinem Raum. Wer Belag bestellt, muss sie und den Verschnitt zuschlagen. Der Hinweis steht auf dem Blatt.

## Am Bild zu prüfen

- Stempel, Maßketten und Verlegezeichen in kleinen Räumen im Maßstab 1:50 und 1:100
- Beschriftung der Dachaufsicht, wo Einbauten, Module und Dachlinien dicht liegen
- Führungslinien im Aufbautenblatt bei vielen dünnen Schichten
- Tabellen neben der Zeichnung, Legende und Aufbauten in der rechten Spalte. Der Stand von PLN-18 in diesem Zweig (`6d70900e`) setzt die Spalte noch nicht, sie erscheint erst nach dem Zusammenführen.

## Grenzen

- Leuchten und Luftöffnungen stammen aus dem Grundriss. Elektropunkte aus den Leitungsnetzen zeigt der Deckenplan nicht.
- Der Belagswechsel liegt immer in der Mitte der Wand unter dem Türblatt. Eine andere Lage kennt das Modell nicht.
- In Räumen mit einspringender Ecke lässt sich ein Gefälle erst rechnen, wenn der Boden in Bereiche geteilt ist. Das Blatt nennt das Gefälle dort als offen.
- Dachflächen sind ohne Abzug von Dachfenstern, Kaminen und Gauben angegeben. Der Hinweis steht auf dem Blatt.
- Die Schichten der Begrünung stehen in der Dachaufsicht, nicht im Aufbautenblatt.
- Ohne Gefälledämmung zeigt ein flaches Dach die Neigung des Dachs im Modell und meldet Gefälledämmung und Notentwässerung als offen.
- Die Absturzsicherung zeigt die geplanten Bauteile. Ein Nachweis ist das nicht.
- Die Blätter gehören nicht zum Entwurfssatz aus PLN-05. Sie lassen sich im Planbuch einzeln auflegen. Ob sie im Ausführungssatz von PLN-18 stehen, entscheidet sich beim Zusammenführen.
- Wände, Türen und Fenster bemaßt der Ausführungsgrundriss. Die Prüfung verlangt sie auf diesen Blättern nicht.
