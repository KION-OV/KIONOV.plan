# GPU-01 und GPU-03 · Vergleich am Windows-Fenster

Version 0.9.4 auf AMD Radeon 780M Graphics über Vulkan mit Treiber 26.11.2 (LLPC). Die Aufnahmen zeigen das echte Programmfenster mit 1800 × 1125 Pixeln. Sichtbar gezeichnete Modellfläche und Bildschirmgröße sind unterschiedliche Messgrößen.

Jeweils drei Sekunden mit gleicher Kamerafahrt, ein kleiner Wohnbau und 107.904 synthetische Objekte. Gemessen wird der zeitliche Abstand zwischen Renderaufrufen bzw. übernommenen CPU-Vorschauen. Die GPU-Zeit auf dem Chip, Eingabelatenz und auf dem Monitor ausgegebene Bilder sind nicht separat gemessen. Keine der acht Fahrten hat die Geometrie erneut hochgeladen.

| Ansicht | Zuerst pro s | Jetzt pro s | Median ms | p95 ms | UI p95 ms | Bereit ms |
|---|---:|---:|---:|---:|---:|---:|
| Haus · GPU · Gesamt (`Haus-GPU-Gesamt-Ruhe.png`, lokal) | 60,8 | 61,1 | 16,67 | 16,87 | 1,18 | 510 |
| Haus · CPU · Gesamt (`Haus-CPU-Gesamt-Ruhe.png`, lokal) | 59,5 | 59,2 | 16,71 | 17,95 | 1,11 | 309 |
| Haus · GPU · Zoom (`Haus-GPU-Zoom-Ruhe.png`, lokal) | 61,0 | 61,1 | 16,67 | 16,83 | 1,19 | 6 |
| Haus · CPU · Zoom (`Haus-CPU-Zoom-Ruhe.png`, lokal) | 36,9 | 44,6 | 16,98 | 33,79 | 0,89 | 445 |
| XXL · GPU · Gesamt (`XXL-GPU-Gesamt-Ruhe.png`, lokal) | 19,3 | 60,8 | 16,67 | 16,95 | 2,81 | 1.245 |
| XXL · CPU · Gesamt (`XXL-CPU-Gesamt-Ruhe.png`, lokal) | 18,9 | 32,0 | 33,10 | 34,38 | 2,68 | 1.648 |
| XXL · GPU · Zoom (`XXL-GPU-Zoom-Ruhe.png`, lokal) | 27,0 | 60,8 | 16,68 | 16,83 | 2,60 | 10 |
| XXL · CPU · Zoom (`XXL-CPU-Zoom-Ruhe.png`, lokal) | 30,6 | 31,2 | 33,32 | 34,28 | 2,79 | 1.786 |

„Bereit“ beginnt beim Anlegen der jeweiligen Ansicht. Bei einem Modellwechsel ist die Erzeugung der synthetischen Daten im Speicher enthalten. Die Messung belegt weder die Dauer eines Dateistarts noch die Zeit für die Erkennung des Grafikgeräts. Die Spalte UI erfasst die Bedienlogik vor der Übergabe an den Renderer.

## Sichtprüfung

- Haus · GPU · Gesamt. 583 von 583 Körperinstanzen blieben am Ende der Fahrt sichtbar oder möglicherweise sichtbar. Im unveränderten Blick vor der Fahrt weichen 0,0000 % der verglichenen Bildpunkte um mehr als 16 von 255 Stufen in mindestens einem Farbkanal ab.
- Haus · GPU · Zoom. 583 von 583 Körperinstanzen blieben am Ende der Fahrt sichtbar oder möglicherweise sichtbar. Im unveränderten Blick vor der Fahrt weichen 0,0000 % der verglichenen Bildpunkte um mehr als 16 von 255 Stufen in mindestens einem Farbkanal ab.
- XXL · GPU · Gesamt. 76.992 von 665.376 Körperinstanzen blieben am Ende der Fahrt sichtbar oder möglicherweise sichtbar. Im unveränderten Blick vor der Fahrt weichen 0,0000 % der verglichenen Bildpunkte um mehr als 16 von 255 Stufen in mindestens einem Farbkanal ab.
- XXL · GPU · Zoom. 26.188 von 772.896 Körperinstanzen blieben am Ende der Fahrt sichtbar oder möglicherweise sichtbar. Im unveränderten Blick vor der Fahrt weichen 0,0000 % der verglichenen Bildpunkte um mehr als 16 von 255 Stufen in mindestens einem Farbkanal ab.

Die Prüfung verdeckter Geometrie verwendet ausschließlich blickdichte, vollständig geschlossene rechteckige Platten. Bei Ausschnitten und schrägen Konturen verzichtet sie vorsorglich auf diese Abkürzung. Raster, Schatten und die Glasdarstellung unterscheiden sich vom CPU-Detailbild. Die Prüfung vergleicht dieselben GPU-Ansichten vor und nach der Änderung.

Messreihe (`Messung.json`, lokal) · Ausgangsstand (`Grundlage/Messung.json`, lokal) · Pixelvergleich (`Bildvergleich.json`, lokal)
