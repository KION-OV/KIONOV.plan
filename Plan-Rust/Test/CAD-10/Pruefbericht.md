# CAD-10 · Fenster und Türen von Hand und mit Auftrag ändern

Geprüft wurde die lokale Windows-Version mit Bauteilgriffen (`../../KIONOV-plan-0.9.9-Bauteilgriffe.exe`, lokal). Ihre SHA-256-Prüfsumme ist `7943C1C3E2849A889E9E07E87CB93D5F319A3450A040ADA59EF1ED179F3FE986`. Der Einstieg und die Maße für den eigenen Versuch stehen in [Bauteilgriffe](Bauteilgriffe.md). Alle Gebäude sind synthetisch.

## Ergebnis am Fenster

Im Erdgeschoss wird das Ostfenster 125 im Anbau an Wand 122 bearbeitet. Die Ausrichtung folgt der tatsächlichen Wandachse. Die Öffnung ist im Ausgangszustand 2.800 × 1.580 mm groß. Die Oberkante liegt 2.300 mm über dem Fußboden. Beide Laibungen rücken beim Ändern der Breite um je 100 mm nach innen.

| Stand | Brüstung | Breite × Höhe in mm | Öffnungsfläche | Netto-Volumen des IFC-Wandkörpers |
|---|---:|---:|---:|---:|
| Ausgang | 720 mm | 2.800 × 1.580 | 4,424 m² | 4,88736 m³ |
| Vorschlag | 1.050 mm | 2.600 × 1.250 | 3,250 m² | 5,31000 m³ |
| Handkorrektur | 1.080 mm | 2.600 × 1.220 | 3,172 m² | 5,33808 m³ |
| Nach dem Bearbeiten der Tür | 1.080 mm | 2.600 × 1.220 | 3,172 m² | 5,33808 m³ |

Die Freigabe ermittelt zusätzlich die Änderung der konstruierten Schichten mit Laibungen. Dafür zeigt die kleine Ansicht (`0.9.9-Fenster-02/720-Sturzpruefung.png`, lokal) +0,444413 m³. Das vergleichbare idealisierte IFC-Wandprisma ergibt +0,45072 m³. Beide Bezugsgrößen sind voneinander zu unterscheiden. Die Differenz von 0,006307 m³ ist für die Mengenprüfung relevant.

Die unabhängige Prüfung mit IfcOpenShell 0.8.5 umfasst die IFC4-Regeln sowie die tatsächliche 3D-Geometrie. Am Vorschlag beträgt das Außenmaß des Rahmens 2.562 × 1.212 mm nach Abzug der umlaufenden 19 mm Montagefuge. Seine Unterkante liegt bei 1.069 mm, die Oberkante bei 2.281 mm. Die Eckpunkte in der IFC-Datei stimmen mit der berechneten Einbaulage überein. Das lokale Detail mit 94 mm Rücksprung bleibt erhalten. Der Türanschlag ist auch bei rückwärts gerichteter Wandachse fixiert. Der Prüfer liest außerdem die SQLite-Datei, Fensterliste, SVG und DXF. Ein Durchlauf schreibt sieben Revisionen und lädt jede Fassung erneut.

[Prüfer](Pruefen.py) · Berechnung und Übergänge (`0.9.9-Fenster-02/Schritte.json`, lokal) · Fensterliste nach der Korrektur (`0.9.9-Fenster-02/Korrektur-Fenster.csv`, lokal) · IFC (`0.9.9-Fenster-02/Korrektur.ifc`, lokal) · Ausgangsprojekt (`0.9.9-Fenster-02/Wand-122.kplan`, lokal)

## Bedienung und KI

Die Tests beginnen auch mit einem leeren Plan. Über echte Zeigerereignisse im egui-Testfenster entstehen Haus, Öffnung und Änderung. Das gilt für die Suche, die Bearbeitung über die Eigenschaften und das Auslösen am Griff. Die Bildserie aus der gestarteten Windows-Anwendung umfasst 141 Zustände in sieben Fenster- und Skalierungskombinationen. Für das Paket wurden die wichtigsten Zustände manuell gesichtet.

Griff in 3D (`0.9.9-Fenster-02/1440-100-Griff.png`, lokal) · Schnitt (`0.9.9-Fenster-02/1280-Bruestung.png`, lokal) · Ansicht (`0.9.9-Fenster-02/720-Fensteransicht.png`, lokal) · Grundriss (`0.9.9-Fenster-02/720-Fensterachse.png`, lokal) · Tür (`0.9.9-Fenster-02/720-150-Tuergriff.png`, lokal) · Höhenkonflikt (`0.9.9-Fenster-02/720-150-Hoehenfehler.png`, lokal)

Der echte lokale Sprachmodellversuch (`0.9.9-Lokal-01/Schritte.json`, lokal) mit Qwen3.5-9B über kionov-local im Entwicklungsstand Massgriff-1 benötigte 67,39 Sekunden. Ein freier Text führte zum selben überprüften Änderungssatz wie die manuelle Eingabe. Die nachträgliche Handkorrektur, Ablehnung, ein unzulässiger Sturz, ein veränderter Ausgangsstand und ein zwischenzeitliches Rückgängigmachen sind getrennt geprüft. Das ChatGPT-Konto wurde in diesem Versuch nicht verwendet.

Der optimierte Lauf war mit 46 Tests im Aufmaßkern, 50 im Geometriekern und 695 in der Anwendung erfolgreich. Die getrennte Durchbruchsprobe derselben Binärdatei lief ebenfalls über sieben Revisionen. Der Flächenabzug nach Änderung des Schachts blieb dabei erhalten. Geprüft sind rechteckige Wandöffnungen mit den genannten Haltebedingungen. Direkte 3D-Griffe für alle anderen Bauteilklassen, reale Montagebedingungen, unabhängige Büroprüfung und vollständige Ausführungsfreigabe bleiben offen.
