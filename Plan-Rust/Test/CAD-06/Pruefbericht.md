# CAD-06 · Abnahme des Prototyps

Der Windows-Build 0.9.9 Profilkörper (`../../KIONOV-plan-0.9.9-Profilkoerper.exe`, lokal) wurde auf dem lokalen PC mit `--fang-test` geprüft. Seine SHA-256-Prüfsumme lautet `9DF06F027CD06BA1217D2A26DCA61EA6242FDB11B50A9A9046C4EE28A7719037`. Die Rohdaten (`0.9.9-Lage-02/Messung.json`, lokal) stammen aus der Anwendung. Die [Gegenprobe](Pruefen.py) liest die einzelnen Projektstände, die CAD-Ausgaben und die Treffer unabhängig davon ein. Für die DXF-Prüfung wurde ezdxf 1.4.5 verwendet.

## Was die Rechnung ergibt

| Kriterium | Ergebnis |
|---|---|
| Gleiche Konstruktion von Hand und mit Maßauftrag | Alle Ecken und die Unterkante stimmen bis unter 10⁻⁹ m überein. |
| Lage und Abmessungen | X 200 mm, Y 3.800 mm, Seiten 4.250 und 2.800 mm, Winkel 17,5°, UK 1.120 mm |
| Flächen- und Längenprüfung | 11,90 m² und 14,10 m Umfang |
| Höhenänderung | 1,120 m → 1,237 m → Rücknahme auf 1,120 m. Ein neuer Profilkörper verwendet die gewählte UK. |
| Speicherprüfung | Die Kopie des Hauses (`0.9.9-Lage-02/Anbau.kplan`, lokal) hat drei Revisionen. Auf die 116 anfänglichen Objekte folgen zwei Speicherungen ohne erneutes Schreiben der unveränderten Hausobjekte. Eine zweite Freigabe mit dem alten Stand wird abgewiesen. |
| Austausch | DXF (`0.9.9-Lage-02/Anbau.dxf`, lokal) und SVG (`0.9.9-Lage-02/Anbau.svg`, lokal) geben die Ecken und die Höhe des Profils wieder. Y wird in der DXF-Ausgabe umgekehrt. Die Höhe ist relativ zum Geschoss. |
| Fang | Kreismitte, Endpunkt, Halbpunkt, Lotfuß, Kreuzung und Endpunkt der vorhandenen Zeichnung wurden jeweils am vorgegebenen Ort erkannt. |

## Großmodelle

Pro Modell wurden 1.024 versetzte Suchpunkte am aktiven Geschoss mit vier Zoomstufen geprüft. Bei allen 2.048 Suchen stimmte der erste Treffer. Die Zeiten betreffen den räumlichen Index und die Suche. Projektöffnung, Bildaufbau und Mausreaktion gehören nicht zu dieser Messung.

| Objekte insgesamt | Objekte im aktiven Geschoss | Indexaufbau | Median der Suche | 95. Perzentil | Maximum |
|---:|---:|---:|---:|---:|---:|
| 107.904 | 13.488 | 11,74 ms | 4,8 µs | 10,0 µs | 293,3 µs |
| 500.000 | 20.000 | 17,05 ms | 4,7 µs | 10,5 µs | 97,1 µs |

Der synthetische Büropark hat regelmäßig wiederkehrende Bauteile. Die Suche traf hier jeweils auf höchstens drei Kandidaten. Bei hoher Dichte nutzt sie für paarweise Schnittpunkte bis zu 16 nahe Kurven und zeigt maximal zwölf Fangmöglichkeiten. Dicht übereinander liegende Bestandspläne müssen separat geprüft werden.

## Reproduktion

Starte im Programmordner die folgenden Befehle mit Python, ezdxf und dem lokalen Prüfverzeichnis für die DXF-Bibliothek.

```powershell
$job = Start-Process -FilePath '.\KIONOV-plan-0.9.9-Profilkoerper.exe' -ArgumentList '--fang-test' -WindowStyle Hidden -Wait -PassThru
if ($job.ExitCode -ne 0) { throw 'Fangprüfung fehlgeschlagen' }
$lauf = Get-Content -LiteralPath 'Test/CAD-06/Letzter-Lage.txt' -Encoding UTF8
python Test/CAD-06/Pruefen.py $lauf
```

Auswertung der Gegenprobe (`0.9.9-Lage-02/Gegenprobe.json`, lokal) · [Bedienung](Fangpunkte.md)

## Fenster und Regression

Für diese Version wurden 728 Rust-Tests im optimierten Build bestanden. Die Fensterprobe erstellte 95 Anwendungszustände bei sieben Fenstergrößen und Skalierungen unter Windows. Alle 665 Aufnahmen wurden geschrieben, die auf dieser Seite und in der Anleitung verlinkten Arbeitswege wurden zusätzlich stichprobenartig angesehen. Die automatische Aufnahme allein belegt keine vollständige Bedienprüfung in allen Größen. Offen sind Fensterprüfungen in Linux und Grat.
