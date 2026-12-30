# Bauphysik in PLAN · 30. Dezember 2026

Unter **Analyse → Bauphysik** verwendet PLAN das offene Modell, die Zuordnungen der Bauteilbibliothek und die thermischen Zonen. Der lokale Fachkern stammt aus KIONOV.buildingphysics `22fda45`. `python Werkzeuge/Fachkern.py` prüft alle 704 Dateien und die gemeinsame Anschlussgeometrie. Die Desktop-Anwendung baut weiter mit ihrer Oberfläche.

| Fachbereich | In PLAN erreichbar | Umfang der Prüfung |
| --- | --- | --- |
| Hülle und Anschlüsse | Wärmedurchgang, Detail, freier FEM-Schnitt, 2D-Modellanschluss | Gebäudeabgleich, Deckenrand, Balkon, Keller, FEM-Schichtfall und Abbruch |
| Klima und Energie | Wetter, Raumprofile, zweite Nutzungszeit, Leistungsgrenzen, Stundenlauf | Profilübertragung mit Ausnahme im Hotel, Rücknahme, Lasten und Handfall |
| Feuchte | Glaserprofil, Hygrothermik, Anschlussfeuchte, dynamischer Bauteilversuch | Formulare dargestellt. Durchgehender Solverabgleich offen |
| Licht und Schall | Tageslicht, Tageslichtquotient, Oktavdaten, Schallwege | Formulare und Tageslichtquotient geprüft. Modellmessungen offen |
| KlimaHaus und Länder | Monatsbilanz, Rechenblatt, Geltungsbereich und Prüffragen | Formulare dargestellt. Externer Rechenblattvergleich offen |
| Studien und Bericht | Eingabegruppen vergleichen, zwei Varianten, Ergebnisstände, Ausgabe | Fremdprojekt und abweichende Geometrie abgewiesen, Konfliktprüfung und Bürobericht bestanden |

**Handfälle.** F13 an W3 wächst um (3,00 − 2,51) × 2,26 = 1,1074 m². Bei 16,38 m² brutto bleiben 9,6000 m² opak. Sturz und Fensterbank wachsen um je 0,49 m. Speichern in einer neuen `.kplan`, Wiederöffnen am selben Fenster sowie Rückgängig und Wiederholen mit geändertem U-Wert bestanden. Bei 15 °C frei, 20 °C Soll, 100 W/K und höchstens 300 W Heizleistung ergeben sich 15 + 300/100 = 18 °C.

**Vergleich.** Für 22.500 Kh, R = 0,600 m²K/W und λ = 0,040 W/(mK) ergibt sich die Einsparung aus 22,5 × A × (1/2,6 − 1/4,6). 80/160 mm ergeben im Büro 3.754,4932 kWh, im Mehrfamilienhaus 2.312,0944 kWh und im Hotel 3.660,9615 kWh. Alle drei liegen weniger als 0,1 kWh von der unabhängigen Rechnung mit gerundeten Flächen entfernt. 80/80 mm ergeben jeweils null. Gleiche Eingaben liefern in PLAN und Fachkern gleiche Leitwerte. Die 13 gezielten Tests umfassen sieben PLAN- und sechs Kernprüfungen.

**Offen.** Manuelle Windows-Bedienprüfung, Neuzuordnung geteilter Räume, separate Ablage großer Ergebnisfelder, Altdaten aus ENERGY, Überströmung im Stundenlauf, geometrische Verschattung und Kunstlicht, vertikale Schallwege, vollständige KlimaHaus-Nature-, Bauphasen- und Beilagenbearbeitung sowie fachliche Gegenprüfung aller Verfahren und Sprachfassungen. Große Felder liegen derzeit komprimiert mit Prüfsumme im Projektbuch. Kein Nachweis und keine Freigabe. Der KI-Agent ist noch nicht angebunden.
