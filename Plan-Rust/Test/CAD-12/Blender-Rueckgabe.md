# CAD-12 · Rückgabe aus Blender

Stand 23. Dezember 2026 · Paket CAD-12 · nur synthetische Daten

**Prüfstand:** Quelltext und Tests sind geschrieben, aber noch nicht gebaut und noch nicht ausgeführt. Der Lauf mit echtem Blender steht ebenfalls aus. Dieser Bericht nennt deshalb Sollwerte und keine Messergebnisse.

## Umfang

Der Arbeitsbereich **Blender-Austausch** (Befehlssuche, Modul [`src/blender/`](../../src/blender.rs)) hat drei Schritte:

1. **Abgeben:** Freiformteile auswählen und als eine OBJ-Datei speichern.
2. **Rückgabe prüfen:** Die in Blender exportierte Datei öffnen. Die Vorschau zeigt neue Form und Original, geänderte Dreiecke sind gefüllt und umrandet. Je Teil stehen Punktwege, Volumen, Oberfläche und alle Meldungen daneben.
3. **Varianten:** Übernommene Formen im 3D-Modell zeigen, umbenennen oder entfernen.

Abgeben lassen sich Profilkörper (CAD-08), die Nettoform verschnittener Körper (CAD-09) und die Freiformreferenz des Standorts (GEO-02).

Eine Übernahme legt nur Varianten an. Profile, Körper, Verschneidungen und Standort bleiben unverändert. Mengen, IFC und Schnitte rechnen weiter mit dem Original. Jede Übernahme ist ein Projektschritt, den Strg+Z zurücknimmt.

## Austauschformat und Kennungen

Verwendet wird OBJ, das GEO-02 bereits mit Blender 5.1.1 [erprobt hat](../Blender/README.md). Dort blieben Punkte und Dreiecke erhalten, die Kommentare gingen verloren. Deshalb steht nichts Notwendiges in Kommentaren.

| Angabe | Ablage |
| --- | --- |
| Teil | Objektname `KV-<Abgabe>-<Nummer>_<Name>`, unter 63 Zeichen, nur ASCII |
| Ersatz bei Umbenennung | Materialname `KV-<Abgabe>-<Nummer>` |
| Einheit, Achsen, Lage | Bezugskörper `KV-<Abgabe>-REF`, ein Keil mit 1 m entlang X, 2 m entlang Y und 3 m entlang Z |
| Herkunft | Im Projekt: Bauteilkennung, Geschoss, Ursprung, Datum und das abgegebene Netz |

Die Datei ist in Metern, rechtshändig, Z oben. Projekt-Y zeigt nach unten und wird beim Schreiben und Lesen gespiegelt. In Blender beim Import und Export **Vorwärts Y, Oben Z, Skalierung 1** einstellen und Materialien mit exportieren.

Blender rechnet mit einfacher Genauigkeit. Punkte innerhalb von 0,01 mm (weiter als 20 m vom Ursprung entsprechend mehr) gelten als unverändert und erhalten ihren genauen Ausgangswert zurück.

## Was die Prüfung meldet

| Befund | Folge |
| --- | --- |
| Keine Kennung, mehrere Abgaben oder fremde Abgabe | Datei wird abgewiesen |
| Einheit, Achsen, Spiegelung oder Lage geändert | Ganze Datei gesperrt, Faktor und Achslage werden genannt |
| Bezugskörper fehlt | Erlaubt, wenn vier unveränderte, nicht in einer Ebene liegende Punkte die Lage belegen, sonst gesperrt |
| Kennung fehlt | Teil gilt als fehlend, das Original bleibt |
| Objektname verloren, Material eindeutig | Zuordnung mit Hinweis |
| Kennung doppelt oder zwei Teile zusammengefügt | Teil gesperrt |
| Offene, mehrfach belegte oder gegenläufige Kanten, doppelte oder leere Dreiecke, nach innen zeigende Flächen | Teil gesperrt |
| Original seit der Abgabe geändert oder entfernt | Hinweis, verglichen wird mit dem abgegebenen Stand |
| Projekt seit der Prüfung geändert | Übernahme erst nach erneuter Prüfung |

## Prüffälle

Alle Fälle sind geschrieben und noch nicht ausgeführt. Der Weg durch Blender ist nachgebildet: Kommentare entfallen, Zahlen laufen durch einfache Genauigkeit, Flächen tragen Normalenverweise. Der Leser im Test ist unabhängig vom Leser des Programms.

```sh
cargo test --locked --offline --release -p kionov-plan blender::
```

**Referenzfall von Hand:** Bank 4 × 2 × 1 m, 8 m³, 28 m². Die Oberkante wird am rechten Ende um 0,5 m gehoben.

- Volumen 8 + 4 · 2 · 0,5 / 2 = 10 m³
- Oberfläche 8 + 2 · √16,25 + 2 + 3 + 2 · 5 = 31,062 m²

| Test | Soll |
| --- | --- |
| [`eine_oberflaeche_aendern_und_alles_andere_behalten`](../../src/blender/tests/oberflaeche.rs) | Zwei Punkte um 0,5 m bewegt, eine Variante. Das übrige Projektbuch ist gleich, nicht bewegte Punkte sind bitgleich. Rückgängig und Wiederholen stellen beide Stände her. |
| `unveraenderte_rueckgabe_bleibt_bitgleich` | Alle Teile unverändert, keine Übernahme möglich |
| `verschneidung_geht_als_nettoform_hinaus` | 8 − 1 = 7 m³ |
| `offene_freiformreferenz_behaelt_ihre_vorlage` | Offene Fläche als Grenzfall, der Standort bleibt gleich |
| `variante_folgt_der_geschosshoehe` | 0,3 m höheres Geschoss hebt die Variante um 0,3 m |
| [Fehlerfälle](../../src/blender/tests/fehler.rs) | Kennungen, Millimeter, Zentimeter, Zoll, Achsen, Spiegelung, Verschiebung, ungültige Netze, veralteter Stand |
| [Weitere](../../src/blender/tests.rs) | Speichern und Öffnen, alte Dateien ohne das Feld, vorhandene Dateien, Fenster in zwei Größen, Vorgang des KI-Agenten |

## Offener Schritt: Lauf mit echtem Blender

1. Im Beispielprojekt zwei Profilkörper anlegen, beide abgeben und die Datei speichern.
2. In Blender über **Datei > Importieren > Wavefront (.obj)** mit Vorwärts Y, Oben Z, Skalierung 1 öffnen. Prüfen, ob drei Objekte mit den Namen aus der Datei erscheinen und ob sie ihre Materialien tragen.
3. Bei einem Körper im Bearbeitungsmodus eine Kante um ein bekanntes Maß verschieben.
4. Alles mit denselben Einstellungen und mit Materialien exportieren.
5. Die Datei prüfen und die Variante übernehmen. Soll: ein Teil geändert mit dem bekannten Maß, das andere unverändert, keine Sperre.
6. Mit der Voreinstellung von Blender (Vorwärts −Z, Oben Y) nur exportieren. Soll: Meldung über geänderte Achsen.

Blender-Version, Einstellungen und Ergebnis danach hier eintragen. Besonders zu klären ist, ob Blender die Materialnamen ohne beiliegende MTL-Datei anlegt. Falls nicht, entfällt nur die Zuordnung nach einer Umbenennung.

## Grenzen

- Selbstdurchdringungen eines Netzes werden nicht erkannt.
- Gekrümmte Flächen gehen als Dreiecke mit höchstens 2 mm Abweichung hinaus. Eine Variante bleibt ein Netz und wird nicht wieder zum Profilkörper.
- Texturen, Farben und Glättung aus Blender werden nicht übernommen.
- Je Teil 60.000, je Abgabe 120.000 und je Projekt 480.000 Dreiecke. Rückgaben bis 32 MiB.
- Varianten lassen sich nicht erneut abgeben. Dafür dieselbe Datei in Blender weiterbearbeiten.
- Die Prüfung ist geometrisch. Sie ist keine fachliche Freigabe der Form.

## Offene Punkte

- Bau, Tests und Bildprüfung des Arbeitsbereichs im gemeinsamen Lauf.
- Der Eingang für den KI-Agenten (`Plan::blender_json`) ist vorhanden, aber noch nicht an die Eingabezeile angeschlossen.
- Mengen und IFC für eine ausgewählte Variante.
