# LAND-12 · Lageplan, Absteckung und Übergabe

29. Dezember 2026 · nur erfundene Daten · [Handrechnung](Handrechnung.md) · [Lagebild](../../src/grundstueck/lageplan/lagebild.rs) · [Planstände](../../src/grundstueck/lageplan/stand.rs) · [Absteckung](../../src/grundstueck/lageplan/absteckung.rs) · [Umfang](../../src/grundstueck/lageplan/umfang.rs) · [Tests](../../src/grundstueck/lageplan/tests.rs)

**Prüfstand:** Die Sollwerte standen vor der Umsetzung fest. Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Prüfbilder sind aufgenommen und angesehen. In einem CAD-, IFC- oder Vermessungsprogramm wurde noch keine Datei geöffnet.

## Bedienung

**Standort → Kataster und OSM → Lageplan und Absteckung**

1. Oben die Ansicht wählen: Außenanlagen und Höhen, Absteckplan, Geländeschnitte und Längsprofile der Wege. Rad und Ziehen vergrößern und verschieben, ein Doppelklick zeigt wieder das ganze Blatt.
2. Rechts stehen Lage- und Höhenbezug und alles, was noch offen ist.
3. Vor der Weitergabe unter **Übergebene Planstände** den Stand festhalten. Danach zeigt PLAN „Aktuell“ oder „Veraltet“ mit den geänderten Teilen, Punkten und Mengen.
4. Unter **Weitergeben** ein Format wählen. Darunter steht, was die Datei enthält und was fehlt. **Datei schreiben …** fragt nach dem Ort. PLAN verschickt nichts.
5. **Rückmessung** liest eine Punktliste vom Vermessungsgerät und nennt je Punkt die Abweichung. Ein Urteil gibt es nur mit eingegebener Toleranz.
6. Eigene Schnitte und eigene Absteckpunkte ergänzen die automatischen.

Jede Änderung ist ein Schritt, Strg+Z nimmt sie zurück. Der KI-Agent nutzt über den Fachauftrag **Lageplan und Absteckung** dieselben Vorgänge und gibt Auskunft zu Ständen und Mengen. Er sieht nur lokale Meter. Dateien schreibt immer eine Person.

Im Planbuch gibt es drei neue Zeichnungsarten: **Außenanlagen und Höhen** (F), **Absteckplan** (V) und **Geländeschnitt** (Q). Sie erscheinen, sobald Gelände aufgenommen ist.

## Ein Stand für alles

Plan, Koten, Schnitte, Absteckpunkte, Mengen und Dateien lesen dasselbe Lagebild. Es wird aus dem Projekt abgeleitet und nicht gespeichert. Punktliste, LandXML, DXF und PDF tragen dieselbe kurze Kennung des Stands.

Ein festgehaltener Stand enthält das Gelände, die Punkte, die Mengen und je Teil eine Prüfsumme. Die Teile sind Lage und Höhenbezug, Gelände, Gebäude, Wege, Leitungen, Außenanlagen sowie eigene Schnitte und Punkte. Die Differenz am Gelände rechnet PLAN aus dem alten und dem neuen Netz.

| Herkunft | Regel |
|---|---|
| Lagebezug | Zuerst die Projektvermessung, sonst die Lage des Grundstücks, sonst „Lokale Koordinaten“ |
| Widerspruch zwischen zwei Angaben ab 1 mm | sperrt Absteckung, Festhalten und jede Ausgabe |
| Gebäudeecken | Außenflucht der Wände im EG, Höhe ist der Fußboden im EG. Wechselt die Wanddicke, gibt es dort zwei Punkte. |
| Wege | Achse, linker und rechter Rand an jeder Station mit Knick, Oberkante Belag |
| Leitungen und Schächte | nur geplante, ab der Außenwand. Der Punkt nennt Rohrsohle, Achse, Scheitel oder Unterkante. |
| Fehlende Höhe | bleibt „offen“ und in der Punktliste leer, nie 0 |

**Punktnummern** folgen der Reihenfolge im Modell, etwa `G1.1`, `W1.3L` oder `AL-01.2`. Kommt eine Ecke dazu, verschieben sich die folgenden Nummern. Deshalb nach jeder Änderung die ganze Liste neu übergeben und nie einzelne Punkte mischen.

## Umfang je Format

| Angabe | Punktliste | LandXML 1.2 | DXF | IFC4 | PDF |
|---|---|---|---|---|---|
| Absteckpunkte | alle, offene Höhe leer | alle, ohne Höhe nur Nord und Ost | alle, ohne Höhe auf eigenem Layer | nur mit Höhe, `IfcAnnotation` | Absteckplan mit Koordinaten |
| Gelände | nein | Planung und Bestand als Netz | ein Netz, mit Planung die Planung | wie DXF, `IfcGeographicElement` | Höhenlinien und Koten |
| Wege | nur Punkte | Achsen mit Bögen und Gradiente | Achse und Ränder als Sehnen | nein | Fläche, Gefälle, Längsprofil |
| Leitungen | nur Punkte geplanter | nur Punkte geplanter | Linien, ohne Höhe auf eigenem Layer | Rohre und Schächte aus LAND-10 | Verlauf und Querung im Schnitt |
| Gebäude | Ecken | Ecken | Außenflucht | eigene IFC-Ausgabe | Außenflucht und Fußboden EG |
| Freianlagen | nein | nein | nein | aus LAND-09 | nein |
| Schnitte | nein | nein | Schnittlinien | nein | A-A, B-B und eigene |
| Bezugssystem | Kopfzeilen | EPSG-Code und Höhenbezug | nur als Text | `IfcMapConversion`, nur mit Projektvermessung | Text am Blattrand |
| Mengen | nein | nein | nein | nein | Abtrag und Auftrag |

- **Punktliste:** UTF-8, Semikolon, Dezimalpunkt, vier Nachkommastellen. Beim Lesen gelten die Spaltennamen. X und Y nimmt PLAN nicht an, weil Vermessung und Zeichnung sie gegeneinander tauschen.
- **LandXML:** Werte als Nord, Ost, Höhe. Die Planung steht vor dem Bestand, weil manche Programme nur die erste Fläche lesen. Stufen stehen als Rampe von 1 mm. Die Uhrzeit der Ausgabe ist nicht gesetzt.
- **DXF:** Meter, `AC1015` mit dem Kopf der vorhandenen Ausgabe. Gebäude und Schnittlinien liegen auf 0. Für die Rückgabe an PLAN eignet sich LandXML.
- **IFC:** Grundstück und Gebäude haben denselben Nullpunkt. Die Abdeckung in [IFC-09](../IFC-09/Schemata.md) führt `IFCANNOTATION` jetzt als teilweise geschrieben.
- **PDF:** je Zeichnung eine Seite von A3 bis A1 im größten passenden Maßstab. Einen Plansatz mit Schriftfeld und Ausgaben erstellt das Planbuch.

Kosten stehen in keiner Ausgabe. Die Mengen haben dauerhafte Kennungen für die Kostenseite, zum Beispiel `gelaende/abtrag` und `weg/Zufahrt Garage/flaeche`.

## Abnahme und Sollwerte

| Prüfung | Sollwert | Test |
|---|---|---|
| Zehn Gebäudeecken, vier Punkte der Zufahrt, zwei der Leitung AL-01 | Lage und Höhe laut Handrechnung auf 0,1 mm, in Punktliste, LandXML und DXF mit eigenem Leser geprüft | `absteckpunkte_in_liste_landxml_und_dxf_stimmen_mit_der_handrechnung` |
| Dieselben Punkte über Platzierung und Kartenbezug der IFC-Datei | gleiche Werte | `ifc_punkte_liegen_im_gitter_an_derselben_stelle` |
| Punktliste schreiben und zurücklesen | höchstens 0,05 mm je Achse durch Rundung | `punktliste_kommt_ohne_abweichung_zurueck` |
| Rückmessung +12, −9 und +5 mm | Lage 15,0 mm, Höhe +5,0 mm, Urteil nur mit Toleranz | `rueckmessung_nennt_abweichung_und_nur_eine_eingegebene_toleranz` |
| Wanddicke 0,36 auf 0,30 m | zwei Ecken mit 0,03 m Versatz | `versprung_der_wanddicke_ergibt_zwei_ecken` |
| Schnitt B-B | Abtrag 2,637957 m², Auftrag 2,202957 m² | `gelaendeschnitte_haben_die_flaechen_der_handrechnung` |
| Eigene Linie C-C | Abtrag 5,79375 m², Auftrag 0 | derselbe Test |
| Zwei Netze, 10 × 10 m | je 2,500 m³ | `differenz_zweier_netze_ist_exakt` |
| EG um 10 cm angehoben | Stand veraltet, Abtrag 0, Auftrag zwischen 53,60 und 55,46 m³, dazu die Prismensumme aus beiden LandXML-Dateien | `angehobenes_gelaende_macht_den_stand_veraltet_und_belegt_die_mengen` |
| LandXML über den Leser aus LAND-02 | gleiches Netz, gleicher Bezug, 900 m² | `landxml_kommt_als_gelaende_im_selben_bezug_zurueck` |
| Widerspruch, fehlender Bezug, fehlende Höhe | gesperrt, lokal benannt oder offen | `ohne_bezug_bleibt_die_liste_lokal_und_ein_widerspruch_sperrt`, `mengen_ohne_angabe_bleiben_offen` |
| Rücknahme, ältere Projektdatei, KI-Agent | je ein Schritt, ohne Eintrag bleibt die Datei gleich | `eigene_eintraege_sind_je_ein_schritt_und_alte_projekte_oeffnen_sich`, `agent_haelt_einen_stand_ueber_dieselbe_operation_fest` |

Prüfbilder: `Lageplan-Aussenanlagen`, `Lageplan-Absteckung`, `Lageplan-Schnitt` und `Lageplan-Veraltet`.

## Grenzen

- Bögen der Wege stehen im DXF und unter dem Längsprofil des Bestands als Sehnen zwischen den Querschnitten. LandXML enthält die echten Bögen.
- Bei mehreren Häusern enthält der Plan nur das geöffnete Haus. Liegt es nicht im Nullpunkt des Projekts, ist die Ausgabe gesperrt.
- Die Schnitte zeigen das Gebäude als Umriss auf dem Fußboden im EG. Keller und Fundamente stehen im Gebäudeschnitt.
- Aushub der Baugrube und Rohraushub sind nicht im Geländeabtrag enthalten. Der Aushub der Leitungen steht als eigene Menge.
- Ob ein Punkt in der Örtlichkeit stimmt, entscheidet die Vermessung. PLAN schlägt keine Toleranz vor.
- Lichtraum, Entwässerung und Grenzabstände bewertet dieses Paket nicht.

## Offen

- Gemeinsamer Testlauf und Durchsicht der vier Prüfbilder, vor allem die Lage der Beschriftungen im Absteckplan.
- Die LandXML-Datei gegen das Schema 1.2 prüfen und LandXML, DXF und IFC in je einem fremden Programm öffnen.
- Preise zu den Mengen kommen aus KOS-03.
