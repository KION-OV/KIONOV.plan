# KOD-06 · Durchbrüche und Änderungsanfrage

Stand 29. Dezember 2026

## Prüfstand

Programm und Tests übersetzen fehlerfrei. Die zwölf neuen Tests sind noch nicht gelaufen, die fünf Prüfbilder sind vorbereitet und noch nicht aufgenommen.

## Ablauf

Unter „Koordination → Kollisionen & Wartungsräume“ gibt es neben den Befunden die Seite „Durchbrüche“. Eine Anfrage beginnt an einer Überschneidung zwischen Leitung und Wand, Geschossplatte oder Träger.

| Schritt | Wer | Wirkung |
| --- | --- | --- |
| Anfragen mit Größe, Lage und Grund | Technik | Anfrage mit fester Nummer, etwa DB-01 |
| Zustimmen, bei Bedarf mit anderer Größe, oder ablehnen | Tragwerk | Antwort mit Name, Datum und Stand von Leitung und Bauteil |
| Übernehmen | Architektur | Die Öffnung entsteht im Modell |

Anfrage und Zustimmung ändern das Modell nicht. Übernehmen lässt sich nur eine gültige Zustimmung.

**Verfall.** Ändert sich die Leitung oder das Bauteil, meldet die Anfrage „Neue Prüfung“ und nennt, was sich geändert hat. Der Zustand wird nicht gespeichert, sondern am heutigen Modell bestimmt. Deshalb gilt die Zustimmung nach der Rücknahme der Änderung wieder. Eine schon hergestellte Öffnung bleibt im Modell. Die Kollisionsprüfung führt die Stelle dann wieder als offenen Befund.

**Größe.** Das Formular schlägt die kleinste Öffnung vor, die die Leitung umschließt. Liegt aus der Trassenprüfung eine gültige Anfrage vor, gilt deren Maß. Einen Zuschlag für Dämmung oder Montage erfindet PLAN nicht.

**Tragwerk.** Ob ein Durchbruch statisch zulässig ist, entscheidet eine Person. Das Fenster zeigt Restmaße, Abstände zum Bauteilende, weitere Durchbrüche im Bauteil, die eingetragene Tragfunktion und vorhandene Werte aus dem Probelauf. Fehlt ein Rechenwert, steht das dort. Der Probelauf rechnet ohne Öffnungen.

**Rücknahme.** Jeder Schritt ist eine Fachoperation mit einem Rücknahmeschritt. Oberfläche und KI-Agent nutzen dieselben Operationen. Der Agent stimmt nie selbst zu. Eine Entscheidung trägt er nur ein, wenn der Auftrag die Person nennt. Namen stehen nicht in den Daten für den Agenten.

## Wirkung im Modell

| Bauteil | Wo die Öffnung wirkt |
| --- | --- |
| Wand | Alle Schichten, 3D-Ansicht, Grundriss in Schnitthöhe, Flächen, Volumen und Kostenfolgen |
| Geschossplatte | 3D-Ansicht, Gebäudeschnitt, Mengen, auch in mehrschichtigen Decken |
| Träger | 3D-Ansicht, Gebäudeschnitt, Volumen und Masse |

Ein hergestellter Durchbruch mit gültiger Zustimmung ist keine Überschneidung mehr, solange die Leitung ganz hindurchführt.

## Offene Punkte aus KOD-05

- Schornstein, Aufzugsschacht und Rampe haben eigene Körper. An ihrer Stelle meldet die Prüfung jetzt dieses Bauteil und nicht mehr die Platte. Der Aufzugsschacht zählt mit seinem lichten Raum, denn fremde Leitungen haben darin keinen Platz. Der Installationsschacht bleibt frei.
- Außenleitungen aus LAND-10 sind weiter nicht einbezogen. Sie haben ein eigenes Netz mit eigenen Nummern und Höhen. Befundschlüssel, Ausnahmen und Stände der Kollisionsprüfung beruhen auf dem Leitungsnetz im Gebäude. Das wäre ein eigener Umbau.

## Handrechnung

Die Werte standen vor dem ersten Lauf fest und wurden nicht an das Programm angepasst.

**Träger.** Stahlbeton 0,30 × 0,50 m, Achse von X 0,00 bis 6,00 auf Y 2,00, Unterkante 2,00 m, Oberkante 2,50 m. Ein Kanal 250 × 150 mm quert ihn bei X 2,00 von Y 0,50 bis 3,50 mit der Achse auf 2,25 m, belegt also 2,175 bis 2,325 m.

| Schritt | Maß | Höhe | Rest darunter und darüber |
| --- | --- | --- | --- |
| Technik fordert an | 350 × 250 mm | 2,125 bis 2,375 m | je 125 mm |
| Tragwerk korrigiert | 300 × 200 mm | 2,150 bis 2,350 m | je 150 mm |

- Öffnung nach der Korrektur: 0,30 × 0,20 = 0,0600 m²
- Abzug: 0,0600 × 0,30 = 0,0180 m³
- Träger: 0,30 × 0,50 × 6,00 = 0,900 m³, danach 0,882 m³

Ändert sich danach der Träger, ist das Soll „Neue Prüfung“. Die Rücknahme stellt die Zustimmung wieder her.

**Wand.** 6,00 × 2,80 × 0,24 m, Öffnung 350 × 250 mm.

- Öffnung 0,0875 m², Abzug 0,0210 m³
- Fläche 16,8000 auf 16,7125 m², Volumen 4,032 auf 4,011 m³

**Wand mit Tür.** Zusätzlich eine Tür 1,00 × 2,10 m von X 1,50 bis 2,50. Die Öffnung liegt darüber bei X 1,825 bis 2,175 und Höhe 2,325 bis 2,575 m.

- Fläche 16,8000 − 2,1000 − 0,0875 = 14,6125 m², Volumen 3,507 m³

**Decke.** Steigleitung 100 × 100 mm, Öffnung 200 × 200 mm, Platte 0,20 m dick.

- Öffnung 0,0400 m², Abzug 0,0080 m³

Alle Maße sind erfundene Prüfwerte und keine Empfehlung.

## Prüffälle

| Abnahme | Test in `durchbruch` |
| --- | --- |
| Anfrage, Korrektur, Übernahme, neue Prüfung und Rücknahme jedes Schritts | `abnahme_traeger` |
| Erneute Zustimmung nach der Änderung | `erneute_zustimmung_und_uebernahme` |
| Verfall bei Änderung von Leitung oder Bauteil | `zustimmung_verfaellt_mit_leitung_und_bauteil` |
| Reihenfolge, Ablehnung, Schließen, feste Nummern | `reihenfolge_ablehnung_und_nummern` |
| Unzulässige Maße und fehlende Angaben | `abgelehnte_eingaben` |
| Wand | `oeffnung_in_der_wand` |
| Wand mit Tür | `oeffnung_ueber_der_tuer` |
| Geschossplatte | `oeffnung_in_der_geschossplatte` |
| Schornstein, Aufzug, Rampe | `schornstein_aufzug_und_rampe_haben_eigene_koerper` |
| Speichern, Öffnen und ältere Datei | `speichern_oeffnen_und_alte_datei` |
| Anzeige in der Kollisionsprüfung und Meldung beim Verfall | `kollisionspruefung_nennt_die_anfrage` |
| KI-Agent | `agent_nutzt_dieselben_operationen` |

Prüfbilder: `Durchbruch-Anfrage`, `Durchbruch-Tragwerk`, `Durchbruch-Hergestellt`, `Durchbruch-Neue-Pruefung`, `Durchbruch-Grundriss`.

## Ablage

Anfragen stehen im Projekt unter `durchbruchsanfragen`, hergestellte Öffnungen unter `durchbrueche`. Ohne Angaben fehlen beide Felder, ältere Projekte öffnen sich wie bisher.

## Grenzen

- Wer zustimmt, prüft das Programm nicht. Name und Datum sind eingetragene Angaben.
- Öffnungen sind rechteckig und liegen achsparallel zum Bauteil. Runde Kernbohrungen fehlen.
- Keine Durchbrüche gibt es in Dachplatte, Stützen, Treppen, freien Baukörpern, Glastrennwänden sowie gebogenen, geneigten oder in der Höhe veränderten Wänden. Die Meldung nennt den Grund.
- Ein weiterer Durchbruch im selben Bauteil hebt eine Zustimmung nicht auf. Das Fenster nennt die vorhandenen.
- Der Gebäudeschnitt zeigt Öffnungen in Platten und Trägern, in Wänden noch nicht.
- Der IFC-Export enthält weder Anfragen noch Zustimmungen. Öffnungen in Wänden, Platten und Trägern fehlen dort, der Export nennt die Auslassung.
- Aufmaßregeln, nach denen kleine Öffnungen nicht abgezogen werden, sind nicht berücksichtigt.
- Beim Kopieren von Häusern bleiben Durchbrüche und Anfragen zurück, weil die Kopie keine Zustimmung hat.
- Feuerstätten und Rauchrohre sind kein Hindernis für Leitungen.
- Brandschutz und Schallschutz des Durchbruchs prüft PLAN hier nicht.

## Offen

Testlauf, Aufnahme und Sichtprüfung der Bilder, Durchbrüche im IFC-Export und in der Wandansicht des Gebäudeschnitts, Außenleitungen in der Kollisionsprüfung, Praxistest mit Fachplanung.
