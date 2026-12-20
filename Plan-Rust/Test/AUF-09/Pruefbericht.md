# Punktwolken und Einpassung · AUF-09

Der erste vollständige Windows-Lauf (`0.9.7/Probe.json`, lokal) und die externe Gegenrechnung (`0.9.7/Gegenprobe.json`, lokal) verwenden ausschließlich reproduzierbare synthetische Eingaben (`0.9.7/Originale/`, lokal). Der Einstieg ist unter [Laserscans](Laserscans.md) beschrieben.

## Messaufbau

Das [Beispiel](../../Aufmasskern/src/wolke/example.rs) enthält einen Raum von 6 × 4 m mit 3 m Höhe, Laibung, Öffnungen und überlappenden Teilansichten. A enthält 31.416, B 28.378 Punkte. Die zweite Station ist um rund 36,87° gedreht. Die Verschiebung B nach A beträgt 2,40 / −1,80 / 0,65 m. Die zweite Aufnahme enthält zusätzlich deterministische Störungen und 330 Fremdpunkte. Die fünf Passmarken sind in der Gegenprobe gegenüber der Sollposition um +3 mm in X und −2 mm in Z versetzt. Die drei Kontrollen sind davon getrennt.

Die [Dateileser](../../Aufmasskern/src/wolke.rs) verwenden die Formatbibliotheken [las](https://docs.rs/las/0.11.2/las/) mit LAZ und [e57](https://docs.rs/e57/0.11.15/e57/), eigene PLY- und XYZ-Leser und einen gemeinsamen Datenstrom. Der [eigene Rust-Kern](../../Aufmasskern/src/passung.rs) schätzt eine starre 3D-Abbildung über zentrierte, gewichtete Kovarianz und Singulärwertzerlegung. Das Vorzeichen wird so gewählt, dass die Drehung orientierungserhaltend ist. Methodische Referenz ist die [Herleitung von Lawrence, Bernal und Witzgall](https://nvlpubs.nist.gov/nistpubs/jres/124/jres.124.028.pdf).

Für die optionale Verfeinerung sucht ein [räumlicher Index](../../Aufmasskern/src/passung/abgleich.rs) korrespondierende Punkte in höchstens 100 mm Abstand. Pro Zielpunkt zählt das nächste Paar einmal. Für die Schätzung werden bei mindestens 20 Paaren die 80 Prozent kleinsten Abstände verwendet. Große Abstände erhalten ein geringeres Gewicht. Die Kontrollpunkte werden in keiner Iteration als Beobachtungen eingeführt. Sie beeinflussen auch den Abbruch nicht. Der [ICP-Ablauf von Open3D](https://www.open3d.org/docs/latest/tutorial/pipelines/icp_registration.html) dient als Vergleich zum Grundprinzip. Die Anwendung verwendet eine eigene Berechnung.

## Befunde

| Prüfung | Ergebnis |
| --- | --- |
| Alle fünf Formate separat gelesen und mit einem zweiten Leser geprüft | Maximale Abweichung zum XYZ-Referenzsatz kleiner als 10⁻¹² m |
| Gemeinsame LAZ- und E57-Einpassung (`0.9.7/Stationen.json`, lokal) | Fünf Verfeinerungen. RMS der verwendeten Paare von 3,589 auf 1,388 mm gesunken |
| Gesonderte Kontrollen (`0.9.7/Abweichungen.csv`, lokal) | K1 0,250 mm, K2 0,250 mm, K3 0,248 mm |
| Bewusst verfälschte K2-Kontrolle (`0.9.7/Nachmessung.csv`, lokal) | 27,095 mm. Nur K2 fällt aus der 20-mm-Grenze. Identische Iterationsfolge und Endlage |
| Projektsicherung | 116 Zeichnungsobjekte unverändert, Revision 2 in Aufmass.kplan (`0.9.7/Aufmass.kplan`, lokal), beide Originale separat mit SHA-256 bestätigt. Rücknahme, Wiederholung, Wiederöffnung und Neuberechnung stimmen überein. |
| Bedienung unter Windows | Vier Zeigerabläufe mit 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640 logischen Punkten. Einpassung (`../Fenster/0.9.7/1280/Einpassung.png`, lokal), Punktliste (`../Fenster/0.9.7/720/Passpunkte.png`, lokal) und Übernahme (`../Fenster/0.9.7/720/Scanstand.png`, lokal) |

[Pruefen.py](Pruefen.py) liest E57 mit pye57, LAS und LAZ mit laspy und lazrs sowie PLY unmittelbar aus den Bytes. NumPy und SciPy bestimmen die Lage einschließlich jeder Korrespondenzsuche und Iteration unabhängig. Der Prüfer liest die SQLite-Datei separat, überprüft die Originale und die unveränderten Kontrollen. Die Bibliotheken sind nur Prüfmittel. Vom Ordner Plan-Rust aus die lokale App mit `--scan-test` starten und anschließend `python Test/AUF-09/Pruefen.py 0.9.7` mit dem tatsächlich erzeugten Ordner ausführen. Weitere Läufe erhalten eine laufende Nummer.

Die [Rust-Tests](../../Aufmasskern/src/passung/tests.rs) behandeln zusätzlich Spiegelung, unzulässigen Maßstab, doppelte Kontrollpunkte, Kollinearität, große Rechtswerte und Abbruch. [Formatprüfungen](../../Aufmasskern/src/wolke/tests.rs) und [Projekttests](../../src/laserscan/tests.rs) decken fehlende Datensätze, verdrehte Stationen, geänderte Ursprünge und ausgetauschte Belege ab.

Die Ergebnisse belegen keine Genauigkeit auf einer Baustelle. Die 20-mm-Prüfung in diesem Dialog bezieht sich nur auf die angegebenen Punkte. Ein symmetrischer Raum mit durchgehend falsch beschrifteten, aber zueinander passenden Marken kann ohne zusätzliche Messungen unentdeckt bleiben. Die räumliche Verteilung und Herkunft müssen fachlich geprüft werden. Der Workflow ist paarweise und benötigt eine vorgegebene Punktzuordnung. Eine gemeinsame Optimierung vieler frei stehender Scanpositionen und die Abnahme echter Geräte stehen aus.
