# Windows-Prüfung der KIONOV-Arbeitsfläche

13. Dezember 2026 · Anwendung 0.9.5 (`../../KIONOV-plan-0.9.5.exe`, lokal) · [Gestaltung](Entwurf.md) · [Rundgang](../Wohnhaus/Lesen.md) · [Aufmaß](../AUF-01/Feldbuch.md)

Die Anwendung lässt sich direkt aus dem Projektordner starten. Das entpackte Prüfpaket (`../../Paket/Protokoll-0.9.5.md`, lokal) wurde in seinem eigenen Ordner mit Standardkonfiguration und mit absichtlich nicht verfügbaren lokalen Modellpfaden gestartet und geschlossen. Das bestätigt die Bedienbarkeit des Einstiegs ohne geladene KI. Beide Varianten verwenden dieselbe Windows-EXE. Der direkt gestartete Wohnhaus-Einstieg mit `--wohnhaus` hat ein sichtbares, reagierendes Fenster erzeugt.

## Tatsächliche Fenster

Die [Fensterprobe](../../src/fensterprobe.rs) erzeugte mit der optimierten EXE je zehn Zustände in vier Größen. Die folgenden Beispiele wurden im Bild kontrolliert.

| Zielfenster | Prüfpunkt |
| --- | --- |
| 1440 × 900 (`../Fenster/0.9.5/1440/Wohnhaus.png`, lokal) | Vollständige Navigation, 3D mit Auswahl und Geschosshöhen, direkte GPU-Umschaltung |
| 1280 × 720 (`../Fenster/0.9.5/1280/Struktur.png`, lokal) | Zuordnung des Ostfensters zum Anbau, sichtbare Aktionen zur Zuordnung und Übernahme |
| 1024 × 620 (`../Fenster/0.9.5/1024/Einstieg.png`, lokal) | Einstieg mit neuer Datei, drei Beispielen, Dateiauswahl, Befehlssuche und Kontozugang |
| 720 × 640 (`../Fenster/0.9.5/720/Aufmass.png`, lokal) | Aufmaß des Ostfensters, Vergleich mit Modell und sichtbare Übernahmeleiste |

## Bedienprüfung

Der [Klicktest](../../src/ausgabetest.rs) nutzt dieselben egui-Elemente. Zwischen 1024 und 1700 Pixeln öffnet er Gebäudetechnik, Planausgabe, Architektur und Bauteilserie. Er bricht die Serienänderung ab, prüft Maße und übernimmt anschließend die ausgewählten Details. Der Aufmaßtest hält die Fensterauswahl in vier Größen. In den breiteren Fenstern prüft er zusätzlich Entfernen, Verwerfen, Übernahme und Rücknahme. Bei 1024 Pixeln hatte eine kurz eingeblendete Hilfe nach einem Bereichswechsel zunächst einen Klick abgefangen. Der erneute Gesamtlauf enthält diesen Bedienweg.

Der [3D-Test](../../src/interaktion.rs) wählt ein Fenster im Modell und prüft das Ändern der Brüstung. Die Trefferprüfung verwendet derzeit geometrische Strahlen. Eine vollständige GPU-Auswahl samt allen Fachobjekten und beliebigen Schnittboxen ist offen.

Die Projektkontrolle (`../Wohnhaus/0.9.5-02-Gegenprobe.json`, lokal) liest die erneut erzeugten Ausgaben unabhängig vom schreibenden Programm. Alle drei A2-Grundrisse (`../Wohnhaus/0.9.5-01/Plan-WH-01-A-DE.pdf`, lokal) wurden gerastert und kontrolliert. Die beiden verwendeten Standardschriften Helvetica und Helvetica-Bold sind nicht eingebettet. Der lokale PDF-Leser meldete eine fehlende Systemschrift „Symbol“, die das Dokument laut Schriftliste nicht verwendet. Geschosstitel, Höhen, Raumnamen, Umlaute und Flächen ließen sich auslesen.

Die Prüfung unter Linux, im Grat-Fenster, auf weiteren Grafikkarten und unter zusätzlichen Systemskalierungen steht aus. Die vier Fenstergrößen sind kein Nachweis für jedes Werkzeug in jedem Format. Die Ausgabe des Übungshauses hat keine baurechtliche oder fachtechnische Freigabe.
