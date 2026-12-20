# Aufmaß von der Bildreihe bis zum Keller

**AUF-10 · Interner Windows-Versuch · synthetische Testdaten**

[Tiefenkarte bedienen](Tiefenkarte.md) · [Rundgang prüfen](Uebergaenge.md) · [Genauigkeit der unabhängigen Strecken](../AUF-08/Pruefbericht.md)

## Was aus den Bildern rekonstruiert wurde

Die Anwendung hat die sechs verwertbaren Kamerastandorte aus der Fotoreihe und beiden Videocontainern erneut eingelesen. Anschließend wurden die Bildspuren verfeinert, die Kamerabahn ausgeglichen und zu einem der sechs Standorte flächenhafte Tiefen gesucht. Die Kamera blickt auf eine Fassade mit Eingang, Balkon und Geländer. Gezählt sind die **Messorte im Arbeitsbild**, einschließlich ungeeigneter Stellen. Die Treffer decken einen kleinen Teil der Ansicht ab. Eine zusammenhängende Gebäudehülle ist damit nicht erreicht.

Die Rohdaten (`0.9.7/Pruefung.json`, lokal) und die Gegenrechnung (`0.9.7/Gegenrechnung.json`, lokal) verwenden das Raster mit 4 Pixeln Abstand. P95 ist hier das linear interpolierte 95. Perzentil des absoluten relativen Tiefenfehlers über alle behaltenen Messorte. Die Werte sind auf den separat bekannten Abstand der ersten beiden Kameras normiert. Diese Normierung dient dem Versuch. Die App hat bei der Tiefensuche keine Pass- oder Kontrollmaße gesehen.

| Quelle und Auswahl | Punkte von 27.000 | P95 in Prozent | Über 5 Prozent Fehler |
|---|---:|---:|---:|
| Fotos, alle Treffer | 3.409 | 1,232 | 148 |
| Fotos, Gegenprobe | 2.331 | 0,699 | 41 |
| Fotos, Flächeninneres | 484 | 0,553 | 0 |
| MP4, alle Treffer | 3.369 | 1,378 | 153 |
| MP4, Gegenprobe | 2.325 | 0,723 | 52 |
| MP4, Flächeninneres | 465 | 0,543 | 0 |
| MOV, alle Treffer | 3.369 | 1,378 | 153 |
| MOV, Gegenprobe | 2.325 | 0,723 | 52 |
| MOV, Flächeninneres | 465 | 0,543 | 0 |

Die beiden Videocontainer enthalten dieselbe Szene und dieselben Einzelbilder. Sie belegen zwei Eingangswege. Die Zahlen sind keine unabhängigen Gebäudestichproben. Bei rund 8,6 m Abstand entsprechen bereits 0,55 Prozent einem Tiefenfehler von rund 47 mm. Ein kleiner relativer Fehler bedeutet deshalb noch keine Freigabe für Bestandsplanung, Anschluss oder Fertigung.

## Fehlversuche und Grenzen

Die frühe Fassung übernahm oft das Texturmuster einer benachbarten Fläche anstelle der Tiefe im Bildzentrum. Bei 8.215 Treffern lag der P95 über alle Fotopunkte bei rund 22,7 Prozent. Die zusätzliche Prüfung der unmittelbaren Umgebung verringerte Trefferzahl und Fehler. Ein zweites Kamerabild kann einen falschen Treffer wiederholen, etwa wenn beide Sichtstrahlen an einer Tür dieselbe davorliegende Kante erkennen.

Für Punkte im Inneren ist deshalb eine geometrische Stützung rund um das Zentrum erforderlich. Im feineren Entwicklungsversuch mit 2 Pixeln Abstand reichte die erste Nachbarschaft nicht aus. Die Auswertung allein dieses Rings ließ 13 grobe Fotofehler unter 2.839 Punkten zu. Der Prüfbereich reicht inzwischen mindestens vier Pixel weit. In einer gesonderten Auswertung der feineren Raster blieben 1.134 Fotopunkte und 1.090 Videopunkte. Ein Videopunkt wich noch um rund 9,44 Prozent ab. Der Arbeitsstand beschränkt sich auf texturierte Flächen. Glanz, Bewegungen, sehr dünne Bauteile, andere Optiken und vor allem Innenräume erfordern neue Versuche.

## Rechenweg und Gegenprüfung

1. Der Rust-Kern bestimmt den Tiefenbereich aus den rekonstruierten Bildspuren. Er sucht im Kehrwert der Tiefe und vergleicht die lokalen Helligkeitsmuster in bis zu fünf Stützansichten. Die Verzeichnung der Optik und die relative Kameralage fließen in die Rückprojektion ein. Mehrdeutige Maxima, isolierte Treffer, mögliche Verdeckungen und zu geringe Parallaxe führen zu Lücken.
2. Die Gegenprobe berechnet zwei weitere Karten aus verschiedenen Positionen. Mindestens zwei Messorte in der Umgebung einer Rückprojektion müssen in derselben Karte innerhalb von einem Prozent optischer Tiefe liegen. Beide Karten verwenden dieselbe Kamerabahn. Der Test belegt Konsistenz und lässt gemeinsame systematische Fehler offen.
3. Der strengere Filter verwirft Orte an Farbwechseln und ohne räumliche Unterstützung auf allen Seiten. Nur diese Teilmenge kann in der PLY landen. Die ersten Passmaße kommen erst bei der metrischen Ausgabe hinzu. Weder Tiefenkarte noch Punkte ersetzen unabhängige Streckenkontrollen.
4. Der Neustart prüft die Prüfsummen von Originalen und Arbeitsbildern sowie die Rechenparameter. Ein verändertes Bild, eine ungültige Rastergröße oder eine abweichende Nachrechnung wird abgewiesen. Im Test lief die Nachrechnung nach dem Wiederöffnen für alle drei Quellen bytegleich, einschließlich Bericht und Farbwerten. Ohne Passmaß entstand keine metrische PLY.
5. [Pruefen.py](Pruefen.py) liest die Projektdatei unabhängig über SQLite, decodiert das verwendete Foto und die Videos, berechnet Bildstrahlen, Sichtbarkeit, Rückprojektionen und die Auswahl der Innenpunkte nach und vergleicht die Tiefen mit den separat erzeugten Tiefenpuffern. Zusätzlich prüft es die Rastermaske des PNG, Nummern, CSV und die Koordinaten und Farben der PLY. Oberflächen ohne Nachweis werden nicht aufgefüllt.

Die UI-Probe arbeitet per Maus vom Aufmaß bis zur Übernahme, einschließlich Zurückstellen und Rücknahme. Die synthetische Fassade dient auch der Weiterentwicklung. Für einen unabhängigen Nachweis mit einem realen Gebäude müssen zuvor freigegebene neue Aufnahme- und Kontrollserien verwendet werden.

## Vom Eingang zum Keller

Die synthetische Punktliste (`Punktliste.csv`, lokal) enthält 37 lokale Beobachtungen für die Projektachsen, die Fassade, das Treppenhaus und den Keller. Für die Fassade sind Kameraeinheiten vorgegeben. Die beiden inneren Bereiche sind metrisch. Je Übergang dienen vier Punkte der Einpassung und zwei andere allein der Kontrolle. Die Kameralage der Fassade, die beiden inneren Drehungen und der Maßstab sind dem Testgenerator bekannt. Die Anwendung erhält nur Beobachtungen und die Zuordnung der Marken.

| Versuch | Ergebnis |
|---|---|
| Rundgang (`Rundgang-0.9.7/Rundgang.kplan`, lokal) | Vier von vier Bereichen verbunden. Maßstab Fassade 0,36 m pro Einheit. Kellerursprung bei 4,10 / 4,20 / −1,70 m. |
| Kontrolle (`Rundgang-0.9.7/Vollstaendig/Abweichungen.csv`, lokal) | Sechs von sechs unabhängigen Vergleichen innerhalb 20 mm. Der größte Abstand beträgt rund 9,85 mm. |
| Punkt um 200 mm versetzt (`Rundgang-0.9.7/Warnung/Abweichungen.csv`, lokal) | Fünf von sechs im Ziel. Identische Lagewerte für alle Stationen. PLY gesperrt. |
| Zwei Eingangspunkte fehlen (`Rundgang-0.9.7/Luecke/Beobachtungen.csv`, lokal) | Treppenhaus und Keller ohne Projektkoordinaten. Dieser Stand ließ sich sichern, wiederöffnen und gemeinsam zurücknehmen. |
| Bildserie (`Rundgang-0.9.7/Bild/Punktherkunft.csv`, lokal) | Separater Test der Nummern und Einheiten. 202 Bildspuren und 484 dichte Punkte zurück bis zum Originalfarbwert überprüft. |
| Laserscan (`Rundgang-0.9.7/Scan/Punktherkunft.csv`, lokal) | Weitere getrennte Zuordnung mit 31.416 LAZ-Zeilen. Die Originalzeile jeder ausgegebenen Einzelmessung stimmt mit der unabhängig decodierten LAZ-Datei überein. |

Für den Bild- und den Scanversuch sind die Sollpunkte jeweils mit einer bekannten Drehung und Verschiebung aus der Testquelle erzeugt. Diese beiden Fälle belegen die Bindung an die richtige Quelle und die Umrechnung, keine unabhängige Messgenauigkeit. Sie stellen keine gemeinsame Aufnahme desselben realen Bauwerks dar. Alle Räume, Bilder, Kontrollwerte und Punktwolken sind synthetisch.

Die Einpassung startet im lokalen Projektbezug. Sie benötigt je Übergang drei oder mehr nicht kollineare Marken. Die Lösung erfolgt starr in Metern, bei ausdrücklich relativen Bildfolgen mit einem isotropen Maßstab. Kürzere Anschlussketten erhalten Vorrang. Bei gleich kurzen Wegen zählen der größte Passfehler und anschließend die Anzahl der Passpunkte. Überschüssige Verbindungen werden zur Prüfung mitgerechnet. Eine freie Netzausgleichung mit Kovarianzen ist offen. Eine ungeeignete oder veränderte Quelle blockiert die Verknüpfung. Über fehlende Bereiche wird kein künstlicher Versatz gelegt.

[Rundgang.py](Rundgang.py) berechnet die Einpassungen unabhängig mit NumPy, prüft die Projektdatei, die Rollen und Koordinaten der Marken, die ausgegebenen PLY-Dateien und die gesondert geladenen Medien. Die Ergebnisse (`Rundgang-0.9.7/Gegenrechnung.json`, lokal) nennen auch die gesperrten Ausgaben.

## Nachprüfung mit der optimierten EXE

Der Windows-Build mit SHA-256 `4B4B7EEC3F255423C89B1C09B97AE878C8D8AC224602C0BDF380D48F8D8E4619` hat die Tests erneut aus dem lokalen Projekteinstieg ausgeführt. Die Auswertung der Bilder und Videocontainer (`0.9.7-01/Gegenrechnung.json`, lokal) ergab dieselben Anzahlen, Perzentile und Ausreißer wie oben. Die zweite Kontrolle aller fünf Rundgangsfälle (`Rundgang-0.9.7-01/Gegenrechnung.json`, lokal) bestätigt den vollständigen und den unterbrochenen Bezug, die Warnung beim um 200 mm versetzten Kontrollpunkt und die Nummern der Bild- und Scanpunkte. Der Rundgang (`Rundgang-0.9.7-01/Rundgang.kplan`, lokal) lässt sich in einer Kopie selbst öffnen.

## Wiederholen

1. Im Projekt die CAD-Anwendung mit `--tiefenkarte-test` starten. Dies erzeugt einen neuen nummerierten Stand unter `Test/AUF-10`. Danach `python Test/AUF-10/Pruefen.py` aus dem Projektordner im lokalen Prüfumfeld ausführen.
2. Mit `--rundgang-test` die Übergänge und die Einleseproben erzeugen. Die Zusatzfälle verwenden die festgehaltenen lokalen Testprojekte `Test/AUF-10/0.9.7/Tiefen.kplan` und `Test/AUF-09/0.9.7-01/Aufmass.kplan` mit ihren zugehörigen Datenordnern. `python Test/AUF-10/Rundgang.py` prüft den letzten vollständig erzeugten Rundgang.
3. Für beide Python-Prüfungen kann der Ordnername als erstes Argument angegeben werden. Die lokale Prüfumgebung verwendet NumPy, OpenCV, laspy mit LAZ-Unterstützung und FFmpeg. Im entpackten Benutzerpaket sind die Handübungen enthalten. Die Entwicklungsprüfungen benötigen den Quellbaum.
