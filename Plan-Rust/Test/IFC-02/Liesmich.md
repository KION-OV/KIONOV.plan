# IFC-02 · Referenzfälle für den Geometrieimport

Die 14 IFC4-STEP-Dateien sind synthetische, unabhängig vom CAD-Export definierte Eingaben. Sie bestehen aus lesbaren STEP-Einträgen, Rechteckprofilen und Extrusionen. Die Kennungen bleiben über die Einheitenvarianten bewusst gleich. Keine Datei setzt KIONOV-Eigenschaftssätze voraus.

## Sichtprüfung

Unter **Ausgabe → IFC-Abgleich → Referenz öffnen → 3D-Referenz** zuerst [03-Raum-mm-gedreht.ifc](03-Raum-mm-gedreht.ifc) laden. Die Quelle verwendet Millimeter. Die Anzeige nennt vier Wände, Bodenplatte und Fenster als sechs sichtbare Körper. Der Filter **Räume** zeigt den siebten Körper. Die Öffnung in Wand #27 ist ein Abzug. Sie erscheint nicht als eigener positiver Körper.

Die Nordwand #37 auswählen und die Achse prüfen. Im IFC-System verläuft sie von (7,66 / 23,12) bis (12,46 / 26,72) m. Im CAD-Grundriss wächst Y nach unten. Die Vorschau zeigt deshalb die Y-Werte −23,12 und −26,72 m, gegebenenfalls in umgekehrter Reihenfolge. Eine vorhandene parallele Wand oder ein abweichender Geschossbezug kann die Übernahme verhindern. Für die Sichtprüfung genügt **Abbrechen**.

Danach [08-Teilmodell-mm.ifc](08-Teilmodell-mm.ifc) und [11-mm-als-m.ifc](11-mm-als-m.ifc) laden. Im ersten Fall muss die Meldung zu #32 sichtbar bleiben. Im zweiten Fall darf sich die Wand trotz automatischer Einpassung des Modells nicht übernehmen lassen.

## Unabhängige Sollwerte

Alle Koordinaten und Abmessungen in der Tabelle sind in Metern angegeben. Die Grenzwerte beziehen sich auf die Weltachsen von IFC. Die Fälle 01–03 enthalten denselben Raum mit 6,00 × 4,00 m Außenmaß, 0,20 m dicken Wänden und 2,80 m lichter Höhe. Der Boden liegt bei Z = 0. Die 0,18 m dicke Platte liegt darunter. Der Fensterdurchbruch misst 1,60 × 1,30 m bei 0,90 m Brüstung.

| Datei | Gegenstand | Erwartetes Ergebnis |
|---|---|---|
| [01](01-Raum-m.ifc) | Einzelraum in m | Innenraum #97 von (0,20 / 0,20 / 0) bis (5,80 / 3,80 / 2,80), 56,448 m³. Südwand #27 hat nach Abzug von 0,416 m³ noch 2,944 m³. |
| [02](02-Raum-mm.ifc) | Gleiches Modell in mm | Platte #67 von (0 / 0 / −0,18) bis (6 / 4 / 0), 4,32 m³. Nordwand #37 ist 6,00 m lang. |
| [03](03-Raum-mm-gedreht.ifc) | Millimeter, Drehung und Verschiebung | X′ = 10 + 0,8 X − 0,6 Y und Y′ = 20 + 0,6 X + 0,8 Y. Weltgrenzen der Platte von (7,60 / 20 / −0,18) bis (14,80 / 26,80 / 0). Wandvolumen wie in 01. |
| [04](04-Achsen-verschachtelt.ifc) | Zwei verschachtelte Platzierungen in m | Ursprung (10 / 2 / 1) mit +90°, lokal (4 / 3 / 2) mit −90°. Wand von (7 / 5,91 / 3) bis (10,6 / 6,09 / 5,5), 1,62 m³. |
| [05](05-ID-doppelt.ifc) | Doppelte GlobalId | Inventur meldet die beiden STEP-Einträge #27 und #37 und bricht ab. |
| [06](06-ID-ungueltig.ifc) | GlobalId beginnt mit 4 | Inventur weist #27 zurück. |
| [07](07-Koerper-fehlt.ifc) | Wand #32 ohne Geometrie | Kennung bleibt im Inventar. 3D meldet #32 und den fehlenden Körper. |
| [08](08-Teilmodell-mm.ifc) | Eine vollständige und eine leere Wand | #27 ist 6,00 × 0,20 × 2,80 m groß. #32 bleibt im Inventar und wird als ausgelassen gemeldet. |
| [09](09-Einheit-fehlt.ifc) | Einheit definiert, vom Projekt nicht referenziert | Inventur warnt, 3D lehnt den unklaren Maßstab ab. |
| [10](10-Einheiten-Konflikt.ifc) | m und mm derselben Projektzuordnung | Inventur warnt, 3D lehnt die mehrdeutige Zuordnung ab. |
| [11](11-mm-als-m.ifc) | Millimeterwerte als Meter deklariert | Höhenwert 2.800 m. Die Ansicht zeigt die ungewöhnliche Größe und sperrt die Übernahme. |
| [12](12-m-als-mm.ifc) | Meterwerte als Millimeter deklariert | Höhenwert 0,0028 m. Dieselbe Warnung und Sperre wie in 11. |
| [13](13-Defekter-Verweis.ifc) | Unbekannter STEP-Verweis | Inventur nennt die fehlende Referenz #999. |
| [14](14-Inventar-Achse.ifc) | Wand mit reiner 2D-Achse | #27 bleibt sichtbar. Für #37 wird das fehlende Dreiecksnetz gemeldet. |

Die Fälle 04–14 reduzieren die Datei auf die für den jeweiligen Test benötigten Angaben. Sie sind keine vollständigen Liefermodelle. Bei den Fehlerfällen ist der jeweilige Mangel beabsichtigt.

## Automatisierte Prüfung

Im Verzeichnis `Plan-Rust` mit der lokalen Rust-Umgebung aus `Bauen.ps1` ausführen.

```powershell
cargo test --locked --offline ifc_modell::ifc_02
```

Jeder Fall verwendet dieselbe Inventur wie die Oberfläche. Für darstellbare Dateien folgt die Triangulierung durch die Geometriebibliothek. Die Sollwerte stehen in `src/ifc_modell/ifc_02.rs`. Die absolute Toleranz beträgt 0,00005 m für Koordinaten und 0,00005 m³ für Volumen. Unterschiedliche Triangulierungen dürfen dieselben Sollwerte ergeben. Volumentests verwenden geschlossene, ausgerichtete Netze.

## Aussagegrenzen

Die Ansicht vergleicht die Längeneinheit aus der Projektzuordnung mit dem Umrechnungsfaktor der Geometriebibliothek. Sie prüft zusätzlich die resultierenden Größen auf auffällige Werte. Beispielsweise löst eine Wandhöhe außerhalb von 0,025 bis 200 m einen Hinweis aus. Ein ungewöhnliches Detail kann ebenfalls auffallen. Bei ungewöhnlichen Dimensionen bleibt die deklarierte Einheit für die Sichtprüfung erhalten. Eine automatische Größenkorrektur findet nicht statt.

Die Prüfung kann eine plausibel aussehende, aber sachlich falsche Einheit ohne bekannte Kontrollstrecke nicht sicher erkennen. Sie prüft keine Projektverortung oder vollständige IFC-Konformität. Der separate Prüfer in `Test/IFC-Geometrie` erwartet zusätzlich eigene KIONOV-Eigenschaftssätze und meldet deren Fehlen bei diesen unabhängigen Dateien.
