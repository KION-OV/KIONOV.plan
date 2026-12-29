# KOD-04 · Änderungen in mehreren Modellen

Stand 29. Dezember 2026

## Prüfstand

Programm und Tests übersetzen fehlerfrei. Die neun neuen Tests sind noch nicht gelaufen, die Prüfbilder sind vorbereitet und noch nicht aufgenommen. Die Sollwerte unten sind von Hand gerechnet und standen vor dem ersten Lauf fest.

## Umfang

„Koordination → Stände vergleichen“ stellt zwei Stände gegenüber. Zur Wahl stehen der gespeicherte Stand, der aktuelle Planstand und eine Projekt- oder IFC-Datei auf diesem Rechner.

| Befund | Bedeutung |
| --- | --- |
| Ersetzt | Gleicher Name und gleiche Bauteilart, aber eine andere dauerhafte Kennung |
| Entfallen | Die Kennung gibt es nur im ersten Stand |
| Neu | Die Kennung gibt es nur im zweiten Stand |
| Geändert | Dieselbe Kennung mit anderer Lage, Form, anderem Typ oder anderer Eigenschaft |
| Projektdaten | Geänderte Angaben außerhalb einzelner Bauteile, etwa Regeln oder Berechnungsangaben |

Jeder Befund führt Geometrie, Typ und Eigenschaften in drei getrennten Listen und nennt Geschoss und zuständiges Fachmodell. Beide Stände werden vor dem Vergleich vollständig als IFC-Modell gelesen, mit allen Geschossen und Fachbereichen. Die Anzeige in Plan und 3D geht nicht in die Rechnung ein.

Der Vergleich läuft im Hintergrund und ändert nichts am Projekt. Deshalb gibt es keinen Rücknahmeschritt. Der Fachauftrag „Stände vergleichen“ gibt dem KI-Agenten dieselben Befunde als Auskunft. Nach dem Weiterzeichnen ist das Ergebnis als älter gekennzeichnet.

## Handrechnung

Vier Wände, je 6,00 m lang, 0,24 m dick und 2,80 m hoch.

| Änderung | Soll |
| --- | --- |
| Wand 1 rückt im Plan 350 mm nach unten, also nach Süden | Geändert · Verschoben, Osten 0 mm, Norden −350 mm, Höhe 0 mm |
| Wand 2 gelöscht | Entfallen |
| Wand 3 gelöscht und als gleichnamige Wand mit 5,00 m neu gezeichnet | Ersetzt |
| Wand 4 bleibt | kein Befund |

Wand 3 im Einzelnen:

- Wandfläche: 6,00 × 2,80 = 16,80 m² und 5,00 × 2,80 = 14,00 m²
- Rauminhalt: 16,80 × 0,24 = 4,032 m³ und 14,00 × 0,24 = 3,360 m³
- Außenmaße: 6000 × 240 × 2800 mm und 5000 × 240 × 2800 mm

Trennung von Typ und Geometrie: Ein Aufbau aus 10 + 220 + 10 = 240 mm wird zu 15 + 210 + 15 = 240 mm. Außenmaße und Rauminhalt bleiben gleich. Soll ist ein Typbefund ohne Geometriebefund.

## Prüffälle

| Abnahme | Test in `referenzen::staende` |
| --- | --- |
| Verschiebung, Löschung und Ersatz sind verschiedene Befunde | `verschoben_entfallen_und_ersetzt_sind_verschieden` |
| Gleich neu gezeichnet bleibt ein Ersatz | `unveraendert_neu_gezeichnet_bleibt_ein_ersatz` |
| Geometrie, Typ und Eigenschaften getrennt | `typ_und_eigenschaft_stehen_getrennt_von_der_geometrie` |
| Referenzhotel, unabhängig vom gezeigten Geschoss | `referenzhotel_unabhaengig_von_der_anzeige` |
| Mehrdeutige Namen ergeben keinen geratenen Ersatz | `mehrfach_vergebene_namen_bleiben_getrennt` |
| Projekt- und IFC-Datei | `dateien_werden_wie_der_plan_verglichen` |
| Leerer Stand | `leerer_stand_ist_zulaessig` |
| Hintergrund, Modell bleibt unverändert | `der_vergleich_laeuft_im_hintergrund_und_aendert_nichts` |
| Auskunft für den Agenten | `agent_erhaelt_nur_eine_auskunft` |

Am Referenzhotel wird zuerst nur das gezeigte Geschoss gewechselt. Soll ist kein Befund. Danach entfällt im 1. Obergeschoss die 2,00 m lange Rückwand eines Bads, während das Erdgeschoss oder das 3. Obergeschoss gezeigt wird. Soll ist in beiden Fällen dieselbe Liste mit genau einer entfallenen Wand.

Prüfbilder: `Staende-Alle-Befunde`, `Staende-Ersetzt`, `Staende-Geaendert`.

## Grenzen

- KIONOV.coordinate richtet fremde Modelle aus und vergleicht deren Revisionen. PLAN übernimmt eine hinterlegte Lage aus „IFC überlagern“ und passt selbst nichts ein. Ohne hinterlegte Lage gilt der eigene Nullpunkt der Datei, ein Hinweis nennt das.
- Ein Ersatz wird nur erkannt, wenn der Name in beiden Ständen genau einmal vorkommt. Sonst stehen Löschung und Neubau getrennt mit einem Hinweis.
- Verglichen wird, was der IFC-Export schreibt. Inhalte, die er auslässt, erscheinen nur als Projektdaten. Eine IFC-Datei enthält keine Projektdaten.
- Eine Änderung kann am Bauteil und zusätzlich bei den Projektdaten stehen.
- Bauteile ohne lesbaren Körper werden gezählt und als nicht verglichene Form genannt.

## Offen

Testlauf, Aufnahme und Sichtprüfung der Bilder, Praxistest mit zwei Ständen eines echten Projekts.
