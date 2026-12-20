# Aufmaß im Wohnhaus

**Ziel** Eine Messung lässt sich bis zu ihrem Beleg, ihrer Strecke und der aktuellen Modellgeometrie zurückverfolgen. Kontrollen zählen unabhängig von den Strecken, mit denen wir den Maßstab bestimmt haben. Die Übung enthält vier erfundene Laserdistanzmessungen.

## So prüfst du den Anbau

1. Im Einstieg **Wohnhaus mit Anbau** wählen. Über die Suche **#125** aufrufen und **Aufmaß** öffnen. Bei einem ausgewählten Bauteil zeigt das Feldbuch das zugehörige Maß.
2. **Anbau · Ostfenster** vergleicht 2.803 mm mit 2.800 mm. Das Modell ist 3 mm schmaler. Die Differenz liegt innerhalb des Entwicklungsziels von 5 mm für separat aufgenommene Details.
3. **Anbau · Ostwand** vergleicht 5.973 mm mit 6.000 mm. Das Modell ist 27 mm länger. Die Auswertung fordert zur Nachmessung auf. Die Wand bleibt unverändert.
4. Zum Üben **Messung korrigieren** wählen. Im Feld **Beleg** „Zweites Testprotokoll“ und im Feld **Gemessen (mm)** den neuen Übungswert 5.991 eingeben. Die Vorschau zeigt die neue Differenz von 9 mm. **Vormerken** aktualisiert nur den Entwurf. **Übernehmen** schreibt die Korrektur mit derselben Messungskennung ins Projekt. **Strg+Z** stellt das bisherige Feldbuch wieder her.
5. **Übergang zum Haupthaus** bleibt offen, obwohl das Modell dieselbe Breite wie die Beispielmessung hat. Ein Fertigungsmaß braucht eine eigene dokumentierte Gegenkontrolle vor Ort. Eine Korrektur übernimmt keinen alten Vermerk. Die Lage und Breite müssen zum damaligen Zustand passen. Eine verschobene, versetzte oder neu gezeichnete Öffnung verlangt eine erneute Prüfung.
6. Über **CSV sichern** den aktuellen Bericht in einen eigenen lokalen Ordner schreiben. Er enthält auch Orte, Belege und Vermerke. Das reguläre Planpaket enthält diesen Bericht nicht. Die Projektdatei selbst enthält das Feldbuch. Wer sie weitergibt, teilt auch die darin erfassten Angaben.

## Freie Messungen und Kontrollstrecken

Ein ausgewähltes Fenster, eine Tür, Wand, Linie oder Maßlinie lässt sich über **+ Messung** direkt verbinden. Für eine unabhängige räumliche Strecke Start und Ende als X, Y, Z in Metern eintragen. Im Feld **Messgruppe** bezeichnet ein Name denselben Koordinatenraum. Ortsnamen dürfen sich wiederholen. Die Kennung unter **Beleg** steht für genau eine Messung, etwa „Blatt 4, Zeile 8“.

Das folgende synthetische Zimmer hat im unskalierten Raum die Seitenlängen 2 und 2,5. Alle drei Strecken beginnen im Ursprung. Jede gehört zur Messgruppe „Zimmer 1“. Für jede Strecke eine eigene Belegnummer und 1 mm Unsicherheit angeben. Bei freien Koordinaten **Punkte bereits metrisch** ausschalten.

| Rolle | Endpunkt | Gemessen | Ergebnis im Modell |
|---|---|---:|---|
| Skalierung | X 2, Y 0, Z 0 | 4.000 mm | Faktor 2, kein Kontrollmaß |
| Kontrolle Gebäude | X 0, Y 2,5, Z 0 | 5.020 mm | 5.000 mm, Differenz −20 mm |
| Kontrolle Gebäude | X 2, Y 2,5, Z 0 | 6.410 mm | 6.403,1 mm, Differenz −6,9 mm |

Die Skalierung minimiert die Summe der quadrierten Abweichungen zwischen skalierten Modellstrecken und Messwerten, gewichtet mit dem Kehrwert der quadrierten Unsicherheit. Sie wirkt nur in dieser Messgruppe. Kontrollmaße verändern sie nie. Eine fehlende Skalierung, ein fehlender Bauteilbezug oder eine zu hohe angegebene Unsicherheit zählen nicht als bestandene Kontrolle. Gleiche Belege und wiederholte Strecken, auch in umgekehrter Richtung, lassen sich nicht doppelt zählen. Für eine Nachmessung den alten Eintrag korrigieren.

Die Anzeige nennt die Zahl der passenden Maße über der Gesamtzahl. Im Hinweis zur Quote steht das 95. Perzentil der absoluten Fehler nach dem Rangverfahren. Bei fehlenden Werten bleibt dieses Perzentil offen. Die gezeigten Grenzen von 20 bzw. 5 mm sind Entwicklungsziele. Es gibt hier weder einen Gutachterentscheid noch eine automatische Freigabe zur Fertigung. Eine manuelle Eingabe kann die tatsächliche Unabhängigkeit vor Ort nicht garantieren.

## Was diese Stufe leistet

Das lokale Feldbuch vergleicht Modelllängen mit Kontrollmaßen, markiert offene Punkte und hält Belegangaben fest. „Foto“, „Videobild“ und „Punktwolke“ sind in diesem Feldbuch Angaben zur Quelle. Die bloße Eingabe dieser Angaben rekonstruiert kein Gebäude. Die räumliche Rekonstruktion hat eigene Tests. 

[Wohnhaus und Planunterlagen](../Wohnhaus/Lesen.md) · [Kernprüfung](../../src/aufmass/tests.rs) · [Editor und Korrekturprüfung](../../src/aufmass/dialog.rs) · [Dateiprüfung](../Wohnhaus/Pruefen.cjs)
