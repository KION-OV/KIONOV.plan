# CAD NG 0.9 · Leistung im Entwurf

AMD Ryzen 7 PRO 8840U w/ Radeon 780M Graphics   · 16 logische Prozessoren · Windows 10.0.26300.0 · x64

SHA-256 F2E090FBE80AACEC04F11ED5747E37C6747873C2166136E6B688FFE45078C590

Pro Ebene vier Außenwände und jeder zehnte weitere Eintrag ein Leuchtenpunkt, die übrigen Objekte sind Zeichnungslinien. Bei 50.000 Objekten verteilen sich fünf Geschosse auf dasselbe Projekt. Die aktive Ebene enthält dann 10.000 Objekte. Der IFC-Export enthält die Modellprodukte. Reine Hilfslinien bleiben im CAD.

Je Verfahren ein Warmlauf vor den Messungen. Die Navigation umfasst die CPU-Tessellierung ohne Display. Die Änderung umfasst auch die Rücknahme. Die letzte Spalte enthält den höchsten Arbeitsspeicher des gesamten Prozesses. Die lokalen Vorgänge werden unabhängig von einer physischen Eingabe gemessen.

| Objekte | aktiv | Vorgang | Läufe | Median ms | P95 ms | Spitze MiB |
| ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1000 | 1000 | Projekt dekodieren  | 20 | 2.13 | 2.641 | 21.3 |
| 1000 | 1000 | Fang und Treffertest  | 80 | 0.077 | 0.096 | 21.3 |
| 1000 | 1000 | Grundriss schwenken und tessellieren  | 30 | 1.005 | 1.378 | 21.3 |
| 1000 | 1000 | Linie verschieben und zurücknehmen  | 20 | 1.039 | 1.164 | 21.3 |
| 1000 | 1000 | IFC4 schreiben und intern prüfen  | 10 | 4.668 | 5.247 | 21.3 |
| 50000 | 10000 | Projekt dekodieren  | 20 | 105.89 | 120.747 | 70.3 |
| 50000 | 10000 | Fang und Treffertest  | 80 | 0.58 | 0.917 | 70.3 |
| 50000 | 10000 | Grundriss schwenken und tessellieren  | 30 | 7.26 | 11.445 | 70.3 |
| 50000 | 10000 | Linie verschieben und zurücknehmen  | 20 | 74.921 | 85.799 | 70.3 |
| 50000 | 10000 | IFC4 schreiben und intern prüfen  | 10 | 265.6 | 291.196 | 70.3 |
| 10000 | 10000 | Projekt dekodieren  | 20 | 17.425 | 20.297 | 35.2 |
| 10000 | 10000 | Fang und Treffertest  | 80 | 0.562 | 0.63 | 35.2 |
| 10000 | 10000 | Grundriss schwenken und tessellieren  | 30 | 6.671 | 8.628 | 35.2 |
| 10000 | 10000 | Linie verschieben und zurücknehmen  | 20 | 9.528 | 11.441 | 35.2 |
| 10000 | 10000 | IFC4 schreiben und intern prüfen  | 10 | 33.262 | 35.649 | 35.2 |
| 10000 | 10000 | Projekt dekodieren · parallel  | 20 | 20.002 | 27.881 | 36.4 |
| 10000 | 10000 | Fang und Treffertest · parallel  | 80 | 0.874 | 1.133 | 36.4 |
| 10000 | 10000 | Grundriss schwenken und tessellieren · parallel  | 30 | 8.167 | 8.907 | 36.4 |
| 10000 | 10000 | Linie verschieben und zurücknehmen · parallel  | 20 | 11.489 | 12.786 | 36.4 |
| 10000 | 10000 | IFC4 schreiben und intern prüfen · parallel  | 10 | 35.104 | 39.357 | 36.4 |

Der parallele Lauf startet 1,8 Sekunden nach einem separaten, lokalen CAD-Prozess für die Detaillierung von F-21. Die Messung bildet den gleichzeitigen Ressourcenbedarf zweier Prozesse ab. Der Modellprozess zählt nicht zur Speicherangabe des CAD-Messprozesses.

KI-Prozess beim Ende des CAD-Messlaufs noch aktiv = True. Exitcode 0. Dauer einschließlich Modellstart und Testkorrektur 107.97 Sekunden. Auftrag und Ergebnis (`../Architektur-KI.txt`, lokal)

Die Zielmarke für direkte Zeichenaktionen bei 10.000 Objekten liegt bei 100 ms. Laden und IFC sind getrennte Vorgänge. Der Versuch gilt nur für die angegebene Modellmischung auf diesem PC.
