# GEO-02 · Asymmetrisches Dach in Blender

Die lokale Probe verwendet das synthetische Dach aus `Free::sample()` in [freiform.rs](../../src/gelaende/freiform.rs). Blender 5.1.1 hat die OBJ-Datei im Hintergrund importiert, am sechsten Netzpunkt die Z-Koordinate um 125 mm erhöht und das ausgewählte Netz erneut als OBJ exportiert. Die Internetfunktion von Blender war deaktiviert. Die Änderung lief per Skript innerhalb von Blender.

## Ergebnis

Alle Maße stehen in Metern im lokalen Projektkoordinatensystem. Die Projektmatrix spiegelt die Y-Achse des OBJ. Die zulässige räumliche Abweichung je Punkt beträgt 0,000001 m.

| Punkt | X | Y | Z vorher | Z nachher | Abweichung zum Soll |
|---|---:|---:|---:|---:|---:|
| 1 | 0 | 0 | 3,000 | 3,000 | 0 |
| 2 | 9 | 0 | 3,200 | 3,200 | 0 |
| 3 | 8 | 3 | 5,600 | 5,600 | 0 |
| 6 | 1 | 7 | 3,100 | 3,225 | 0 |

Das Kontrolldreieck 1–2–3 behält in der XY-Projektion die doppelte vorzeichenbehaftete Fläche +27 m². Die Reihenfolge der sechs Punkte und die Umlaufrichtung der vier Dreiecke bleiben erhalten. Die sechs offenen Randkanten zeigen, dass das Dach ein offenes Flächennetz ist. Ein Volumen lässt sich daraus nicht ableiten.

Blender entfernt die Kopfzeile mit den KIONOV-Metadaten. Der Rückimport im CAD-Editor (`CAD-Rueckgabe.txt`, lokal) über **OBJ aktualisieren** erhält die Quelle `Pultdach-Nord.obj`, die Einheit m und die Projektmatrix. Die Versionsnummer steigt auf 2. Der Test vergleicht alle sechs Koordinatentripel und die Orientierung aller vier Dreiecke.

## Wiederholen

Ab dem Ordner `Plan-Rust` in einer PowerShell mit derselben Rust-Umgebung wie in `Bauen.ps1` ausführen. Die beiden Rust-Schritte verwenden den echten OBJ-Export und die Aktualisierung im Editor. Die Beispiele im Testordner werden neu geschrieben.

```powershell
$probe = 'gelaende::tests::blender_ausgabe_und_rueckweg_durch_den_editor'
try {
    $env:KIONOV_BLENDER_PROBE = 'export'
    cargo test --release --locked --offline $probe -- --exact
    if ($LASTEXITCODE) { throw 'Export fehlgeschlagen' }
    & 'C:\Program Files\Blender Foundation\Blender 5.1\blender.exe' --background --factory-startup --disable-autoexec --offline-mode --python-exit-code 1 --python '.\Test\Blender\dachprobe.py'
    if ($LASTEXITCODE) { throw 'Blender-Probe fehlgeschlagen' }
    $env:KIONOV_BLENDER_PROBE = 'import'
    cargo test --release --locked --offline $probe -- --exact
    if ($LASTEXITCODE) { throw 'Rückimport fehlgeschlagen' }
} finally {
    $env:KIONOV_BLENDER_PROBE = $null
}
```

[Das Skript](dachprobe.py) liest die Eingabe (`Pultdach-Nord.obj`, lokal) mit Y vorwärts, Z oben und Maßstab 1. Es akzeptiert ausschließlich die festgelegte Dachprobe. Eine vorhandene Quelle bleibt unverändert. Fehlt die Datei, erzeugt das Skript für einen isolierten Probelauf das identische Beispiel im Rust-Exportformat. Das Feld `input_created_by_this_run` in Pruefung.json (`Pruefung.json`, lokal) zeigt, ob dieser Ersatz nötig war.

Der Lauf schreibt die Blender-Rückgabe (`Pultdach-Nord-Blender.obj`, lokal) und das JSON-Protokoll mit beiden SHA-256-Prüfsummen neu. Das Skript kontrolliert die Geometrie beim Import, nach der Änderung und in der exportierten Datei. Geprüft wurde die automatisierte Bearbeitung dieses einen offenen Dreiecksnetzes. Die Probe deckt keine anderen Achseinstellungen, manuelle Bedienung oder allgemeinen Blender-Projekte ab.
