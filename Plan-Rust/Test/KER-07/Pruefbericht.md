# Änderungsverlauf über zwei Geschosse

**0.9.9 · Windows, synthetisches Wohnhaus und zwei Büroparks**

Der [Bedienweg](Verlauf.md) führt von der Suche in die Eingabe, Vorschau, Korrektur und Übernahme. Das Rust-Modell und die separate Gegenrechnung benutzen metrische Werte. Die Anzeige im Werkzeug ist in Millimetern.

## Vergleich am Wohnhaus

Ausgangspunkt sind 116 zeichnerische Objekte. Im EG bewegt sich Fenster #125 auf Wand #122 um 125 mm zum Wandende. Die Y-Koordinate des ersten Endpunkts steigt von 2.800 auf 2.925 mm. Im Obergeschoss wandert Fenster #57 auf der entgegengesetzt ausgerichteten Wand #41 um 175 mm zum Wandende. X sinkt von 2.800 auf 2.625 mm. Die beiden Kennungen, Wandbezüge, Breiten, Höhen und Brüstungen bleiben gleich.

| Dateistand | Aktion | Geschriebene Objektzeilen | Prüfung |
|---|---|---:|---|
| 1 | Ausgangsstand | 116 | Alle Objekte lesbar |
| 2 | Erster gemeinsamer Auftrag | 2 | Beide Versätze sichtbar |
| 3 | Einmal zurück | 2 | Derselbe Modellinhalt wie Stand 1 |
| 4 | Einmal wiederholen | 2 | Derselbe Modellinhalt wie Stand 2 |
| 5 | Zurück und neuer Auftrag | 1 | #125 wieder +125 mm, #57 jetzt −100 mm |

Bei Stand 5 ändert sich gegenüber dem zuletzt gespeicherten Stand nur das Fenster im Obergeschoss. Alle fünf Revisionen bleiben in der Datei verkettet. Die Sitzung führt ihre eigenen Nummern. Die Wiederholung des ursprünglichen Schritts steht nach der Verzweigung nicht mehr zur Verfügung.

Die Prüfungen verwerfen eine Öffnung außerhalb der Wand, eine unpassende Revision sowie die Rücknahme bei einem inzwischen geänderten Brüstungswert. Im Vorschaufenster führt eine später geänderte Auswahl zu einer neuen Prüfung. Eine abgewählte fehlerhafte Zeile blockiert die übrigen zulässigen Änderungen nicht. Der Test vergleicht Eingaben per Tabelle, deutschem Auftrag und italienischem Auftrag. Ein eingespeistes Transkript prüft den Übergang zum manuellen Kontrollfeld. Ein gesprochenes Diktat mit Mikrofon war kein Teil dieser Prüfung.

## Speicher für die Geometrie im Verlauf

| Objekte | Einzelschritte | Im Verlauf | Geometriewerte | Frühere Geometriekopien | Jetzt |
|---:|---:|---:|---:|---:|---:|
| 107.904 | 102 | 100 | 200 | 97.113.600 B | 14.400 B |
| 500.000 | 12 | 12 | 24 | 17.280.000 B | 1.728 B |

Die Berechnung multipliziert die gehaltenen Objektzahlen mit der Größe des Rust-Geometrieobjekts im getesteten Build. Sie vergleicht ausschließlich die Zeichnungsgeometrie des aktiven Geschosses im Verlauf. Kennungen, Indizes, Verwaltungsdaten, aktuelle Zeichnung, Vorschau, geänderte Fachbereiche und GPU-Puffer sind nicht enthalten. Die App hält für die Prüfung eines Auftrags noch eine Arbeitskopie des Modells. Die Messung belegt keinen entsprechenden Rückgang des gesamten Arbeitsspeichers.

Die Objekte werden mit ihrer stabilen Kennung, dem Wert vor und nach der Änderung und der Position im Geschoss abgelegt. Unveränderte Geschosspläne werden übersprungen. Für manche Fachdaten werden noch ganze geänderte Abschnitte gespeichert. Der Verlauf gilt für höchstens 100 Schritte je Sitzung. Dateien bewahren ihre SQLite-Revisionskette, die Sitzungshistorie wird beim erneuten Öffnen nicht fortgesetzt.

## Laufzeiten der Modelloperationen

| Objekte | Einsetzen Median / P95 | Zurück Median / P95 | Wiederholen Median / P95 |
|---:|---:|---:|---:|
| 107.904 | 7,62 / 10,85 ms | 4,8 / 30,7 µs | 4,7 / 10,5 µs |
| 500.000 | 53,33 / 69,26 ms | 7,95 / 71,5 µs | 6,95 / 14,5 µs |

Der Stand 0.9.9-Fenster mit SHA-256 `BED4BE3E5C9586AB44F2F6FEB774E904E446881CF1282F3531E27037A968CEB4` wurde optimiert unter Windows ausgeführt. „Einsetzen“ umfasst eine Kopie des vorbereiteten Eingabestands und die Übernahme mit Prüfung. Rücknahme und Wiederholung messen das Anwenden des gespeicherten Schritts. Die Kontrolle des vollständigen Ergebnisses folgt außerhalb der Zeitmessung. Alle Werte sind Modellzeiten ohne Bildaufbau, Dateiablage und Zeigerinteraktion. Die Stichprobe des Komplexmodells ist klein.

## Gegenprobe

Die Parameteroption `--journal-test` erzeugt einen freien Ordner mit den Modellständen und dem protokollierten Verlauf. Der Aufruf `python Test/KER-07/Pruefen.py 0.9.9-02` prüft die komplette Schrittliste, die Geometrie beider Endpunkte, die Referenzbeziehungen, die Verknüpfung der Revisionen und die Integrität der SQLite-Datei. Median und 95. Perzentil der Arbeitsschritte stehen in der Auswertung. Für die Zeit bis zur Darstellung gilt die gesonderte [GPU-Prüfung](../GPU-05/Pruefbericht.md).

Modell mit fünf Revisionen (`0.9.9-02/Zwei-Geschosse.kplan`, lokal) · Schrittliste (`0.9.9-02/Schritte.json`, lokal) · Unabhängige Kontrolle (`0.9.9-02/Gegenrechnung.json`, lokal) · [Auswertung](Pruefen.py)
