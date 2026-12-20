# Bestehendes und geplantes Gelände vergleichen

Der Entwurf für den Anbau braucht eine feste Höhe. Dietmar möchte sehen, wo dafür Boden abgetragen wird und wo Boden fehlt. Die Mengen gehören zum jeweiligen Bauzustand.

## Arbeitsablauf

Unter **Grundstück → Abtrag und Auftrag** bleibt das Gelände aus dem bestehenden Aufmaß der Ausgangspunkt. Ist noch kein Gelände vorhanden, kann der Planer ein eigenes Punktraster einlesen oder am bekannten Geländekeil beginnen. Rohdaten, Grundstücksgrenzen und Bruchlinien bleiben einsehbar. Das Geländemodul für frühe Varianten verwendet dieselben Messpunkte.

Zwei gleichwertige Wege führen zum Ziel. Aus einer Bezugshöhe und Neigungen entlang X und Y erzeugt der Kern ein durchgehendes Planum. Alternativ wird ein zweites Gelände mit eigener Triangulierung eingelesen. In beiden Fällen zählen nur die im Grundriss überdeckten Flächen. Randkontakte erzeugen keine Mengen. Bereiche ohne Vergleich erscheinen grau. Eine dritte Ansicht zeigt die tatsächlichen Erdarbeiten in der horizontalen Projektion.

## Ansicht und Prüfung

Die große Grundrissdarstellung unterscheidet Abtrag und Auftrag durch Farbe, Richtung und Beschriftung. Die Legende benennt beide. Höhenlinien erscheinen auf Wunsch. Der Zeiger liest das Höhenpaar unter dem Cursor ab. Ein frei wählbarer Höhenabstand und der Zustand bleiben bei der Bearbeitung erhalten.

Rechts stehen Bestand, Entwurf, Neigungen oder Dateiname und die aktuellen Mengen. Bei schmalem Fenster ist ein eindeutiger Wechsel zwischen Fläche und Eingaben erforderlich. Die Freigabe zeigt die überdeckte Fläche, Abtrag, Auftrag, Bilanz, fehlende Bereiche, Ursprung der Höhen und den gewählten Anzeigestand. Änderungen aktualisieren nur die Vorschau. Die Übernahme ist gemeinsam rückgängig zu machen. Eine geänderte Messfläche braucht eine neue Berechnung.

## Abnahme

Ein Keil mit bekannter Höhe und ein teilweise überdecktes Grundstück prüfen die Massen. Zwei unterschiedlich triangulierte Flächen mit demselben Gefälle ergeben null. Kanten oder Eckpunkte auf der Grenze zählen nie doppelt. Höhenlinien auf gemeinsamen Kanten werden nur einmal ausgegeben. Die unabhängige Gegenrechnung kontrolliert CSV, Modell und grafische Ausgabe.
