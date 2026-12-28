# BIM-35 · Raum- und Geschosstypen

Wiederkehrende Räume und ganze Geschosse lassen sich als Typ führen, etwa Hotelzimmer, Bad, Wohnung oder Regelgeschoss. Jedes Vorkommen besteht aus echten Bauteilen mit eigenen Kennungen. Es folgt seinem Typ, bis jemand es bewusst ändert oder löst.

Das Prüfhaus ist erfunden und beruht auf keinem realen Projekt.

## Umfang

| Teil | Verhalten |
| --- | --- |
| Raumtyp | Entsteht aus einem oder mehreren gezeichneten Räumen oder aus gewählten Bauteilen. Er umfasst Wände, Öffnungen mit Ausstattung, Möbel, Innenausbau, Raumname, Nutzung und Bodenbelag. |
| Geschosstyp | Entsteht aus einem ganzen Geschoss. Raumtypen darin bleiben enthalten und folgen weiter ihrem eigenen Typ. |
| Einsetzen | An einer oder mehreren Lagen, auch gedreht und gespiegelt. Geschosstypen gehen in leere Geschosse oder auf neue Geschosse obenauf. |
| Anschlüsse | Liegt am Rand schon eine passende Wand, teilen sich beide Räume diese Wand. So bleibt eine durchgehende Außen- oder Flurwand ein Bauteil, und nur Fenster und Türen darin gehören zum Zimmer. Ohne Wand an dieser Stelle setzt der Typ sein eigenes Wandstück. |
| Änderung am Typ | Die Vorschau nennt, wer folgt und wer welche Abweichung behält. Die Übernahme ist ein Schritt im Verlauf. |
| Abweichung | Wird bei jeder Änderung von Hand erkannt und je Eigenschaft gemerkt: Lage, Breite, Höhe, Brüstung, Aufbau, Ausstattung oder entfernt. Alles andere folgt weiter dem Typ. |
| Zurück zum Typ | Je Abweichung oder für das ganze Vorkommen |
| In den Typ übernehmen | Der Stand eines Vorkommens wird zum neuen Stand des Typs. |
| Lösen | Die Bauteile bleiben mit ihren Kennungen stehen und folgen nicht mehr. |

## Aufbau in PLAN

Der Kern steht in `src/raumtypen/`. Fenster, Kontextmenü und KI-Agent verwenden denselben Auftrag. Die Vorschau ist dieselbe Rechnung ohne Übernahme.

| Datei | Aufgabe |
| --- | --- |
| `raumtypen.rs` | Daten von Typ, Teil, Vorkommen und Abweichung, Prüfung beim Laden |
| `lage.rs` | Verschieben, Drehen und Spiegeln, auch verschachtelt |
| `lesen.rs`, `schreiben.rs` | Bauteile mit dem Typ vergleichen und in das Modell schreiben |
| `erfassen.rs` | Räume, Auswahl oder Geschoss als Vorbild aufnehmen |
| `abgleich.rs` | Abweichungen nach jeder Änderung nachführen, Vorkommen beim Kopieren eines Geschosses mitnehmen |
| `auftrag.rs`, `fachauftrag.rs` | Fachoperation und Auftrag des KI-Agenten |
| `mengen.rs`, `uebergabe.rs` | Mengen je Typ und Übergabe der Räume an andere Fachteile |
| `ansicht.rs`, `fenster.rs`, `fenster/` | Umrisse im Plan, Fenster mit Liste, Formularen und Vorschau |

Grundriss, Schnitt, Ansicht, 3D, Mengen und IFC lesen die Bauteile selbst. Für Raumtypen gibt es dort keinen zweiten Datenbestand. Projekte ohne Typen erhalten kein neues Feld in der Datei.

### Übergabe an Wohnungen und Einheiten

`raumtypen::raumvorkommen` liefert je Vorkommen Name, Typ, Geschoss, die Schlüssel der Räume mit Fläche und ob es abweicht. Eigene Daten zu Einheiten legt BIM-35 nicht an. Sie gehören zu BIM-34.

## Prüfhaus

Koordinaten in Metern. Drei Geschosse, Achsmaß 16,00 × 8,00 m, lichte Höhe 2,60 m.

| Teil | Festlegung |
| --- | --- |
| Außenwände | 30 cm auf den Achsen x 0 und 16, y 0 und 8 |
| Flurwand | 20 cm auf y 6 |
| Trennwände | 20 cm auf x 4, 8 und 12 von y 0 bis 6 |
| Bäder | Je Zimmer zwei Wände mit 10 cm und 2,00 m Achslänge in der Ecke zum Flur |
| Fenster | 1,40 × 1,40 m mit 0,90 m Brüstung, nach der Änderung am Typ 1,80 × 1,50 m mit 0,80 m |
| Türen | Zimmer 0,90 × 2,10 m, Bad 0,80 × 2,00 m, eine Zimmertür 1,01 × 2,10 m |
| Gespiegelt | Je zwei Zimmer im ersten und zweiten Geschoss, keines im dritten |

### Rechenwege

Die Sollwerte stehen in [Pruefblatt.csv](Pruefblatt.csv). Sie sind vor der Umsetzung von Hand gerechnet und festgelegt. Ein Wert aus dem Programm wird nie zum Sollwert.

**Räume.** Zwischen zwei Trennwänden bleiben 4,00 − 0,20 = 3,80 m, am Gebäudeende 4,00 − 0,15 − 0,10 = 3,75 m. Die Tiefe ist 6,00 − 0,15 − 0,10 = 5,75 m. Ein Bad an der Trennwand misst 1,85 × 1,85 m, an der Außenwand 1,80 × 1,85 m. Dem Zimmer nimmt es mit seinen Wänden 1,95 × 1,95 m oder 1,90 × 1,95 m.

**Wände in den Vorkommen.** Eine gemeinsame Trennwand zählt nur einmal. Je Geschoss sind das 3 × 6 + 4 × 4 = 34 m, in drei Geschossen 102 m.

**Fenster.** Vorher 12 × 1,40 × 1,40 = 23,52 m², nachher 12 × 1,80 × 1,50 = 32,40 m².

**Zimmertüren.** 11 × 0,90 × 2,10 + 1,01 × 2,10 = 22,911 m².

**Drehung.** Bei 90° wird aus der Stelle (x, y) im Typ die Stelle (30 − y, x) im Plan. Die Fenstermitte (2, 0) liegt dann bei (30, 2).

## Tests

Die Tests stehen in `src/raumtypen/tests.rs`. Jeder Wert aus dem Prüfblatt wird mit dem Modell verglichen. Ein fehlender oder zusätzlicher Wert lässt den Test fehlschlagen.

| Prüfung | Inhalt |
| --- | --- |
| Abnahmefall | Zwölf Zimmer, vier gespiegelt, eine breitere Tür. Fenster am Typ ändern, elf Zimmer folgen vollständig, das zwölfte behält seine Tür. Mengen, Kennungen, ein Schritt zurück und vor, Speichern, Öffnen und eine weitere Änderung danach. |
| Regelgeschoss | Ein Geschoss mit vier Zimmern als Vorlage für zwei weitere. Eine Änderung am Zimmertyp erreicht alle zwölf Zimmer. |
| Lage | Drehen, Spiegeln, Umkehren und Verschachteln mit einem Wert von Hand |
| Spiegelbild | Türflügel schlagen spiegelbildlich auf, Fenster behalten die Außenseite |
| Räume | Namen und Übergabe für alle 24 Räume |
| Lösen, Zurücksetzen, Übernehmen, Entfernen | Je ein Fall. Eine gemeinsame Wand bleibt für den Nachbarn stehen. |
| Gelöschtes Fenster | Bleibt nach einer Änderung am Typ entfernt, bis es zurückgesetzt wird |
| Möbel und Bodenbelag | Gehen gespiegelt mit |
| Geschoss kopieren | Die Kopie folgt dem Typ |
| Unpassende Aufträge | Sieben Fälle, das Projekt bleibt unverändert |
| Bestehende Projekte | Ohne Typen unverändert lesbar |
| KI-Agent | Vollständiger Ablauf von der Antwort über die Vorschau bis zur Rücknahme |

Die Fensterprobe hat sieben neue Bilder: Übersicht, Anlegen, Einsetzen, Vorschau, Abweichung, Grundriss und Geschosstyp.

## Stand

Kern, Fachauftrag, Fenster, Tests und Prüfbilder sind geschrieben. Programm und Tests übersetzen fehlerfrei. Gelaufen sind die Tests noch nicht, auch der Vergleich mit dem Prüfblatt steht aus. Die Bilder der Fensterprobe sind nicht aufgenommen, das Fenster ist also noch nicht am Bildschirm geprüft.

## Offene Punkte

| Thema | Stand |
| --- | --- |
| Weitere Bauteile | Treppen, Schächte, Stützen, Leitungen, Maßketten und Bedingungen gehören noch nicht zum Typ. |
| Wandaufbau am Typ | Direkt am Typ ändern sich Maße und Lage von Öffnungen. Wanddicke, Aufbau, Wandlage und Möbel ändert man in einem Vorkommen und übernimmt sie in den Typ. |
| Möbel | Ihre Stelle und Richtung werden gespiegelt. In sich unsymmetrische Möbel behalten ihre Form. |
| Gruppe kopieren | Kopierte Bauteile sind frei und folgen keinem Typ. |
| Geschoss kopieren | „Geschoss kopieren“ übernimmt weiterhin keine Möbel und keinen Innenausbau. In der Kopie erscheinen sie als entfernt und lassen sich zurücksetzen. Der Geschosstyp nimmt sie mit. |
| IFC | Bauteile, Räume und Öffnungen werden ausgegeben. Die Zugehörigkeit zum Raumtyp fehlt noch. |
| Große Projekte | Die Vorschau rechnet nur bei neuer Eingabe oder geändertem Plan, aber im Fensterablauf. Die Dauer bei vielen Hundert Vorkommen ist nicht gemessen. |
| Fachliche Abnahme | Offen |
