# Erdarbeiten · Prüfung am lokalen Wohnhaus

**BIM-08 · 0.9.9 Baugrund** hat die fünf synthetischen Mengenfälle bestanden. Das ausführbare Programm öffnet das Wohnhaus, legt die Geländevarianten über den Dialogzustand an, speichert, öffnet erneut, nimmt zurück und erzeugt die Dateien für eine getrennte Nachrechnung. Die [Bedienung](Gelaende.md) beschreibt den Einstieg.

| Fall | Überdeckung in m² | Abtrag in m³ | Auftrag in m³ | Abtrag abzüglich Auftrag in m³ |
|---|---:|---:|---:|---:|
| Waagerechter Keil (`0.9.9-Keil-02/Keil/Erdarbeiten.svg`, lokal) | 96 | 36,000 | 36,000 | 0 |
| Teilfläche (`0.9.9-Keil-02/Teilflaeche/Erdarbeiten.svg`, lokal) | 24 | 24,000 | 0 | 24,000 |
| Gefälle mit Ausgleich (`0.9.9-Keil-02/Ausgleich/Erdarbeiten.svg`, lokal) | 96 | 33,129 | 33,129 | 0 |
| Händisch 125 mm höher (`0.9.9-Keil-02/Korrektur/Erdarbeiten.svg`, lokal) | 96 | 27,401 | 39,401 | −12,000 |
| Hofwiese am Wohnhaus (`0.9.9-Keil-02/Hofwiese/Erdarbeiten.svg`, lokal) | 480 | 104,859 | 65,619 | 39,240 |

## Wie die Mengen geprüft wurden

Der Rust-Kern schneidet die projizierten Dreiecke beider Oberflächen paarweise. Er teilt die entstandenen Polygone nochmals entlang der Stellen mit gleicher Höhe. Auf jedem Teildreieck wird die lineare Höhendifferenz über die Fläche integriert. Die Ausgabe behält die beiden Dreiecksnummern und jedes Höhenpaar. Die gemeinsame Kante hat keine Fläche. Doppelte Dreiecke im selben Netz und Widersprüche im Höhenverlauf werden vor der Bilanz abgefangen.

Die [Gegenrechnung](Pruefen.py) verwendet analytische Integrale über Rechtecke, unabhängig von den Dreiecksgrenzen im Programm. Für die Hofwiese wird der zusätzliche Höhenverlauf über drei Streifen rekonstruiert. Er erreicht bei Y = 3 m einen Zuschlag von 330 mm. Das Planum beginnt bei 128,55 m, steigt um 0,7 % in X und fällt um 1 % in Y. Die Nachrechnung prüft außerdem jede Zeile der CSV-Dateien und die beschrifteten SVG-Flächen. Die größte numerische Differenz der kontrollierten Größen lag bei 3,25 × 10⁻¹² oder darunter. Diese Rechendifferenz sagt nichts über die Genauigkeit einer Vermessung vor Ort aus.

- Bei der ersten Probe fallen auf jeder Hälfte des 12 × 8 m großen Keils im Mittel 0,75 m Höhenunterschied an. 48 × 0,75 ergibt jeweils 36 m³.
- Beim versetzten Ziel sind 72 m² Bestand und 48 m² Ziel ohne Gegenfläche. Der Dialog verhindert die Übernahme, bis diese Ränder bestätigt sind.
- Beim Ausgleich liefert der lokale Maßauftrag dieselben Höhen wie die direkte Eingabe. Das Anheben des Bezugspunkts um 0,125 m über 96 m² verändert den Saldo um genau −12 m³. Die Auftragshöhe 128,92 m und die korrigierte Höhe 129,045 m bleiben getrennt erhalten.

## Dateien, Oberfläche und Wiederherstellung

Die Hofwiese (`0.9.9-Keil-02/Hofwiese.kplan`, lokal) enthält die synthetischen 16 Punkte mit drei Bruchlinien. Baugrund.kplan (`0.9.9-Keil-02/Baugrund.kplan`, lokal) enthält die erste Messung, die Teilfläche, deren Rücknahme, den Ausgleich und die manuelle Korrektur. Die fünf Revisionen wurden über SQLite geprüft. Die 116 CAD-Objekte wurden beim ersten Speichern geschrieben. Die vier Änderungen am Standort schrieben keine dieser Objektzeilen neu. Ein veralteter zweiter Entwurf wurde zurückgewiesen.

Der Test mit Zeigerereignissen prüft den Weg von der Suche bis zur Übernahme, zur Korrektur, zum Verwerfen des ersten Auftrags und zur gemeinsamen Rücknahme. Die Windows-Fensterprobe erzeugte in sieben Größen und Skalierungen jeweils 83 Bilder. Hier sind Geländebilanz (`0.9.9-Keil-02/1440-100-Erdarbeiten.png`, lokal), Höhenlinien (`0.9.9-Keil-02/1280-Hoehenlinien.png`, lokal), Teilüberdeckung (`0.9.9-Keil-02/720-150-Teilflaeche.png`, lokal), Auftrag (`0.9.9-Keil-02/720-Gelaendeauftrag.png`, lokal), Freigabe (`0.9.9-Keil-02/720-Gelaendepruefung.png`, lokal) und 3D (`0.9.9-Keil-02/1280-GelaendeImHaus.png`, lokal) gesichert. Die Bildschirmproben und die Mengenfälle verwenden unterschiedliche Ansichten desselben Beispielhauses.

## Reproduzieren

Im lokalen Quellverzeichnis von Plan-Rust unter Windows ausführen. Die App wählt einen neuen Prüfunterordner. Die getrennte Prüfung liest dessen Kennung aus `Letzter.txt`. Die Anleitung bezieht sich auf den lokalen Build, der den zugehörigen Quellordner kennt.

```powershell
.\KIONOV-plan-0.9.9-Baugrund.exe --gelaende-test
python .\Test\BIM-08\Pruefen.py
```

Prüfergebnis (`0.9.9-Keil-02/Gegenprobe.json`, lokal) · Auftrag und Vorschlag (`0.9.9-Keil-02/Pruefung.json`, lokal) · Teilflächen der Hofwiese (`0.9.9-Keil-02/Hofwiese/Erdarbeiten.csv`, lokal)

**Geprüfter Programmstand** · SHA-256 `73C0B5C15AAA67E6FFCEA590AA27BB0E3AA1676E11AA2D92DB087F93E3ABAEF8` · 695 von 695 Rust-Tests, davon 46 für das Aufmaß, 19 für Geometrie und 630 für die Anwendung. Die neue Arbeitskopie `Lokal/Uebungen/Hofwiese-0.9.9.kplan` wurde über den normalen Windows-Dateieinstieg geöffnet und im letzten Projektpfad bestätigt.

**Offen** bleiben Messungen an freigegebenen realen Grundstücken, die fachliche Abnahme der Erdarbeiten sowie Linux und das Grat-Fenster. Aus den Zahlen folgen keine Aussagen zu Verdichtung, Transport oder Bodenbeschaffenheit.
