# REN-04 · Ein Fassadenfeld gestalten

Im [Renderstudio](../../../README.md) unter **Licht und Material → Fläche wählen** die Außenwand am Anbau wählen. Den Ausschnitt im Bild aufziehen oder über **Maße setzen** eingrenzen. Dasselbe Material einmal von Hand und einmal über den geprüften Agentenvorschlag übernehmen. Mit **Kontur aus** das Ergebnis ohne Auswahlhilfe prüfen. **Wie das Haus** setzt die Abweichung zurück.

[Ausgangsbild](0.9.9-Feld-Cycles-01/Renderbild-001/Ansicht.png) · [Gestaltetes Feld](0.9.9-Feld-Cycles-01/Renderbild-002/Ansicht.png) · [Bildrezept](0.9.9-Feld-Cycles-01/Renderbild-002/Ansicht.kbild)

## Prüfstand am synthetischen Wohnhaus

| Test | Ergebnis |
|---|---|
| [Vorderseite](0.9.9-Feld-04/Bildkontrolle.json) und [Seite](0.9.9-Feld-Seite-01/Bildkontrolle.json) | Der Ausschnitt auf der Vorderseite umfasst 21.191 Zielpixel. Der Vergleich erfasst auch Unterschiede an geglätteten Kanten und bei der Umgebungsverschattung. |
| [Manuell und lokaler Agent](0.9.9-Feld-KI-01/Bildkontrolle.json) | Gleicher bestätigter Materialauftrag. In der Vergleichsansicht bei 1280 × 800 weicht kein Pixel ab. |
| [Blender und Cycles](0.9.9-Feld-Cycles-01/Blenderkontrolle.json) | Nach dem erneuten Öffnen 37.686 Eckpunkte geprüft. Die maximale Projektionsabweichung bleibt unter 0,001 Pixel. |

Im Stand Feld-9 wurden 13 Ansichten bei jeweils 1280 × 720, 720 × 640 und 1440 × 900 geprüft. Die abschließende Sichtprüfung der verfeinerten Kontur im nachfolgenden Stand bleibt offen.

Die Auswahl unterstützt rechteckige Ausschnitte auf ebenen, senkrechten Wandflächen. Die KI schlägt Materialparameter vor. Die Geometrie und die Perspektive stammen aus dem Modell. Die Bildkontrolle gilt für die verlinkten Fälle. Freie gekrümmte Flächen und eine generative Neuberechnung der Architektur sind damit nicht geprüft.
