# Bauphysik in PLAN · In Prüfung · 30. Dezember 2026

**Analyse → Bauphysik** arbeitet mit dem offenen Modell. Fachkern `b5d9f59`, 749 Dateien mit `python Werkzeuge/Fachkern.py` geprüft. Der Windows-Build und fünf gezielte PLAN-Tests liefen durch. Die eigenständige Fachanwendung bestand die Bibliotheksprüfung vor der letzten Berichtskorrektur.

| Bereich | Geprüft und bedienbar |
| --- | --- |
| Hülle, Anschlüsse und Varianten | [F13 an W3](Fenster/02-Vorschau.png), [Einzelbeiträge](Fenster/03-Wohnhaus.png), Speichern, Wiederöffnen, Rücknahme, Deckenrand, Balkon, Keller, FEM und Bürobericht. Fremdprojekt und abweichende Geometrie abgewiesen. |
| Zonen und Stundenlauf | Profile im Hotel mit geschützter Ausnahme und Rücknahme. Bei W60 sperrt PLAN bis zur Neuzuordnung. 18,432 − 0,12 × 3,20 = 18,048 m² in zwei Räumen. Gerichtete Überströmung und reine Kühlung im Fachkern geprüft. |
| [Hygrothermik](Fenster/07-Hygro3D.png) | ERA5 Bozen, 05.12.2020. In 2D 9 Zustände mit 12 × 6 Zellen, in 3D 25 mit 30 × 16 × 12. Alle Felder und Bilanzen stimmen nach Wiederöffnen mit separaten Hygro3D-Läufen über den Fachkern überein. Abbruch, falsche Prüfsumme, fehlende Dateien und geänderte Startfeuchte geprüft. |
| Licht und [Schall](Fenster/10-Schall.png) | R04 bei 43,96° Sonnenhöhe, [frei](Fenster/08-Licht.png) 3,223 m² direkt besonnt, [mit Hof](Fenster/09-Hof.png) 0 m² und mit Leuchte 33,58 lx bei 30 W. D bei 500 Hz aus Decke und eingegebenem Umweg ergibt −10 log₁₀(10^(−45,8788/10) + 10^(−50/10)) = 44,4575 dB. 63 Hz bleibt offen. |
| KlimaHaus | Eingaben zu Antrag, Phasen, Beilagen, Rechenblatt und vorlagengebundenen Nature-Formularen integriert. Auswahl, gleich lange Inhaltsänderung und fehlende Datei mit Testbytes geprüft. |

**Windows-Probe.** `--fensterprobe=1440-100 --bauphysikprobe` steuert ein isoliertes natives Fenster mit Eingabeereignissen. F13 wächst um (3,00 − 2,51) × 2,26 = 1,1074 m². Opak bleiben 9,6000 m². Büro, Mehrfamilienhaus und Hotel ergeben 1.489,1947 / 709,1546 / 1.183,6573 W/K. Für 22.500 Kh ergibt 22,5 × A × (1/2,6 − 1/4,6) bei 80/160 mm 3.754,4932 / 2.312,0944 / 3.660,9615 kWh, bei gleicher Dämmung null. `--bp-feldvergleich --modell` prüft die Modellfälle, `--bp-feldvergleich` den Solver.

**Implementierung offen.** ENERGY-Altdaten, Anlagen und Speicher fehlen in den verfügbaren öffentlichen Quellen. Kunstlicht verwendet eine Lambert-Verteilung, indirekte Wege erfordern eigene Spektren. Einige KlimaHaus-Einstellungen sind nur im strukturierten Editor zugänglich. Die durchgängige Bearbeitung und Ausgabe aller Verfahren und Sprachen sowie der KI-Agent stehen aus.

**Fachliche Abnahme offen.** Ohne Originalvorlage und externe Referenzen fehlen Zellvergleich, Länderprüfung, EPW-Gegenrechnung und unabhängige Validierung. Die Ergebnisse sind Entwürfe.
