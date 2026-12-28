# BIM-36 · Tonnendach als Kreisbogen

## Plan

Das Tonnendach war bisher ein Vieleck aus 16 ebenen Streifen, in den Mengen, im Schnitt, in 3D und in IFC. Jetzt gilt überall der Kreisbogen. Vorhandene Projekte mit `profil: tonne` öffnen ohne Umwandlung.

### Entscheidung

Die Streifen bleiben die gespeicherten Dachkörper. Alles, was gemessen oder gezeichnet wird, kommt aus dem Bogen.

| Möglichkeit | Folge |
|---|---|
| **Streifen intern, Bogen für Maße und Darstellung (umgesetzt)** | Kennungen, Öffnungen, Raumhülle und Tragangaben bleiben, wie sie sind. Ein neues Modul liefert den Bogen, die vorhandenen Stellen fragen dort nach. |
| Gekrümmter Dachkörper im Datenmodell | Öffnungen, Wandanschluss, Raumhülle, Tragangaben und alle Auswertungen der Dachkörper müssten Krümmung kennen. Vorhandene Projekte bräuchten eine Umwandlung. |
| Mehr Streifen | Die Abweichung wird kleiner, bleibt aber. Kennungen ändern sich, die Mengenliste wird noch länger. |

### Abnahme

1. 10 × 8 m, an der Traufe 53,1301°: Fläche, Rauminhalt, First, Radius und Stich nach der Handrechnung.
2. Eine Zeile je Traufe in den Mengen. Mengen, Bericht, Summen und Dachkörper stimmen überein.
3. Dachfenster 780 × 1400 mm setzen, Neigung ändern, zurücknehmen, erneut öffnen.
4. Schnitt, 3D und Wandköpfe folgen dem Kreis, Außenwände und Dachfenster bleiben geschlossen.
5. IFC4 und IFC4.3: ein `IfcRoof` mit `BARREL_ROOF` und echtem Bogen.

## Handrechnung

Festgelegt vor dem ersten Vergleich mit dem Programm. Grundriss 10 × 8 m ohne Überstand, Radius 5 m, halber Winkel arcsin 0,8 = 0,927295. [Gegenpruefung.py](Gegenpruefung.py) rechnet dieselben Größen ohne PLAN.

| Größe | Rechnung | Sollwert |
|---|---|---|
| Dachfläche | 5 · 2 · 0,927295 · 10 | **92,7295 m²** |
| Rauminhalt | 5² / 2 · (1,854590 − 0,96) · 10 | **111,8238 m³** |
| First, Stich | 5 − 3 | **2,00 m** |
| Ortgang | 2 · 5 · 1,854590 | 18,5459 m |
| **Neigung 45°** | Radius 4 · √2 = 5,656854 m | |
| Dachfläche | 5,656854 · π / 2 · 10 | 88,8577 m² |
| Rauminhalt | 16 · (π / 2 − 1) · 10 | 91,3274 m³ |
| First | 5,656854 − 4 | 1,6569 m |
| **Überstand 0,50 m** | gerade weiter mit 53,1301° | |
| Dachfläche | (9,272952 + 2 · 0,5 / 0,6) · 11 | 120,3358 m² |
| Ortgang | 2 · (9,272952 + 2 · 0,5 / 0,6) | 21,8792 m |
| **Dachfenster 780 × 1400 mm** | Mitte 2,030041 m hinter der Traufe, 1,969959 m vor dem Scheitel | |
| Neigung | arcsin (1,969959 / 5) | 23,2031° |
| Öffnung auf dem Bogen | 0,78 · 5 · (0,549977 − 0,268531) | 1,0976 m² |
| Abstand zu First und Traufe | 5 · 0,268531 und 5 · (0,927295 − 0,549977) | 1,3427 und 1,8866 m |
| Dachfläche mit Fenster | 92,7295 − 1,0976 | 91,6319 m² |
| **Darstellung in 64 Sehnen** | | |
| Größter Abstand zum Kreis, senkrecht zur Sehne | 5 · (1 − cos (0,927295 / 64)) | 0,525 mm |
| **Dachkörper in IFC**, Dicke 389 mm | | |
| Volumen genau | 92,7295 · 0,389 | 36,0718 m³ |
| Volumen, wenn der Leser je Bogen 5 Sehnen zeichnet | Querschnitt mit 10 Sehnen oben und 64 unten, mal 10 | 34,7834 m³ |

Die bisherigen Sollwerte in `dach/formtest.rs`, 92,678 m² und 111,305 m³, waren die Handrechnung für das Vieleck. Die Aufgabe ist jetzt der Kreis. Die neuen Werte standen schon in [Dachformen.md](Dachformen.md) als Kreiswerte und sind nicht aus dem Programm übernommen. Auch die Neigung des Dachfensters ändert sich von 23,244° (Sehne) auf 23,203° (Tangente).

## Ergebnis

### So rechnet das Programm

- **Maße:** Dachfläche und Rauminhalt kommen aus geschlossenen Formeln über dem jeweiligen Grundrissvieleck, auch bei schrägen Giebeln und Öffnungen. Der Ortgang ist die Bogenlänge.
- **Dicke:** Sie steht senkrecht zur Dachhaut, wie bei allen Dächern. Das Volumen jeder Schicht ist deshalb genau Dachfläche mal Schichtdicke.
- **Überstand:** Vor der Außenwand läuft das Dach mit der Neigung an der Traufe gerade weiter.
- **Darstellung:** Schnitt, 3D, Wandköpfe und Dachraum verwenden 64 Sehnen über dem ganzen Bogen. Bei 5 m Radius liegen sie höchstens 0,5 mm neben dem Kreis. Die Farbe läuft in 3D stufenlos über den Bogen.
- **Auflager:** Es rechnet mit der Neigung an der Traufe. Die Unterseite trifft die Außenwandflucht genau.
- **Dachfenster:** Ein Einbau berührt den Bogen in seiner Mitte. Sein Rahmen reicht rundum bis auf die Dachhaut. Abstände gelten auf dem Bogen, auch über den Scheitel hinweg.

### Mengen und Kennungen

Die Mengenliste nennt eine Zeile je Traufe, zum Beispiel „Dach 1 · Teil 1 · Traufe 1“, mit Radius und Neigung. Dort steht auch der Abzug für Einbauten. Die Zeile trägt die Kennung des untersten Streifens. Diese bleibt bei jeder Änderung gleich. Auch die Kennungen der anderen Streifen bleiben, Bezüge aus anderen Fachbereichen sind weiter gültig. Die Fachaufträge für Dacheinbauten, Dachsicherheit und Solar nennen ebenfalls eine Fläche je Traufe.

### IFC

Das Dach ist ein `IfcRoof` mit `BARREL_ROOF`. Über einem rechteckigen Dachrand steht der Querschnitt als `IfcIndexedPolyCurve` mit zwei `IfcArcIndex` in der Datei und wird entlang des Scheitels gezogen. Eigenschaften sind Brutto- und Nettofläche, Volumen, Dicke, Neigung, Radius und Stich. Jedes Dachfenster hat seine Öffnung in diesem einen Dach.

Der Aufbau wurde an einer handgeschriebenen Datei mit IfcOpenShell 0.8.5 geprüft, in IFC4 und IFC4.3, mit und ohne Überstand. Das Schema meldet keinen Fehler, Lage und Abmessungen stimmen, die Oberseite misst 92,7292 m². Das ist noch keine Prüfung einer Datei aus PLAN.

### Tests

| Test in `dach/tonnentest.rs` | Prüft |
|---|---|
| `masse_kommen_aus_dem_kreis` | Handrechnung für 53,13°, 45° und Überstand |
| `schraege_stuecke_zaehlen_genau` | Teilflächen ergeben das Ganze, schräges Viereck gegen ein Raster |
| `sehnen_liegen_auf_dem_kreis` | Ober- und Unterseite jeder Sehne |
| `netz_ist_geschlossen_und_so_gross_wie_die_mengen` | 3D ohne offene Kante, Volumen wie in den Mengen |
| `schnitt_folgt_dem_bogen_und_laesst_das_fenster_offen` | Höhen im Schnitt, Lücke am Dachfenster |
| `mengen_zaehlen_je_traufe_einmal` | Mengenliste, Summen, Bericht und Entwässerung |
| `dachfenster_beruehrt_den_bogen` | Neigung, Öffnung, Abstände, Rahmen |
| `aenderung_ist_ein_schritt_und_haelt_die_kennungen` | Neigung ändern, zurücknehmen, erneut öffnen |
| `bisheriges_profil_bleibt_lesbar` | Vorhandene Dateien, auch mit anderer Streifenzahl |
| `fachauftraege_nennen_eine_flaeche_je_traufe` | Auszüge für den KI-Agenten |
| `ifc_enthaelt_ein_dach_mit_kreisbogen` | Ein Dach, zwei Bögen, Lage und Größe, Öffnung |

`dach/formtest.rs` prüft zusätzlich die Wandköpfe gegen ein Raster unter dem Kreis.

## Grenzen und offene Punkte

- **Erster gemeinsamer Testlauf am 28. Dezember 2026:** Drei Tests in `dach/tonnentest.rs` schlugen fehl. Die Korrekturen sind geschrieben, der zweite Lauf steht aus.
  - Der Auszug zur Absturzsicherung nannte je Giebel 16 Randstücke. Er wurde dadurch zu lang, und das Dach fehlte für den KI-Agenten ganz. Jetzt steht jeder Giebel als ein Rand darin und heißt auch am flachen Scheitel Ortgang.
  - Fehler in der Vorgabe: Die Grenze für die Sehnen gilt senkrecht zur Sehne, gemessen wurde lotrecht. An der Traufe ergibt derselbe Abstand lotrecht 0,858 mm.
  - Fehler in der Vorgabe: Der IFC-Leser in PLAN zeichnet je angefangene 11,25° eine Sehne. Damit fehlen 3,6 % am Volumen, angenommen war höchstens 1 %. In der Datei stehen die genauen Bögen und das genaue Volumen.
- In der IFC-Ansicht von PLAN erscheint der Bogen deshalb kantiger als im eigenen 3D.
- Die Prüfbilder „Dachform-Tonnendach-Fenster“ und „Dachform-Tonnendach-Schnitt“ sind vorbereitet, aber noch nicht aufgenommen und angesehen.
- Raumhülle und Tragangaben lesen weiter die ebenen Streifen. Ihre Dachfläche liegt im Beispiel um 0,06 % unter dem Kreis. Im Überstand liegen die Streifen etwas flacher als der gezeichnete Bogen.
- Die Unterseite steht in IFC als Linienzug aus 64 Sehnen. Sie ist geometrisch kein Kreis, weil die lotrechte Dicke mit der Neigung wächst. Über einem schrägen Giebel ist das ganze Dach ein Dreiecksnetz.
- Ein vorhandenes Tonnendach behält seine Traufhöhe. Weil das Auflager jetzt mit der steileren Neigung an der Traufe rechnet, liegt es wenige Zentimeter zu tief, bis „Traufe auf Auflager setzen“ gewählt wird.
- Punkte und Schneefänge der Dachsicherheit liegen auf den Streifen. Der Vorschlag für einen Schneefang reicht nur bis zum Ende des untersten Streifens.
