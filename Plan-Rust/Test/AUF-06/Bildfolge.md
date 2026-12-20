# Bildfolgen prüfen

Den Einstieg findest du im Projekt unter **Aufmaß → Bildfolge**. Im eingebauten Beispiel kannst du ohne Kamera und ohne Konto ausprobieren, woran die Software denselben Punkt in zwei Aufnahmen erkennt.

## Mit der Fassade beginnen

1. **Bildbeispiel laden** öffnet eine Folge mit sechs Blickrichtungen, zwei Wiederholungen und einem unscharfen Bild. Unter **Bilder** findest du die Begründung für jeden Ausschluss.
2. In **Vergleich** zeigt die gelbe Verbindung, welche Punkte zusammengehören. Wähle eine Markierung oder blättere mit **−** und **+**. Achte besonders auf ähnliche Fenster in benachbarten Achsen. Der Abstand in Pixeln beschreibt die geometrische Übereinstimmung im Bild.
3. **Punkt verwerfen** nimmt eine falsche Zuordnung aus der Auswertung. **Punkt wieder aufnehmen** macht das rückgängig. Mit **Nächstes** prüfst du den Übergang zur nächsten Aufnahme.
4. Zum Weglassen eines ganzen Bildes ändere die Auswahl unter **Bilder** und wähle **Neu abgleichen**. Prüfe danach die neu gebildeten Paare. Durch den Wechsel der Nachbarbilder können andere Zuordnungen entstehen.
5. Unter **Optik** lässt sich ein passendes Kameraprofil zuweisen. Bei einem Wechsel von Objektiv, Brennweite oder Bildausschnitt die Aufnahmen in getrennten Serien bearbeiten. Eine übereinstimmende Bildgröße allein garantiert keine passende Kalibrierung.
6. **Auswahl prüfen** fasst Aufnahmen, Ausschlüsse, verwendete Punkte und Datenmenge zusammen. **Zur Auswahl** führt zurück zur Bearbeitung. **Bildfolge übernehmen** legt die Auswahl im Projekt ab. Falls noch kein Speicherort besteht, zunächst das Projekt speichern. Anschließend den neuen Stand speichern. Unter **Gespeichert** lässt sich eine frühere Folge erneut öffnen.

Die Auswahl verändert keine Wände, Öffnungen oder Geschosse. Zum Nachprüfen erzeugt **Bericht …** eine Bilderliste in `Auswahl.csv`, die Zuordnungen mit Pixelkoordinaten in `Punktpaare.csv` und die vollständige Auswahl in `Bildfolge.json`. Die Angaben beziehen sich auf die ausgewerteten Bildgrößen. Für den Maßstab braucht es zusätzlich einen gemessenen Bezug.

## Eigene Aufnahmen verwenden

Wähle unter **Neu → Fotos oder Video …** zwei bis 60 Fotos in Aufnahmereihenfolge oder genau ein Video. Beim ersten Öffnen ist die Dateiauswahl direkt sichtbar. Mit **Im Projekt wählen** kannst du bereits übernommene Medien verwenden. Prüfe die Reihenfolge anhand der Vorschaubilder.

- Die Bildformate sind JPEG, PNG, HEIC und HEIF. MP4 und MOV werden lokal in einzelne Bilder zerlegt. Für Video und HEIC muss ein geeigneter FFmpeg-Decoder auf dem Gerät erreichbar sein. Alternativ lässt sich der Pfad zur ausführbaren Datei über `KIONOV_FFMPEG` angeben.
- Bei Video die Startzeit in Sekunden und 1, 2, 5 oder 10 Bilder pro Sekunde vor der Dateiauswahl einstellen. Bei fünf Bildern pro Sekunde reicht eine Folge für bis zu zwölf Sekunden. Die Zeitwerte kennzeichnen die gewählten Abtastzeitpunkte. Eine Tonspur fließt nicht in die Auswertung ein.
- Langsam seitlich weitergehen. Gleichbleibende, gut beleuchtete Oberflächen in mehreren Aufnahmen behalten. Flache Fassaden und reine Kameradrehungen können gute Bildpaare liefern, ohne eine verlässliche Tiefe zu ergeben. Bei fehlender Verbindung von innen nach außen den Bereich um die Tür aus weiteren Standpunkten aufnehmen.
- **Beim Übernehmen werden die vollständigen Originaldateien im lokalen Datenordner gesichert.** Das gilt auch für ausgelassene Fotos und für das gesamte Video einschließlich einer möglichen Tonspur. Für einen kleineren Datenbestand vorab nur freigegebene Dateien oder gekürzte Videos auswählen. Die Bildprüfung läuft lokal. Sie sendet keine Bilder an einen KI-Dienst.

Rückgängig stellt die vorherige Auswahl wieder her. Bereits abgelegte Originale können für frühere Projektstände erforderlich sein. Projekt und zugehörigen Ordner `.kplan.Daten` immer zusammen sichern.
