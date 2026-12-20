# Wandaufbauten im bestehenden Typdialog

Eine Planerin soll im mehrgeschossigen Wohnhaus einen Außenwandaufbau über mehrere Geschosse ändern können. Das Fenster im Anbau hat eine eigene Einbausituation. Eine Wand im Bestand soll ihre Konstruktion behalten, auch wenn ihre Dicke gerade dem neuen Typ entspricht.

Ausgangspunkt sind die bestehenden **Bauteiltypen** und das Wanddetail. Der [KIONOV-App-Standard](../../../KIONOV-Design/Standard.md) bleibt maßgeblich. Eine gemeinsame Bearbeitungsfläche zeigt links den Typ und rechts die Wände. Im schmalen Fenster wechseln Eingabe und Liste innerhalb desselben Dialogs. Ein gezeichneter Schichtstreifen läuft von außen nach innen. Dicke, Baustoffschlüssel und Namen stehen daneben. Die Typdicke ergibt sich aus der Summe der bearbeiteten Lagen. Die Achse bleibt fest. Bei einer Wand mit eigenem Aufbau hat die Abweichung einen sichtbaren Status. Der Typ kann wieder ausdrücklich zugewiesen werden.

Vor der Übernahme sind betroffene Geschosse, geänderte Wandaufbauten, geschützte Ausnahmen und die Mengenänderung erkennbar. Eigene Fensterlagen und Montagefugen müssen gültig bleiben. Ein Widerspruch verhindert die ganze Änderung. Einzelne Details lassen sich mit der bestehenden direkten Bearbeitung ändern. Eine so entstandene Abweichung bleibt bis zur ausdrücklichen Rückbindung geschützt.

Mauerwerk, Stahlbeton, Massivholz, Stahlständer und eine Mischkonstruktion brauchen unterscheidbare Materialschlüssel. Bei nicht homogenen Konstruktionen ist die Schichtmenge das begrenzende Systemvolumen. Eine Materialmasse setzt die Auflösung in einzelne Querschnitte voraus. Solche Werte werden hier nicht geschätzt.

Der Test führt von der Auswahl über zwei Änderungen und eine lokale Korrektur bis zum Speichern, Öffnen und Rückgängigmachen. Er vergleicht dieselben Wandkennungen in Schnitt, Aufmaß, Schichtliste und IFC. Maßgeblich sind echte Mausklicks bei breitem und schmalem Fenster. Die erste Erweiterung nutzt den bestehenden vierschichtigen Wandaufbau. Frei verschachtelte Profile und statische Bemessung haben eigene Prüfungen.
