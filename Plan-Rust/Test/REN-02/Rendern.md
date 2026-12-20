# Rendern im Gebäudeentwurf

In der 3D-Ansicht oben links **Rendern** wählen. Über **Strg+K → Rendern** geht es auch aus dem Grundriss. Das Bildfenster verwendet den aktuellen Entwurf. Alle Bildvarianten lassen Grundriss, Schichten, Fenstermaße, Mengen und Projektfreigaben unverändert.

## Eine Außenansicht in vier Schritten

1. **Gebäude** zeigt das Haus mit Dach, **Ohne Dach** legt das oberste Geschoss frei. **Geschoss** zeigt die aktuelle Ebene. Wenn eine Wand oder die Giebelfläche im Modell fehlt, zuerst im Plan ergänzen. Für das frühere Satteldach-Beispiel gibt es **Strg+K → Giebel schließen**. Echte offene Stellen bleiben auch im Bild offen.
2. Unter **Kamera → Augenhöhe** bleiben die Vertikalen lotrecht. Ziehe am Bild, um das Haus zu drehen. Mit dem Mausrad zoomst du zum Zeiger, mit Umschalt und Ziehen verschiebst du den Ausschnitt. In **Vogelblick** änderst du beim Ziehen auch die Neigung. Unter **Parallel** vergleichst du Größen ohne perspektivische Verkürzung. Doppelklick setzt Zoom und Ausschnitt zurück. **Ausgangsblick** holt die Startkamera zurück.
3. **Licht und Material** öffnet Tageszeit, Sonnenstand, Belichtung, Fensterlicht und Materialmuster. Für einen fairen Vergleich zuerst **Blick für Vergleich merken** drücken. Dann zum Beispiel von Kalkweiß zu Lärche wechseln und unter **Vergleich** die Trennlinie direkt am Bild verschieben. Mit **Zurück** oder **Strg+Z** nimmst du den letzten Bildschritt zurück. **Wiederholen** stellt ihn wieder her.
4. Über **Ausgabe** Bildformat, Rechenverfahren und lange Kante wählen. **Bild berechnen** erzeugt die endgültige Fassung. Erst mit **PNG + Rezept sichern** wählst du den Zielordner. Die App legt für jede Ausgabe einen eigenen Ordner an. Wenn du zum Entwurf zurückwillst, bleibt eine laufende Bildberechnung über **Zum Plan** im Hintergrund erhalten.

**Voralpen** blendet bei der Außenansicht eine erfundene Berglandschaft ein. Sie ist im Glas sichtbar. Die im Modell festgelegten Geländeformen haben Vorrang. Die Kulisse, der frei eingestellte Boden und die ergänzenden Innenlichter dienen der Bildwirkung. Sie sind keine verorteten Grundstücksdaten. Die Sonne orientiert sich am Bildkoordinatensystem. Für einen Besonnungsnachweis fehlen Standort, Kalender und fachliche Abnahme.

## Einen Raum von innen ansehen

**Kamera → Standpunkt** öffnet den Grundriss. Die Kamera sucht zunächst eine freie Sicht auf ein Fenster. Dafür prüft sie mit dem vorbereiteten 3D-Modell auch Blickrichtung, Abstand und die Höhe unter Treppen. Die kleine Karte verwendet die aktuelle Geschosshöhe und zeigt die Blickrichtung. Auf schmalen Bildschirmen wechselst du mit **Bild** und **Einstellen** zwischen Karte und Ansicht.

- Wähle das Geschoss und klicke in die Karte, um die Kamera zu setzen. Ziehe vom gewünschten Standort zum Ziel, um den Blick auszurichten. X und Y sind die Projektkoordinaten in Metern.
- Drehe den Blick am großen Bild. Mit dem Mauszeiger über dem Bild gehst du mit **W A S D** oder den Pfeiltasten jeweils 24 cm. Mit **Umschalt** sind es 5 cm. Du kannst im Plan auch direkt einen anderen Ort wählen.
- Bei Wänden, Türbreiten, Treppenloch und Geschossrand prüft die Schrittsteuerung die eingezeichneten Grundrissobjekte. Die Kamera kann eine ausreichend große Türöffnung passieren. Für die virtuelle Bewegung ermittelt sie den Abstand zur Wandachse mit beidseitiger halber Wandstärke. Unregelmäßige Schichten, Möbel, geneigte Bauteile und einzelne Volumenkörper brauchen eine Sichtprüfung.
- Unter Gelände kann ein Kellerfenster vollständig verdeckt sein. Unter **Licht und Material** kannst du **Kein Sockel** wählen oder die Höhe des Bildbodens ändern. Der ergänzte Bildboden lässt die rechteckige Deckenaussparung des Treppenhauses frei. Bei einem eigenen Geländemodell gelten dessen Höhen. Für einen Lichtschacht muss der untere Anschluss eigens modelliert werden.
- Für ein natürliches Weitwinkelbild zuerst 23 mm Brennweite und 1,55 m Augenhöhe probieren. Bei Außenlicht im Gegenlicht die Belichtung erhöhen. **Augenhöhe**, **Vogelblick** oder **Parallel** führen wieder zur Außenansicht.

## KI für die Bildgestaltung nutzen

In **KI-Rendering** einen Auftrag eintippen oder über **Diktieren** erfassen. Das Transkript vor der Übergabe lesen. Der Auftrag sollte die gewünschte Änderung so konkret wie möglich benennen. Zum Beispiel

> Zeig mir die Fassade in Salbeigrün, das Dach mit roten Ziegeln und die Fenster mit weißen Profilen. Der Himmel soll bedeckt sein. Das Innenlicht ist aus. Der Blick bleibt gleich.

Bei festem Blick sind die Kamerafelder aus dem Antwortformat entfernt. Ein im Grundriss gesetzter Standpunkt bleibt immer fixiert. Der Agent wählt aus den vorhandenen Materialien und Lichtwerten. Er kann in diesem Arbeitsgang weder Bauteile verschieben noch neue Öffnungen in die Fassade setzen.

1. **Lokale KI** übergibt die Aufgabe an das eingerichtete lokale Sprachmodell. **Mit ChatGPT …** bereitet bei eingerichtetem Konto eine eigenständige Prüfung der Textübermittlung vor. Die automatische Zusammenstellung enthält die Bildparameter und deinen Auftrag. Weder das CAD-Netz noch der Grundriss, die Standortkoordinaten oder Fotos werden automatisch mitgesendet. Angaben, die du selbst in den Auftrag schreibst, sind Teil des Textes.
2. Prüfe **Bisher**, **Vergleich** und **Variante**. Unter **Licht und Material** kannst du jedes Material, den Sonnenstand und die Fensterhelligkeit direkt korrigieren. In der Änderungsübersicht siehst du Ausgangswert, Zielwert und bei Korrekturen die ursprüngliche Empfehlung.
3. **Verwerfen** stellt den vorherigen Bildstand wieder her. **Übernehmen** gilt nur für die angezeigten Einstellungen. Bei einem Konflikt mit einer späteren Modelländerung die Bildarbeit abschließen oder verwerfen und den neuen Stand laden.
4. Unter **Ausgabe → Cycles · KI-Entrauschung** verbessert ein neuronales Verfahren das lokal berechnete Bild. Du kannst diese Bildbearbeitung auch nach vollständig manueller Gestaltung nutzen. Die Farb- und Materialentscheidung des Sprachmodells und die neuronale Entrauschung sind unabhängig.

## Ausgabe wählen

| Verfahren | Eignet sich für | Voraussetzung |
| --- | --- | --- |
| KIONOV · GPU | schnelle Varianten, direkte Schatten, Spiegelungen im Glas | unterstützte Grafikkarte |
| KIONOV · CPU | dieselben Einstellungen ohne GPU | lokaler Rust-Bildkern |
| Cycles | indirektes Licht und mehrfache Reflexionen zum Vergleich | unterstützte lokale Blender-Installation |
| Cycles · KI-Entrauschung | ruhigere Flächen bei wenig Abtastungen | Blender mit Open Image Denoise |

Die lange Kante reicht von 1.280 bis 3.840 Pixeln. Für eine erste Auswahl genügen 1.280 Pixel. **Feine Kanten und weichere Schatten** erhöht die Abtastung bei KIONOV. Für Cycles mit KI zuerst 12 Abtastungen pro Pixel probieren, für eine größere Präsentation den Wert erhöhen. Der lokale Blender-Auftrag nutzt vier CPU-Threads. Den Fortschritt kannst du im Fenster verfolgen und mit **Abbrechen** beenden.

## Später weiterarbeiten

Neben `Ansicht.png` liegt `Ansicht.kbild` mit Kamera, Bildformat, Materialwerten, Licht, Verfahren sowie Prüfsummen für das Bild und das Dreiecksmodell. Für **Bildrezept öffnen …** denselben Modellstand und denselben Bildumfang wählen. Ein abweichendes Netz wird erkannt. Die Prüfsumme erfasst die für die Visualisierung erzeugten Dreiecke samt Objekt- und Materialzuordnung. Ein Rezept allein enthält keine Projektdatei.

**Blender-Szene sichern …** erzeugt eine eigenständige lokale `Szene.blend`. Darin liegen Gebäude, Kamera, Materialien und die gegebenenfalls frei ergänzte Umgebung. Das Mesh trägt je Dreieck das Attribut `kionov_objekt`. Manche zusammengesetzten Flächen haben die Kennung 0. Die Datei ist für eine visuelle Weiterbearbeitung gedacht. Änderungen in Blender fließen hier nicht ins Planungsmodell zurück.

**Umfang des Prototyps.** Das Bildfenster begrenzt die Eingabe auf 65.536 Zeichnungsobjekte über alle Geschosse. Für große Projekte bleibt die gewöhnliche 3D-Navigation verfügbar. Die Bildgestaltung verwendet die modellierten Flächen und eine Materialauswahl. Freie generative Fotomontagen und eine automatische Ergänzung unbekannter Gebäudeteile sind nicht enthalten.
