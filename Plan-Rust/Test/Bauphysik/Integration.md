# Bauphysik in PLAN · Technische Prüfung am 31. Dezember 2026

**Analyse → Bauphysik** verwendet das geöffnete Modell. PLAN `8d957693`, Fachkern `7c15372` mit 814 geprüften Dateien. Die Werte gelten für den lokalen Fachzweig. R04 enthält hier noch 93,8394 m³. Nach Übernahme der Treppenöffnung alle davon abhängigen Ergebnisse neu rechnen.

| Windows-Probe mit synthetischen Eingaben | Ergebnis |
| --- | --- |
| [F13 an W3](Fenster/02-Vorschau.png), [Hülle](Fenster/03-Wohnhaus.png) | (3,00 − 2,51) × 2,26 = 1,1074 m² zusätzlich. 16,38 − 6,78 = 9,60 m² opak. Büro, Mehrfamilienhaus und Hotel separat geöffnet und gerechnet. Hotelprofile mit geschützter Ausnahme, Raumteilung W60 mit Neuzuordnung und Rücknahme geprüft. |
| Zwei Räume ENE-01 | 60 m³/h durch den Türspalt. Die 48 Raumstunden je Variante ergeben 29,8318 und 33,2600 kWh Heizwärme bei 1 K Sollwertunterschied. |
| [Hygrothermik](Fenster/07-Hygro3D.png), [Glaser](Fenster/13-Glaser.png), [Gutachten](Fenster/16-Vergleich.png) | Im Feldtest 9 × 12 × 6 und 25 × 30 × 16 × 12 Zustandswerte je Größe mit getrenntem Solverlauf abgeglichen. W45/W46 liefert einen Messwert, weitere Anschlüsse ohne Daten bleiben offen. Zwei Klimaszenarien je Variante, PDF DE/IT und CSV-Prüfsummen kontrolliert. |
| [Licht](Fenster/08-Licht.png), [Hof](Fenster/09-Hof.png), [Schall](Fenster/10-Schall.png) | Direkt besonnt 3,223 → 0 m², mit Leuchte 33,58 lx bei 30 W. Bei 500 Hz ergibt −10 log₁₀(10^(−45,8788/10) + 10^(−50/10)) = 44,4575 dB. 63 Hz bleibt offen. |
| KlimaHaus und Länder | `bf627010`, F13 mit 3 m, Bozen, Höhendifferenz 0/+100 m, ProCasaClima 1.3.7. Je 664 Eingaben und 811.598 berechnete Zellen. Heizwärme Oktober–April 27.686,305 / 29.085,295 kWh, Kühlung Mai–September 1.959,160 / 1.481,092 kWh. Saisonwerte separat summiert, 639 Dateien im Dossier geprüft. Je 13 Fachgebiete DE/AT/IT mit eingeschlossenen und ausgeschlossenen Quellen. |

**Gegenprobe mit BUILDINGPHYSICS.** Die Fachanwendung hat die gespeicherten Eingaben ohne PLAN-Ergebnisse neu berechnet. Wärme, Wärmebrücken, Licht und numerische Feuchtewerte stimmen überein. Größte Differenz bei Schall und Raumfeuchte jeweils unter 1,5 × 10⁻¹⁴ dB bzw. Prozentpunkten. Für den ENE-01-Sammellauf war eine zusätzliche Schallquellenangabe nötig. Beide Energie-Eingabekennungen blieben gleich. Beim Rechenblatt stimmen je Variante Eingabekennung, 76 Kennwerte, zwölf Monate, Hinweise und Fehler überein.

**Bedienprobe.** `--fensterprobe=1024-100 --bauphysikprobe` und `1440-100` mit Eingabeereignissen im eigenen Windows-Fenster. Ergänzend `--gutachten` oder `--klimahaus`. `--bp-feldvergleich` prüft den Solver, mit `--modell`, `--fachwege`, `--laender` oder `--klimahaus --dossier` die Einzelfälle. Die 14 Verfahren wurden verteilt über diese Fälle geprüft. Rechenblattprobe nur mit lokal festgelegter Vorlage und erwarteter Prüfsumme. Keine Makros.

**Technisch offen.** Nicht jedes Fachformular wurde einzeln im Fenster durchlaufen. Die PLAN-Zusatztexte sind teilweise deutsch. Der PDF-Vergleich zeigt bis zu 50 Zeilen je Methode, weitere Werte stehen in der CSV. KI-Agent noch ausstehend.

**Fachliche Abnahme offen.** Zehn Hinweise und sechs Zellfehler zu Wasser und Lebenszyklus je Variante. Die Saisonprüfung ist ein Summenabgleich. Unabhängige Rechenblatt-, Klima-, Material- und Länderreferenzen sowie die Freigabe der Nachweise fehlen.
