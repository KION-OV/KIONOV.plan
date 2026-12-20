# Vermessung einrichten und kontrollieren

**KIONOV.plan → Wohnhaus mit Anbau → Grundstück → Vermessung**

Für Lageplan, Geländedaten, Scanbezug und IFC brauchen Planung und Vermessung ein gemeinsames Koordinatensystem. Die Bauteile behalten ihre lokalen Zahlen. Die Umrechnung erfolgt mit einem eigenen, rücknehmbaren Projektbezug. Grundstück und Gebäude müssen im selben lokalen Arbeitssystem vorliegen.

## Beispieldurchlauf

1. **Beispiel** stellt drei synthetische Passpunkte und zwei Kontrollpunkte bereit. P1 liegt lokal bei X 5 m, Y 3 m und Z 1 m. Im Beispielgitter sind das E 670000 m, N 5160000 m und H 262 m. Das Beispielgitter ist frei erfunden.
2. Unter **Punktliste → Bezug berechnen** die Transformation bestimmen. Nur die drei Zeilen mit der Rolle Pass liefern die Parameter. Die Richtung der lokalen X-Achse beträgt etwa 36,869898° ab Gitterost gegen den Uhrzeigersinn. Der horizontale Faktor ist 1. Der lokale Nullpunkt liegt auf E 669994,2 m, N 5159999,4 m und H 261,0 m.
3. **Abweichungen** vergleicht berechnet abzüglich beobachtet. K1 weicht um −3 mm in Ost, −4 mm in Nord und −2 mm in Höhe ab. Die daraus berechnete Lageabweichung beträgt 5 mm. K2 ist exakt. Das Beispiel trifft keine Aussage darüber, welche Toleranz für einen konkreten Bauauftrag gilt.
4. **Umrechnen** erlaubt eine manuelle Probe in beide Richtungen. **Bericht sichern …** schreibt die Einstellungen, Ausgangspunkte und Abweichungen in einen eigenen lokalen Ordner. Der Bericht bildet die angezeigte Fassung ab. Die Zeichnung wird erst nach **Bezug prüfen → Bezug übernehmen** geändert.
5. Mit **Strg+Z** den bisherigen Stand zurückholen. **Bezug entfernen** hat eine eigene Vorschau. Die Quelldatei bleibt dabei erhalten.

## Eigener Bezug

Die Planachse X zeigt nach rechts. Y zeigt auf dem Bildschirm nach unten. Z verläuft nach oben. Am besten stammen Koordinaten, Höhenbezug, Nordabweichung und Maßstabsfaktor aus derselben freigegebenen Vermessung. Alle Werte werden in Metern eingegeben. Die eingetragene Systembezeichnung muss den verwendeten metrischen Bezug eindeutig benennen. Eine EPSG-Kennung ist eine Angabe der Planerin. CAD NG prüft kein vollständiges EPSG-Verzeichnis und wandelt keine geografischen Koordinaten um.

- **Von Hand** den lokalen und den gemessenen Punkt, Drehwinkel und horizontalen Faktor eintragen. Das lokale Bezugsniveau ist von der Höhe des vermessenen Punkts zu unterscheiden.
- **Aus Messpunkten** eine UTF-8-Liste (`0.9.7/Pass-und-Kontrollpunkte.csv`, lokal) einlesen oder unter Punktliste einfügen. Jede Zeile enthält den eindeutigen Namen, Pass oder Kontrolle sowie X, Y, Z, Ost, Nord und Höhe in Metern. Dezimalpunkt und Komma sind zulässig. Keine Tausendertrennzeichen. Mit mindestens zwei getrennten Passpunkten kann gerechnet werden. Zusätzliche gut verteilte, unabhängige Kontrollpunkte sind für die fachliche Beurteilung notwendig.
- **Nordrichtung** trennt Projektnord, Gitternord und geografischen Norden. Bei bekannter Richtung den Winkel vom Gitternord im Uhrzeigersinn zum geografischen Norden angeben. Unbekannt bleibt leer. Die Anzeige verwendet den Buchstaben N ausschließlich bei bekannter Abweichung.
- **Höhe** folgt einer vertikalen Translation. Der horizontale Faktor wirkt nur auf X und Y. Eine geneigte Ausgleichsebene, ein räumlicher Datumswechsel oder die Berechnung einer Geoidkorrektur sind nicht enthalten.
- **Änderung** von Passpunkten erfordert bei einem berechneten Bezug eine neue Anpassung oder eine bewusst manuelle Vorgabe. Die Originalfotos, Vermessungsnotizen und übrigen Quellen bleiben eigenständige Belege.

## Übergabe

IFC4 enthält rechtshändige lokale Koordinaten. CAD spiegelt die nach unten gerichtete Zeichenachse Y dafür genau einmal. Bei Faktor 1 enthält die Ausgabe den projektbezogenen Kartenbezug, die Lage des lokalen Nullpunkts und die Richtung der X-Achse. Ein angegebener geografischer Norden dient der Orientierung. Die Empfänger dürfen diese Information nicht als zweite Drehung addieren.

Bei einem gesonderten XY-Faktor bleibt IFC4 lokal und erhält den Hinweis `LOCAL_ONLY_XY_SCALE` und die Umrechnungsdaten in den KIONOV-Projekteigenschaften. Ein gleichförmiger Maßstab würde auch Z verändern. Dazu kommen im Planpaket `Vermessung.json`, `Pass-und-Kontrollpunkte.csv` und `Abweichungen.csv`. Wenn ein Partner eine maschinelle, horizontal skalierte Koordinatenoperation braucht, ist vor der Übergabe ein geeigneter Austauschweg zu vereinbaren.

Die getrennte Behandlung folgt der Dokumentation von buildingSMART für [IfcMapConversion](https://ifc43-docs.standards.buildingsmart.org/IFC/RELEASE/IFC4x3/HTML/lexical/IfcMapConversion.htm), [IfcProjectedCRS](https://ifc43-docs.standards.buildingsmart.org/IFC/RELEASE/IFC4x3/HTML/lexical/IfcProjectedCRS.htm) und [TrueNorth im Darstellungskontext](https://ifc43-docs.standards.buildingsmart.org/IFC/RELEASE/IFC4x3/HTML/lexical/IfcGeometricRepresentationContext.htm). Der lokale Ausgabepfad erzeugt IFC4. Eine vollständige IFC4.3-Ausgabe, eine Prüfung in fremden Autorensystemen und die Abnahme örtlicher Bezugssysteme sind offen.
