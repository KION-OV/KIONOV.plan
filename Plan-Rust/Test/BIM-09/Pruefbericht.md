# BIM-09 · Prüfung der Gründung

Der Prüffall stammt aus dem synthetischen Wohnhaus mit Anbau. [Bedienung](Gruendung.md), [Entwurf](Entwurf.md) und [Gründungsblatt](0.9.9-Fundament-03/Fundament-DE.pdf) gehören zusammen. Die Ergebnisse sind für die geometrische Modellierung im Entwicklungsstand 0.9.9 bestimmt.

## Vergleich am selben Modell

| Bauteil | Kontrollrechnung | Volumen |
| --- | --- | ---: |
| Bodenplatte unter dem Keller | 88 m² × 0,22 m | 19,3600 m³ |
| Bodenplatte unter dem Anbau | 24 m² × 0,24 m | 5,7600 m³ |
| Streifen an Kellerwand 78 | 8,00 m × 0,80 m × 0,50 m | 3,2000 m³ |
| Streifen an Anbauwand 122 | 0,70 m × (2,40 m × 0,50 m + 1,80 m × 0,75 m + 1,80 m × 0,45 m) | 2,3520 m³ |
| Einzelfundament um 18° gedreht | 1,40 m × 1,20 m × 0,60 m | 1,0080 m³ |
| **Summe** | **25,1200 m³ in Platten und 6,5600 m³ in Fundamenten** | **31,6800 m³** |

Die Sohlen liegen im selben Projektbezug. Die Platte im Keller endet bei −3,210 m, die im Anbau bei −0,240 m. Im Schnitt A–A sind die angeschnittenen Sohlen bei −3,710 m, −0,840 m und −0,740 m zu sehen. Der Längsschnitt zeigt die beiden Stufen des Streifens am Anbau. Im Kontrolllauf wird der mittlere Abschnitt um 30 mm erhöht. Die Differenz von 0,70 × 1,80 × 0,03 ergibt 0,0378 m³. Anschließend wird das Kellergeschoss 60 mm höher. Die Kellersohle rückt um 60 mm nach unten, die Mengen bleiben gleich.

## Eingabe und Prüfung

- Manuell (`0.9.9-Fundament-03/Schritte.json`, lokal) und mit lokalem Sprachmodell (`0.9.9-Lokal-02/Schritte.json`, lokal) arbeiten am gleichen Ausgangsfall. Der Streifen ist 650 mm breit und enthält eine Stufe bei 4,20 m.
- Beim frei formulierten Auftrag ordnet das Modell `kionov-local` den vierten Wert der Breite und die ersten drei Werte der Anfangshöhe, der Station und der neuen Abschnittshöhe zu. Laufzeit des Modellwegs rund 70,2 s. Die vorhandene Stufe bleibt erhalten. Der Vorschlag ändert das Volumen des Streifens um +0,4605 m³.
- Die Anwendung prüft vor der Übernahme den Ausgangsstand. Im Versuch werden ein vertauschtes Ziel, ein veränderter Entwurf und überlappende Fundamente abgefangen. Ein Vorschlag lässt sich ablehnen oder manuell korrigieren.
- Acht Revisionen der lokalen Datenbank (`0.9.9-Fundament-03/Wohnhaus.kplan`, lokal) enthalten vier unterschiedliche Modellstände. Rücknahme, Wiederholung, Integrität und Kette der Revisionen wurden separat geprüft. Übungsstand (`0.9.9-Fundament-03/Gruendung.kplan`, lokal) und Ausgangsdaten bleiben getrennt.

## Unabhängige Kontrolle am Export

[Pruefen.py](Pruefen.py) liest die Ergebnisse des Windows-Programms. IfcOpenShell prüft das IFC4-Schema mit EXPRESS-Regeln, erzeugt aus den exportierten Bauteilen die Geometrie und vergleicht Lagen und Volumina mit der Kontrollrechnung. Bei den folgenden Änderungen behalten die fünf Bauteile ihre Kennungen. Die Prüfung umfasst die Mengenlisten, den gemeinsamen Schnitt und die Ausgaben auf Deutsch, Italienisch, Englisch und Französisch.

[Auswertung der manuellen Eingabe](0.9.9-Fundament-03/Kontrolle.json) · [Auswertung des lokalen Auftrags](0.9.9-Lokal-02/Kontrolle.json) · [IFC4](0.9.9-Fundament-03/Fundament.ifc) · [Liste](0.9.9-Fundament-03/Fundament-DE.csv)

## Windows und Grenzen

Programmdatei `KIONOV-plan-0.9.9-Gruendung.exe` mit SHA-256 `1708D2DEE6A38B27F03C4C2698086BAFEA1CDFAF0C57D2ECC6018E87BE3E56C0`. Der Test startet denselben Programmstand für die Eingabe, die lokale KI und die Windows-Ansichten. Neun Rust-Prüfungen betreffen die Gründung direkt. Drei davon laufen über die Eingaben der Oberfläche. Sie verschieben eine Stufe, setzen einen Schnitt, lehnen einen Vorschlag ab und prüfen die gemeinsame Rücknahme.

Bei 720 × 640, 1024 × 620, 1280 × 720 und 1440 × 900 logischen Pixeln wurden sieben Kombinationen mit 100 %, 125 % und 150 % Skalierung ausgeführt. Alle [184 Zustände pro Durchlauf](Gruendung-4/AlleFenster.json) endeten regulär. Die [84 archivierten Gründungsansichten](Gruendung-4/Fensterkontrolle.json) wurden mit [Fenster.py](Fenster.py) zusätzlich auf Auflösung, sichtbare Aktionen, Zeichnungs- und Eingabebereich und den Konflikthinweis geprüft. Die gemeinsame Reihe enthält bei drei Größen ein neueres Einstiegsbild aus dem unmittelbar folgenden Materialtest. Die Gründungsansichten der einzelnen Größen wurden jeweils direkt nach ihrem Durchlauf archiviert.

Die Tests verwenden synthetische Daten und ersetzen keine unabhängige fachliche Abnahme. Tragfähigkeit, Einwirkungen aus Erdreich und Grundwasser, Bauzustände, Frostsicherheit, Bewehrung und nationale Nachweise sind offen. Eine reale Übergabe an ein Planungsbüro und eine Sichtprüfung in dessen BIM-Anwendung stehen aus.
