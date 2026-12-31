# Bauphysik in PLAN · Technische Prüfung am 31. Dezember 2026

**Analyse → Bauphysik** im offenen Modell. PLAN `ec80b688` bis `e1024985`, Fachkern `9137ae7`, 829 Dateien abgeglichen. R04 enthält hier 93,8394 m³ Luft. Nach Einbezug der Treppenöffnung neu rechnen.

| Synthetischer Fall | Ergebnis |
| --- | --- |
| [F13 an W3](Fenster/02-Vorschau.png), KI-Agent [DE](Fenster/60-Auftrag.png) / [IT](Fenster/63-Differenz.png) | 2,51 auf 3,00 m oder +49 cm bei 2,26 m Höhe. Öffnung +1,1074 m², opak 16,38 − 6,78 = 9,60 m². [Sommerfrage](Fenster/64-Sommer.png) klärt Ziel und Zeitraum bei offenem W6. Erst [Annehmen](Fenster/61-Uebernommen.png) ändert den Plan, [Rücknahme](Fenster/62-Zurueck.png) in einem Schritt. |
| [Wohnhaus](Fenster/03-Wohnhaus.png), Büro, Mehrfamilienhaus und Hotel | Hülle, Profilabweichung im Hotel und Neuzuordnung nach Teilung W60 geprüft. ENE-01 mit 60 m³/h durch den Türspalt, 48 Raumstunden, 29,8318 / 33,2600 kWh bei 1 K Sollwertunterschied. Zweimal 50 W begrenzen auf 2,4 kWh. Nur Kühlung ergibt 9,178 kWh Kälte und 0 kWh Wärme. |
| [Hygrothermik](Fenster/07-Hygro3D.png), [Glaser](Fenster/13-Glaser.png), [Gutachten](Fenster/16-Vergleich.png) | 9 × 12 × 6 und 25 × 30 × 16 × 12 Zustandswerte je Größe mit getrenntem Solverlauf abgeglichen. Zwei Klimaszenarien je Variante, PDF DE/IT und CSV geprüft. |
| [Licht](Fenster/08-Licht.png), [Hof](Fenster/09-Hof.png), [Schall](Fenster/67-Schall-IT.png) | Direkt besonnt 3,223 → 0 m², mit Leuchte 33,58 lx bei 30 W. Handrechnung bei 500 Hz aus 45,8788 und 50 dB ergibt 44,4575 dB. 63 Hz bleibt offen. |
| KlimaHaus und Länder | F13 mit 3 m, Bozen, 0/+100 m, ProCasaClima 1.3.7. 664 Eingaben, sechs offene Zellwerte je Variante. Heizwärme 27.686,305 / 29.085,295 kWh, Kühlung 1.959,160 / 1.481,092 kWh. 639 Dossierdateien und je 13 Fachgebiete DE/AT/IT geprüft. |
| Getrennter Nature-Fall | 420 m² Grundstück, 114,0406 m² Dach, fünf Armaturengruppen, 350 Tage. 24 Produktpositionen mit Quelle und Nutzungsdauer, vier Faktorenreihen für AW04@1 allein als Prüfannahmen. 844 / 845 Eingaben, keine Zellfehler. Trinkwasser 280 / 161,5709 m³/a, Wasserbilanz 585,8201 / 446,0358 bei 1.252,2524 m³/a Referenz. B83 zeigt 54 / 65 %, vor Rundung 53,219 / 64,381 %. G83 zweimal erfüllt, GWP 307,7404 / 437,6063 kg CO₂e/m². |

**Abgleich mit BUILDINGPHYSICS** über die eigenständige Anwendung `7c15372` mit gespeicherten Eingaben ohne PLAN-Ergebnisse. ENE-01 brauchte zusätzlich eine Schallquelle, beide Energie-Eingabekennungen blieben gleich. Am Rechenblatt stimmen je Variante Vorlagenversion, Prüfsumme, Eingabekennung, 76 bzw. 82 Kennwerte, zwölf Monate, Hinweise und Fehler überein. Alle sechs Nature-Ausgaben nach Wiederöffnen, in CSV und PDF geprüft.

**Windows-Bedienung** mit `--fensterprobe=1440-100 --bauphysikprobe`, zusätzlich `--klimahaus --nature --formulare --produkt --italiano` oder `--auftrag --sommer`. 37 Formularbereiche geöffnet, einzelne Felder geändert. Im Formular blieb F13 bei 2,51 m. A/B-Auszüge für 14 Verfahren geprüft, Karte maximal 55 Zeilen, Kurz-PDF 200 je Verfahren. Vollständiges PDF mit 1.211 Zeilen in drei Teilen geprüft. Lokale Befehle DE/IT, Anfragedaten für freie Texte und Sendesperre geprüft. Kein Sprachmodell aufgerufen.

**Technisch offen** bleibt der positive Rückimport. Kein belegtes Paar aus Export und unverändertem Rücklauf gefunden. Korrigierte Prüfkopien ausgeschlossen, ungültige Rückgabe abgewiesen. Keine Makros oder Excel-Automation. Stundenlauf in Wohnhaus und Büro bei offenen Zonengrenzen gesperrt.

**Fachliche Abnahme offen.** Neun Hinweise zu Geometrie, Bauteiltypen und Wärmebrücken im Nature-Fall. Es fehlen eine unabhängige Gegenrechnung, externe Klima-, Material- und Länderreferenzen sowie die Freigabe der Nachweise.
