# Gebäudeanalyse im Entwurf

Über **Gebäudeanalyse** in der Befehlssuche lässt sich der bestätigte Planstand prüfen. **Beispieldaten einsetzen** lädt synthetische Randbedingungen in den Entwurf. **Berechnen** erzeugt die Vorschau. Erst **Übernehmen** schreibt die Eingaben und den Bezug zum Rechenlauf ins Projekt. Eine spätere Änderung an Modell oder Eingaben blendet veraltete Ergebnisse aus.

Die Studie vergleicht Varianten. Sie ersetzt weder eine fachliche Prüfung noch einen formellen Nachweis. Alle Testwerte sind frei gewählt.

## Zonen und Hülle

Der Wandgraph liefert die Grenzen jeder Zone. Geteilte Wände sind nach ihren Nachbarzonen aufgeteilt. Die Liste führt die gemeinsame Grenze je Raumseite einmal. Die Orientierung bezieht sich auf die nach außen zeigende Normale. Bezugsrichtung im Grundriss ist oben, positive Winkel laufen im Uhrzeigersinn. Der JSON-Export gibt zusätzlich den Azimut relativ zur eingestellten Nordrichtung aus.

Die Bruttowandfläche folgt der Achslänge mal Höhe. Öffnungen werden je Abschnitt abgezogen. Das Volumen ergibt sich aus der lichten Fläche abzüglich der modellierten Treppenöffnung mal Geschosshöhe. Bei der Geschosshöhe gilt das lichte Maß. Ohne Geschossmodell müssen die Wandhöhen übereinstimmen. Raumindividuelle Höhenversätze, geneigte Dächer und freie Bauteile ändern diese prismatischen Zonen nicht.

Bei benachbarten Geschossen werden die lichten Raumkonturen verschnitten. Bereiche unter oder über Wandkernen anderer Geschosse bleiben als Wandanschluss separat. Ein freies Wandende, eine uneindeutige Innenfläche oder ein ungeklärter Raumeintrag blockiert die Hüllrechnung.

## Hülle und Nutzung

Für beide Fälle gelten dieselben Klimawerte und Nutzungszeiten. Die fiktive Außendämmung gilt für alle Außenwände und ändert kein Bauteildetail. Die Wärmeleitfähigkeit λ steht in W/(m·K). Der Widerstand R umfasst alle übrigen Schichten und die Wärmeübergänge in m²K/W.

- Wandwert U = 1 / (R + Dämmstärke in m / λ)
- Transmissionskoeffizient H = Summe von U × Fläche je Außenbauteil in W/K
- Verlust in kWh = H × Temperaturdifferenz × Stunden pro Tag × Tage / 1 000

Alle Zonen verwenden dieselbe Innentemperatur. Das Außenmittel gilt vereinfacht auch für Boden und Dach. Lüftung, Gewinne, Wärmebrücken, Speicher und Anlagen bleiben offen.

Der synthetische Zweiraumtest hat außen 6 × 4 m auf Achsen, eine mittige Trennwand, 20 cm Wandstärke und 3 m Höhe. Nach einem Fenster von 1 m² bleiben 59 m² opake Außenwand. Boden und Dach messen je 21,28 m². Bei λ gleich 0,04 und R gleich 0,60 unterscheiden sich die Wandwerte für 80 und 160 mm Dämmung um 1/2,60 − 1/4,60 W/(m²K). Die Gegenrechnung steht in [tests.rs](tests.rs).

## Sonnenlicht

Breite, Länge, Datum, Ortszeit, UTC-Versatz und Nordrichtung bestimmen den Sonnenstand. Die Näherung nutzt Deklination und Zeitgleichung. Die Verschattung wird je Fensterfeld an neun Punkten geprüft. Die Basis enthält opake Gebäudekörper und freie Modellkörper. Die zweite Variante berücksichtigt zusätzlich die eingeblendete Gelände- und Freiformreferenz.

Die ausgewiesene Fläche beschreibt direkt besonnte Öffnungsanteile am gewählten Zeitpunkt. Laibungen, Rahmen, Lichtdurchlass, Diffuslicht und Reflexionen sind unberücksichtigt. Die Stabschattengrafik zeigt die Richtung. Der Zahlenwert gibt die Länge auf einer horizontalen Ebene an. Bei 45° Sonnenhöhe ist sie gleich der Stabhöhe.

## Luft und Wasser

Die Berechnung verwendet bestätigte Baumstrukturen und vorgegebene Entnahmen. Das Netz liefert Längen, Querschnitte, Lasten und Faktoren. Die Geschwindigkeiten beruhen auf dem Bemessungsvolumenstrom pro Teilstrecke. Luftkanäle gelten als Rechteck, Leitungen als Kreis mit der ersten Maßangabe als Innendurchmesser. Variante B skaliert jede lineare Querschnittsabmessung. Alle Eingaben bleiben im Projekt nachvollziehbar.

Der Druckverlust je Strecke folgt Darcy-Weisbach mit einem einheitlichen Einzelverlustbeiwert und hydraulischem Durchmesser. Unter Re 2 300 gilt 64/Re. Ab Re 4 000 wird die Colebrook-Gleichung iteriert. Dazwischen und bei ausbleibender Konvergenz bleibt das Ergebnis offen. Die Wegsumme reicht von der Zentrale bis zum jeweiligen Abschnitt. Geräte, geodätische Höhe und Druckabgleich sind ausgenommen.

Die synthetische Gegenprobe für 5 l/h durch ein 10 m langes Rohr von 20 mm Innendurchmesser nutzt Hagen-Poiseuille. Die absolute Rechentoleranz im Test beträgt 0,0000001 Pa. Eine unabhängige Gegenrechnung der realen Anlagen durch Fachplaner steht aus.

## Änderungen und Prüffolge

Das Projekt hält die letzten zwei Rechenstände mit Geometrie, Quellen, Eingaben und Prüfsummen fest. In **Änderungen** stehen vor der Neuberechnung die Unterschiede zum letzten Lauf und danach die Unterschiede der beiden Läufe. Geometriewerte werden je Objekt gegenübergestellt. Bei Standort, Netzen, Detailständen und freien Körpern zeigt die Liste geänderte Prüfsummen. Eine geänderte Prüfsumme allein belegt keine bestimmte Mengenänderung.

Die Prüfliste bleibt ohne Modellserver verfügbar. **Lokal priorisieren** übergibt dem lokalen Modell höchstens 24 belegte Sachverhalte mit Feldbezeichnungen und vorgegebenen Prüfschritten. Das Modell erhält je Änderung eine feste Kennung. Es wählt die Dringlichkeit von 1 bis 3 und den ersten von zwei Prüfschritten. Bei gleicher Dringlichkeit bleibt die Reihenfolge des Modellvergleichs erhalten. Doppelte Kennungen führen zur Ablehnung der gesamten Antwort. Unbekannte IDs, unvollständige Listen, zusätzliche Messwerte oder Freigaben werden verworfen. Die Ausgabe bleibt fachlich ungeprüft.

Für die Fensterprobe zuerst die Analyse mit dem Beispiel übernehmen. Im Grundriss die Rohöffnung eines Außenfensters verbreitern. Die alte Rechnung muss als veraltet erscheinen. Im Reiter **Änderungen** Breite, Fläche und Endpunkte mit dem geänderten Fenster vergleichen. Danach berechnen, prüfen und übernehmen. Beim JSON-Export ohne aktuellen Lauf bleibt das Ergebnisfeld leer.
