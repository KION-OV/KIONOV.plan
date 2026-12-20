# Mobile Erfassung im Offline-Test

13. Dezember 2026 · [Start](../../Mobil/Aufmass.html) · [Rundgang](../../Mobil/Lesen.md) · [Testskript](../../Mobil/Pruefen.cjs)

## Was tatsächlich geprüft wurde

Der Einstieg über die einzelne HTML-Datei lief im separaten Offline-Profil von Chromium und Edge auf dem Windows-PC. Beide Browser verwenden dieselbe Motorfamilie. Die Prüfroutine übergibt synthetische Dateien, bedient die Oberfläche und wertet anschließend die **wirklich gespeicherten** Daten aus. Ein Netzwerkversuch zu HTTP oder HTTPS ist ein Fehler. Die Datei enthält die benötigten Schriften, Markengrafiken, Skripte und Stile.

| Probe | Ergebnis |
| --- | --- |
| Chromium (`Chromium/Ergebnis.json`, lokal) und Edge (`Edge/Ergebnis.json`, lokal) | Je 16 Zustände, keine horizontale Überbreite in den geprüften Bereichen |
| 320 × 568 (`Chromium/Raum-320.png`, lokal), 375 × 667 (`Chromium/Raum-375.png`, lokal), 390 × 844 (`Chromium/Raum-390.png`, lokal), 430 × 932 (`Chromium/Raum-430.png`, lokal), 720 × 640 (`Chromium/Raum-720.png`, lokal), 844 × 390 (`Chromium/Raum-844.png`, lokal), 1280 × 720 (`Chromium/Raum-1280.png`, lokal), 1440 × 900 (`Chromium/Raum-1440.png`, lokal) | Aufnahmeort, Richtungen, Kamerazugriff und Dateiauswahl erreichbar |
| Deutsch (`Chromium/Aufnahme.png`, lokal) und Italienisch (`Chromium/Ripresa.png`, lokal) | Sprachwechsel ohne Änderung der Ortsnamen |
| Kamera abgelehnt | Zwei Dateien importiert, neu geöffnet und gelesen. Falsche Bildsignatur und identische Datei abgelehnt |
| Maß mit Beleg (`Chromium/Kontrolle.png`, lokal) und Belegdetails (`Chromium/Beleg.png`, lokal) | Dezimalkomma, getrennte Kontrollstrecke, rückwärts wiederverwendete Skalierungsstrecke abgewiesen, gebundenen Beleg vor Ortswechsel gesperrt |
| Zwei geöffnete Fenster | Veraltete Fassung überschreibt den neuen Stand nicht |
| Übergabe (`Chromium/Sichern.png`, lokal) | Unterschiedliche Kennwörter, falsches Kennwort, manipulierter Tag, fehlende oder zusätzliche Bytes und ungültiger Kopf abgefangen. Nach korrekter Entschlüsselung dieselben Beleg- und Maßdaten in einer separaten Kopie |
| Unterbrochene Aufnahme | Nach mindestens zwei gespeicherten Abschnitten den eigenen Test-Tab beendet. Nach Wiederöffnung ein Bild der wiederhergestellten Aufnahme dekodiert. Chromium mit simulierter Testkamera, Edge mit lokal erzeugtem Canvas-Videostrom |

In der ersten Chromium-Probe lag nach drei Sekunden kein persistierter Videoblock vor. Der Recorder fordert zusätzlich zum Zeitintervall regelmäßig Daten an. Die erfolgreichen Läufe stehen in den JSON-Protokollen. In Edge startete die simulierte Chromium-Kamera nicht. Der gesonderte Canvas-Test prüft dort die Aufzeichnung und die Verarbeitung der Videodaten.

## Prüfdaten für Rust

Die [festgehaltenen Beispieldateien](Referenz) sind synthetisch und enthalten keine Gebäudeaufnahmen. Nur für diese Proben gilt das veröffentlichte Kennwort `Nur für die lokale Probe · 3941`. Für eigene Projekte ein eigenes, geheimes Kennwort verwenden.

Die Rust-Tests im [Aufnahmekern](../../src/aufnahme/tests.rs) lesen die verschlüsselten Browserdateien einschließlich der unterbrochenen Clips. Der [separate Prüfschreiber](Messraum.cjs) erzeugt eine binäre PLY-Punktwolke aus sechs analytisch bekannten Flächen mit 4,0 × 6,0 × 2,8 m. Die kleine Probe hat 13.824 Punkte. `node Test/AUF-02/Messraum.cjs --gross` erzeugt lokal 4.860.000 Punkte und 72.900.214 Bytes Nutzdaten in 70 authentifizierten Blöcken. Die Größe ist kein Genauigkeitsnachweis.

## Was offen bleibt

Ein simuliertes Gerät belegt keine tatsächliche Kameraqualität, keine Sensorpräzision und keinen Erhalt letzter, noch ungeschriebener Bilder. Noch zu prüfen sind iOS und Android mit und ohne Tiefensensor, Dateizugriff und Speicherdruck im Flugmodus, HEIC und MOV echter Geräte, Wiedereinstieg nach einem Systemabbruch und das praktische Aufnehmen eines zusammenhängenden Gebäudes. Das Richtungsdiagramm zeigt Belege, keine metrische Abdeckung. Die Übergabe über das lokale Netz bleibt offen.
