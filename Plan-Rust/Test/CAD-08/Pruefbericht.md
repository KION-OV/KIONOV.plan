# CAD-08 · Prüfung von Profilkörpern

## Geometrische Gegenrechnung

Der Programmaufruf öffnet das synthetische Wohnhaus mit 116 vorhandenen Objekten und legt im Erdgeschoss Profile und Körper an. Die [unabhängige Auswertung](Pruefen.py) liest die Projektdatei, die Ausgangskurven und die vollständigen Exporte. Sie vergleicht sechs Zustände anhand ihrer analytischen Volumina und Schnitte. Zusätzlich misst sie die genäherten Dreiecksnetze getrennt.

| Fall | Nettovolumen m³ | Horizontale Fläche m² | Volumenfehler OBJ in % | Dreiecke |
|---|---:|---:|---:|---:|
| Terrasse mit Versatz | 11,031650 | 30,643473 | +0,000708 | 1.436 |
| Sitzring 270° | 1,884138 | 2,073451 | −0,014991 | 91.650 |
| Vollring −360° | 2,512184 | 2,764602 | −0,014991 | 121.680 |
| Gebogene Gartenkante | 2,488260 | 2,738274 | −0,009767 | 34.320 |
| Terrasse mit größerem Schacht | 10,739718 | 29,832550 | −0,000340 | 1.948 |
| Abdeckung desselben Profils | 1,939116 | 29,832550 | −0,000340 | 1.948 |

Der Querschnitt der Terrasse ist ein um eine Nische, zwei Ausbuchtungen und einen kreisförmigen Abzug modifiziertes Rechteck. Die Sollfläche ergibt sich in m² aus 30 − 0,6 + 1 + π/2 − π · 0,65². Bei 360 mm Höhe ergibt die Vergrößerung der Öffnung auf 825 mm Radius eine Volumenänderung von −0,291932 m³. Die 65 mm dicke Abdeckung verwendet dasselbe Profil mit einer anderen Bauteilkennung.

Der Ringquerschnitt besteht aus 420 × 430 mm, einer halben Kreisscheibe mit Radius 210 mm und einer runden Aussparung mit Radius 85 mm. Für die Drehung hat die Schwerpunktbahn einen Radius von 1,76 m. Für die Gartenkante folgt sie zwei Geraden von je 4 m und einem Viertelkreis von 1,88 m Radius. Die Gegenrechnung leitet die Länge beider Bahnen aus diesen unabhängigen Maßen ab.

## Revisionssicherheit im Testprojekt

Die sechs Speicherstände behalten die 116 bestehenden Objekte bei. Die fünf Folgeschritte ändern die Zusatzdaten. Das wieder geöffnete Projekt enthält vier Profile und vier Körper. Die Kennung der Terrasse bleibt bei der Schachtänderung dieselbe. Das Protokoll enthält den Vollring als Zwischenstand. Übernommen bleibt die kürzere Sitzbank. Das Werkzeug lehnt erneut eingespielte Freigaben ab.

## Lokaler Sprachauftrag

Für den freien Auftrag (`0.9.9-Lokal-01/Pruefung.json`, lokal) lief das eingerichtete lokale Sprachmodell mit der Modellkennung `kionov-local`. Es ordnete Höhe, Unterkante und die Versätze X und Y dem Text in 82,78 Sekunden zu. Die ursprünglichen 320 mm und die manuell korrigierten 360 mm bleiben nach dem Speichern verfügbar. Die Gegenrechnung (`0.9.9-Lokal-01/Gegenprobe.json`, lokal) ergibt dieselben Mengen und Netzgrößen wie der strukturierte Maßauftrag (`0.9.9-Koerper-01/Gegenprobe.json`, lokal). Beide Läufe verwendeten den Entwicklungsstand `Mantel-1` mit SHA-256 `111F59BFDD80A2C35F1F3DC930151922152B417D4568FB19F29A1ABFE126B635`. Der Versuch deckt ein einzelnes Sprachbeispiel ab. Echte Kontingente und externe Modelle waren daran nicht beteiligt.

## Lokaler Programmstart

Der optimierte Windows-Build 0.9.9 Profilkörper (`../../KIONOV-plan-0.9.9-Profilkoerper.exe`, lokal) hat die SHA-256-Prüfsumme `9DF06F027CD06BA1217D2A26DCA61EA6242FDB11B50A9A9046C4EE28A7719037`. Nach dem Start mit `--profilbau-test` und der Gegenrechnung (`0.9.9-Koerper-02/Gegenprobe.json`, lokal) stimmen alle sechs Körperzustände mit den oben angegebenen Werten überein. Die Gegenprobe braucht Python mit NumPy. Das Ausführen der Prüfung erzeugt einen neuen Ordner und aktualisiert den Dateinamen in `Letzter-Koerper.txt`.

```powershell
$job = Start-Process -FilePath '.\KIONOV-plan-0.9.9-Profilkoerper.exe' -ArgumentList '--profilbau-test' -WindowStyle Hidden -Wait -PassThru
if ($job.ExitCode -ne 0) { throw 'Körperprüfung fehlgeschlagen' }
$lauf = Get-Content -LiteralPath 'Test/CAD-08/Letzter-Koerper.txt' -Encoding UTF8
python Test/CAD-08/Pruefen.py $lauf
```

Der anschließende sichtbare Start mit einer separaten Arbeitskopie von Gartenhaus.kplan (`0.9.9-Koerper-02/Gartenhaus.kplan`, lokal) wurde am Prozess, am antwortenden Hauptfenster und am zuletzt geöffneten lokalen Projektpfad geprüft. Beim ersten Startversuch erkannte das Prüfskript ein parallel geöffnetes Testfenster. Der wiederholte Start prüft auch den Dateinamen in den Argumenten.

### Ausgewählte Ansichten

Platte (`0.9.9-Koerper-02/1440-100-Profilplatte.png`, lokal) · Sitzring (`0.9.9-Koerper-02/720-150-Profilring.png`, lokal) · Führung (`0.9.9-Koerper-02/1280-Profilweg.png`, lokal) · Auftrag (`0.9.9-Koerper-02/720-Profilbauauftrag.png`, lokal) · Übernahme (`0.9.9-Koerper-02/720-Profilbaufreigabe.png`, lokal) · Gesamtmodell (`0.9.9-Koerper-02/1280-Profilbau3D.png`, lokal)

Alle Zahlen betreffen Testgeometrien. Gartenkante und Sitzring liegen zu Demonstrationszwecken frei im Geschossbezug. Geländemodell, Fundamente und der statische Nachweis sind in dieser Übung nicht enthalten.

[Bedienung](Profilkoerper.md) · [Längen und Winkel](../CAD-06/Fangpunkte.md)

## Fenster und Regression

Für diese Version wurden 728 Rust-Tests im optimierten Build bestanden. Die Fensterprobe erstellte 95 Anwendungszustände bei sieben Fenstergrößen und Skalierungen unter Windows. Alle 665 Aufnahmen wurden geschrieben, die auf dieser Seite und in der Anleitung verlinkten Arbeitswege wurden zusätzlich stichprobenartig angesehen. Die automatische Aufnahme allein belegt keine vollständige Bedienprüfung in allen Größen. Offen sind Fensterprüfungen in Linux und Grat.
