# Gemeinsame Kamerakorrektur und Feldbuch

**AUF-08 · Windows · CAD NG 0.9.7 · synthetische Eingänge**

Die [Anleitung](Ausgleich.md) beginnt in **Aufmaß → Bildfolge**. Geprüft sind die gemeinsame geometrische Optimierung, die getrennte Skalierung und der Rückweg zu den Messungen. **Das Bestandsmodell erreicht das 20-mm-Ziel noch nicht.** Der Videolauf erfüllt im besten hier gemessenen Stand 46 von 60 Kontrollen. Erforderlich sind mindestens 57. Für Anschlussdetails und Fertigung lässt sich daraus keine Aussage ableiten.

Im optimierten Stand für Wandtypen wurden beide Rechenwege erneut geprüft. Die Dateien unter direktem Ausgleich (`0.9.7-08/Pruefung.json`, lokal) und verfeinerten Bildspuren (`0.9.7-09/Pruefung.json`, lokal) zeigen dieselben Trefferzahlen wie beim ersten Lauf.

## Ergebnisse

Je Durchlauf stammen vier Passmaße und 60 andere Kontrollen aus dem bekannten Modell der [synthetischen Fassade](../AUF-06/Pruefbilder.cjs). Alle Endpunkte der 64 Strecken einer Serie sind voneinander verschieden. Die [Auswahl](Sollstrecken.py) nutzt eine festgelegte Reihenfolge und die bekannten Tiefen am ersten Bildort. Die Stichprobe enthält nur Punkte mit mindestens drei Ansichten. Die Videovarianten liefern identische Einzelbilder. MP4 und MOV prüfen zwei Eingangspfade, dieselbe Szene zählt einmal. Auch die Fotos stammen aus dieser Szene.

| Eingang und Schritt | Bildfehler RMS in px | P95 Tiefe in % | Kontrollen bis 20 mm | P95 Kontrolle in mm |
|---|---:|---:|---:|---:|
| Foto, Eingang | 0,2774 | 2,631 | 21/60 | 110,41 |
| Foto, direkter Ausgleich | 0,2702 | 2,120 | 18/60 | 112,52 |
| Foto, verfeinerte Spuren | 0,2174 | 2,303 | **34/60** | **56,15** |
| Foto, Spuren und Ausgleich | 0,2060 | 1,781 | 29/60 | 60,32 |
| MP4 und MOV, Eingang | 0,2699 | 1,993 | 31/60 | 103,92 |
| MP4 und MOV, direkter Ausgleich | 0,2621 | 1,971 | 32/60 | 111,72 |
| MP4 und MOV, verfeinerte Spuren | 0,2127 | 1,862 | **46/60** | **33,00** |
| MP4 und MOV, Spuren und Ausgleich | 0,2005 | 1,858 | 46/60 | 35,43 |

Die Tabellenwerte stammen aus der direkten Probe (`0.9.7-06/Gegenprobe.json`, lokal) und der Probe mit Bildspuren (`0.9.7-07/Gegenprobe.json`, lokal). Für absolute Maßabweichungen zählt wie in der Oberfläche der 57. von 60 sortierten Werten im Feld `strecken.*.p95_rang_mm`. Zur numerischen Diagnose stehen im Bericht zusätzlich linear interpolierte Quantile. Der relative Tiefenvergleich verwendet alle Beobachtungen mit stabiler Tiefenkarte im 3×3-Umfeld und ein interpoliertes Quantil. Der Anteil im Ziel bezieht sich auf alle 60 Kontrollstrecken. Eine Sichtwarnung bei den Fotos bleibt im Nenner enthalten. Die kleine direkt ladbare Bedienprobe im Fenster zeigt absichtlich nur zwei Kontrollen.

**Folge für die Arbeit im Projekt.** Die Bildreprojektion wird besser, während einzelne Strecken schlechter werden. Die Kamera kann eine Fläche insgesamt räumlich besser treffen und zugleich eine konkrete Ecke unzureichend lokalisieren. Die App markiert die Verschlechterung im Vergleich. Der Nutzer kann die Spuren oder den Ausgleich wieder lösen. Es gibt keine automatische Auswahl anhand der Kontrollstrecken. Offen bleibt die Überprüfung an anderen Texturen, mehreren Räumen und realen Aufnahmen mit separat eingemessenen Kontrollmaßen.

## Berechnung und unabhängige Prüfung

- Für die Fotoreihe wurden 423 Beobachtungen an 238 Punkten geändert, für das Video 396 an 233. Die Verfeinerung vergleicht Bildausschnitte vorwärts und rückwärts, korrigiert Helligkeitsunterschiede und verwirft ungeeignete Rücktreffer. Die ursprünglichen Paarbeobachtungen bleiben rekonstruierbar.
- Der Rust-Kern hält Optik, erste Kamerapose und Länge der ersten Basis fest. Die übrigen Kameraposen und Punkte ändern sich gemeinsam. Analytische Ableitungen und die blockweise Elimination der Objektpunkte reduzieren das Gleichungssystem. Robuste Kosten mit quadratischem Anteil begrenzen den Einfluss fehlerhafter Bildorte. Ein akzeptierter Schritt muss die Kosten senken.
- Der erste stabilisierte Lauf (`0.9.7-04/Gegenprobe.json`, lokal) war bei den Bildspuren plausibel. Im direkten Vergleich (`0.9.7-05/fotos/Ausgleich.json`, lokal) stieg der Tiefenfehler der Fotos jedoch von 2,631 auf 2,692 %. Die unabhängige Prüfung hat diesen Stand zurückgewiesen. Die Prüfgrenze wurde beibehalten.
- Ab Rechenversion 3 folgt die Stabilisierung dem Verhältnis von Bildfehler zur mittleren wirksamen Parallaxe. Verwendet werden der RMS des Ausgangsstands und der Median von Brennweite mal Sinus des Schnittwinkels aufeinanderfolgender Strahlen an Punkten mit mindestens drei Beobachtungen. Die Grenze bleibt im Korridor von 0,2 bis 1,5 %. Bei weniger als zwölf Winkeln gilt eine vorsichtige Ersatzschwelle von 0,5 %. Überschreitet die Verschiebung der Tiefen im Median die Grenze, wird nochmals mit einem schwachen Tiefenterm gerechnet. Die Schwelle steuert den Rechenweg. Sie ist keine Aussage zur Genauigkeit eines Bauteils.
- [Pruefen.py](Pruefen.py) rekonstruiert den Rechenweg in NumPy und SciPy mit numerischen Differenzen, Rotationsvektoren und einem unabhängigen dünn besetzten Gleichungslöser. Die größte Abweichung im RMS einer Kamera bleibt unter 0,000008 px. Die Originalbeobachtungen, die Projektionen, Kosten, Bedingung für die Stabilisierung, maßstäblichen Punkte, exportierten Belege und vier SQLite-Revisionen wurden mitgeprüft.
- Für jede Serie wurden vier Passmaße mit ihrer Unsicherheit gewichtet. Eine um 125 mm veränderte Kontrolle lässt den Maßstab unverändert. Von den 192 neuen Beobachtungen im Feldbuch (`0.9.7-07/Feldbuch.csv`, lokal) sind 12 Passmaße und 180 Kontrollen. Die beiden Videoformate teilen sich die Referenz. Die Kontrollmaße stehen dem geometrischen Löser nicht zur Verfügung.
- Diese synthetische Serie diente auch der Verfahrensentwicklung. Der unabhängige Zahlenvergleich ist keine externe Validierung. Die Referenzserie allein zeigt keine Verlässlichkeit in unbekannten Gebäuden.

## Wiederholung

1. Im Projekt die Anwendung mit `--ausgleich-test` und mit `--spur-test` starten. Jeder Lauf erhält einen eigenen Unterordner. Die Eingänge liegen unter [AUF-06](../AUF-06/Eingang/Sollwerte.json). Für die Videopfade ist ein lokales FFmpeg erforderlich.
2. Mit demselben Python-Umfeld wie bei AUF-07 jeweils `python Test/AUF-08/Pruefen.py <Ordnername>` aufrufen. Das Programm öffnet die Projektdatei schreibgeschützt und legt die Gegenprobe neben den Ergebnissen ab.
3. Über den normalen Einstieg das Bildbeispiel öffnen. **Testmaße laden**, **Spuren verfeinern**, **Jetzt ausgleichen** sowie die jeweiligen Rückschritte prüfen. Nach der Übernahme im **Aufmaß** die Quelle, Kennungen und die offenen Kontrollen vergleichen.
