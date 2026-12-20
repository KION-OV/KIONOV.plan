# LAND-01 · Prüfung am Wohnhaus am Hang

Stand 14. Dezember 2026 · [Bedienung](Hanghaus.md) · [Rust-Modell](../../src/gelaende/erdarbeit/hanghaus.rs) · [Höhenvergleich](../../src/gelaende/erdarbeit/hanghaus/panel.rs)

## Vergleich der Geländestände

Die gemeinsame Grundfläche beträgt 900 m². Die Tabelle verwendet die nach der Korrektur des nördlichen Gebäudeanschlusses berechneten Höhen. Positive Salden bedeuten Überschuss, negative Salden Fehlbedarf. Alle Angaben sind gerundet. Der Saldo wird vor der Rundung aus den vollständigen Werten berechnet.

| Erdgeschoss in H1 | Abtrag m³ | Auftrag m³ | Saldo m³ | Terrassenrand in H1 | Zufahrt zum Tor |
|---|---:|---:|---:|---:|---:|
| 640,00 m | 158,86 | 45,13 | +113,72 | 639,89 m | −12,38 % |
| 640,21 m | 91,05 | 91,92 | −0,88 | 640,10 m | −9,75 % |
| 640,30 m | 71,80 | 121,79 | −49,99 | 640,19 m | −8,63 % |

Das Rechenziel ist der kleinste absolute Erdmengensaldo in Zentimeterschritten von −40 bis +40 cm. Bei +21 cm weist die Zufahrt weiter zum Gebäude. Eine Entwässerungslösung ist offen. Der Schritt lässt sich verwerfen, korrigieren oder gemeinsam übernehmen.

## Prüfschritte

Unter Windows bestanden im Entwicklungsprofil alle 866 Rust-Tests mit `cargo test --workspace --locked --offline -- --test-threads=3`. Davon entfallen 752 auf die Anwendung, 46 auf das Aufmaß, 50 auf die Geometrie und 18 auf den Bildkern. Die fünf Tests mit `hanghaus` im Namen decken den neuen Ablauf ab.

- Die [Modelltests](../../src/gelaende/erdarbeit/hanghaus/tests.rs) vergleichen das unveränderte Bestandsnetz, die feste Straßenkante, Tor, Zugang und Terrassenrand. Sie prüfen für −40, 0 und +40 cm den nördlichen Anschluss 18 cm unter dem Erdgeschossboden. Eine zweite Integration der Höhendifferenz über die Schwerpunkte der Planungsdreiecke prüft den Saldo gegen die analytisch bekannte Bestandsebene.
- Der Test übernimmt eine Höhenänderung, verwirft eine inzwischen veraltete Variante und liest den gespeicherten Stand aus einer neuen SQLite-Projektdatei zurück. Er prüft Rücknahme und Wiederholung samt Geländedaten. Die JSON-Kontrolle betrifft die ursprüngliche Variante.
- [Bestandsmessung](Bestand.csv) und [Kontrollen](Kontrolle.csv) sind synthetisch und haben getrennte Punkte. Die Abweichungen für Tor, Eingang, Terrasse und Garten betragen −4, +3, −8 und 0 mm. Gleiche Messorte, doppelte Kennungen, leere Listen, nicht endliche Höhen und Punkte außerhalb der Messfläche werden zurückgewiesen.
- Der [Bedienversuch](../../src/einstieg.rs) wählt das Hanghaus im Startfenster, prüft +30 cm, verwirft, wiederholt, übernimmt und nimmt die Änderung zurück. Er läuft bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640.
- In der lokalen Windows-App wurde das Hanghaus über die Projektliste in der GPU-Ansicht geöffnet. Die Ansichten von Zufahrt und Garten sowie die Vorher-Nachher-Werte zum Vorschlag +21 cm wurden am Bildschirm geprüft. Der Vorschlag blieb unbestätigt.
- Die interaktive Roadmap lief in Edge offline bei fünf Fensterbreiten. LAND-01 ist das dritte aktive Paket.

## Nachrechnung ohne CAD-Bibliotheken

Im Ordner Plan-Rust mit `node Test/LAND-01/Pruefen.cjs` die [Gegenrechnung](Pruefen.cjs) ausführen. Sie liest die Übungsdaten, ermittelt den Saldo direkt aus dem regelmäßigen Netz und vergleicht alle 81 Höhenlagen. Bei exakt halben Millimetern an interpolierten Randpunkten kann sich die Rundungsrichtung unterscheiden. Die Gegenrechnung prüft beide Grenzen und vergleicht drei hinterlegte Referenzwerte mit dem analytischen Ergebnis. Die Abweichung lag jeweils unter 0,005 m³. Beide Methoden ermitteln +21 cm.

## Prüfgrenzen

Die Rechenprobe belegt keine Vermessungsgenauigkeit im Feld. Der CAD-Start wurde über die Projektliste geprüft. Der direkte CMD-Aufruf und die Dateiauswahl für eigene Kontrollpunkte wurden nicht separat bedient. Offen sind der optimierte Release-Build, Linux und Grat, echte Vermessungsdaten, verschiedene Koordinaten- und Höhensysteme sowie die unabhängige fachliche Prüfung. Die Mess- und Planungswerte werden lokal verarbeitet. Kein externes KI-Modell wurde für die Höhenvariante verwendet.
