# BIM-38 · Vordächer, Glasdächer und Wintergärten

Stand 29. Dezember 2026

## Umfang

- **Vordach** an der Außenseite einer Wand, auskragend, abgehängt oder auf Stützen. Mit Gefälle, Rinne oder Tropfkante und Fallrohr. Eindeckung aus Glas, Blech, Holz oder Beton.
- **Wintergarten** aus drei verglasten Wänden, einer Bodenplatte und einem Glasdach, das an die Hauswand anschließt.
- **Lichtband und Glasdach** als Einbau in der Dachfläche, zusammen mit den Dachfenstern aus [BIM-24](../BIM-24/Dacheinbau.md).
- **Verglasung** überall gleich: Felder, Sprossen, Randprofil, Lüftungsflügel je Feld und Sonnenschutz.

Bemessen wird hier nichts. Balkone und weitere Dachformen gehören zu BIM-32 und BIM-36.

## Aufbau

Der Code liegt in [`src/vorbau.rs`](../../src/vorbau.rs) mit [Verglasung](../../src/vorbau/glas.rs), [Geometrie](../../src/vorbau/geometrie.rs), [Fachoperation](../../src/vorbau/vorgang.rs), [Nachführung](../../src/vorbau/nachfuehren.rs), [Raumform](../../src/vorbau/huelle.rs), [Ansichten](../../src/vorbau/ansicht.rs), [Mengen](../../src/vorbau/mengen.rs), [Arbeitsbereich](../../src/vorbau/fenster.rs), [Fachauftrag](../../src/vorbau/fachauftrag.rs) und [IFC](../../src/ifc/vorbau.rs).

- **Wintergarten aus vorhandenen Bauteilen.** Die drei Wände, ihre Fenster und die Bodenplatte sind gewöhnliche Bauteile. Breite, Tiefe und Traufe stehen nur dort. Wer eine Wand verschiebt, ändert Glasdach, Platte und Raum mit.
- **Höhen.** Vordach und Glasdach haben eine Anschlusshöhe an der Wand, der Wintergarten zusätzlich eine Traufhöhe und die Dicke der Bodenplatte. Alle Höhen zählen ab dem Fußboden des Geschosses.
- **Raum.** Der Wintergarten ist ein Raum mit der Angabe beheizt, unbeheizt oder offen. Die Angabe gilt auch für Heizlast und Analyse. Eine Änderung in der Heizlast wirkt zurück.
- **Raumhülle.** Glasdach, Giebel und Lichtband sind eigene Flächen. Die Hauswand liegt bis zum Anschluss am Wintergarten, der Streifen darüber an der Außenluft. Volumen und mittlere Höhe folgen dem geneigten Dach. Ein U-Wert gilt nur mit Quelle.
- **Tragwerk.** Es erhält Lage, Anschluss, Tragart und die belegte Eigenlast. Ohne Quelle bleibt die Last als offen benannt. Stützen des Vordachs sind Stützen des Tragwerksmodells.
- **Mengen.** Je Bauteil mit Kennung, Einheit und Baustoff. Ein nicht angegebenes Rahmenmaterial bleibt offen. Preise sind nicht enthalten.
- **Änderung.** Handbedienung und KI-Agent nutzen dieselbe Fachoperation, jede Änderung ist ein Rücknahmeschritt. Projekte ohne Vorbauten bleiben in der Datei unverändert.

## Bedienung

Einstieg über die Suche „Vordächer und Wintergärten“, den Projektbrowser oder einen Rechtsklick auf eine Wand. Im Arbeitsbereich wählt ein Klick neben die Wand Stelle und Seite. Das Formular nennt die nächste fehlende Angabe, die Vorschau zeigt das Ergebnis vor der Übernahme. Lichtbänder setzt der Bereich „Dachfenster und Einbauten“.

## Abnahmefall

Vordach 2,40 × 1,20 m über dem Eingang, Wintergarten 4,00 × 3,00 m an der Südwand und Lichtband 1,20 × 4,80 m im Flachdach. Rechenweg und Sollwerte stehen im [Prüfblatt](Pruefblatt.md), festgelegt vor dem ersten Vergleich mit dem Programm. Nachrechnen lassen sie sich mit [Handrechnung.py](Handrechnung.py).

| Test in `src/vorbau/tests.rs` | Prüft |
|---|---|
| `vordach_nach_handrechnung` | V1 bis V7 |
| `wintergarten_nach_handrechnung` | W1 bis W12 |
| `lichtband_nach_handrechnung` | L1 bis L3 und L5 |
| `verbreitern_zuruecknehmen_und_erneut_oeffnen` | B1 bis B8, danach wieder W1 bis W12, auch nach Speichern und Öffnen |
| `raumhuelle_fuehrt_wintergarten_und_streifen` | H1 bis H3, Lichtband, U-Wert mit und ohne Quelle |

Weitere Tests decken Beheizung, verschobene Wände, Stützen, Entfernen, abgelehnte Eingaben, Mengen, Lasten, Schnitt, Ansicht, 3D, IFC und alte Projekte ab. Der [Fachauftrag](../../src/vorbau/tests/agent.rs) und die [Bedienung](../../src/vorbau/tests/bedienung.rs) mit echten Eingabeereignissen in vier Fenstergrößen haben eigene Tests.

## Prüfstand

Der erste gemeinsame Testlauf vom 28. Dezember 2026 hat App und Tests übersetzt. V1 bis V7, W1 bis W12, B1 bis B8 und L1 bis L3 stimmten mit der Handrechnung überein. Neun Tests zu Vorbauten scheiterten:

- Der Raum eines neuen Wintergartens verlor bei der Übernahme seinen Namen und wartete auf eine Zuordnung. Der Eintrag im Raumbuch entsteht jetzt erst, wenn die Kennungen der neuen Wände feststehen.
- Ein Wintergarten ließ sich an der Innenseite der Hauswand anbauen. Vordach und Wintergarten lehnen das jetzt mit Hinweis ab.
- Die übrigen Fehler lagen in den Prüfungen selbst. Sie ließen die Rinne vor dem Vordach und das Dachgefälle von 2 % außer Acht oder zählten eine Zeichnung des Prüfablaufs als Änderung.

Nach den Korrekturen bestehen im gemeinsamen Testlauf vom 29. Dezember 2026 alle Tests zu diesem Paket, auch H1 bis H3 und L5. Die Prüfbilder sind aufgenommen und angesehen. Eine Abnahme am laufenden Programm steht aus.

## Offen

- Ein ringsum von Wänden umschlossener Innenhof gilt im Plan als Raum. Dort lehnt das Programm Vordach und Wintergarten ab.
- Regenwasser: Die Regenfläche steht fest, die Entwässerungsberechnung übernimmt Vordach und Glasdach noch nicht.
- Lüftungsflügel im Glasdach zählen zur Verglasung, werden in IFC aber nicht als Öffnung geschrieben. Rinne und Fallrohr stehen dort nur als Angabe.
- Das Analysemodell kennt das Lichtband nicht. Es wirkt bisher nur in der Raumhülle, die Heizlast und Lüftung lesen.
- An Vorderwand und Hausanschluss bleibt unter dem geneigten Glasdach ein schmaler Keil, der nur in der Darstellung sichtbar ist.
- Die Ansicht zeichnet Vordach und Glasdach über Fenster, die davor liegen.
- Wärmebrücken am Anschluss, Glasstatik und Absturzsicherung sind nicht enthalten.
