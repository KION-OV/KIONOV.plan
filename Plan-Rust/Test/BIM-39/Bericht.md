# BIM-39 · Türen, Tore und Trennwandsysteme

**Stand 29. Dezember 2026:** Umgesetzt. Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Prüfbilder sind aufgenommen und angesehen. Eine Abnahme am laufenden Programm steht aus.

Die Sollwerte stehen im [Prüfblatt](Pruefblatt.md). Sie sind von Hand gerechnet und lagen vor dem ersten Programmlauf fest.

## Was neu ist

**Tore.** Sektional-, Roll- und Schwingtor sind Bauarten der vorhandenen Öffnung. Jedes Tor kennt den Raum, den es über dem Sturz, neben der Öffnung und in der Tiefe braucht. Das Programm vergleicht ihn mit dem Raum im Modell. Reicht er nicht, steht dort das vorhandene und das gebrauchte Maß und was hilft, zum Beispiel die größte mögliche Torhöhe. Eine abgehängte Decke zählt mit.

**Innentüren.** Pendeltür, Falttür und Schiebetür in der Wand haben eigene Symbole im Grundriss. Bei der Schiebetür in der Wand prüft das Programm, ob Wandlänge und Wanddicke für die Tasche reichen.

**Glastrennwand.** Eine Wand bekommt ein Raster aus Pfosten, Riegeln und Glasfeldern. Das Raster richtet sich nach den Türen in der Wand. Grundriss, Schnitt, 3D, Mengen und IFC lesen dieselbe Teilung.

**Angaben mit Quelle.** Beschlag, Schließung, Feuer-, Rauch- und Schallschutz, Antrieb und Verglasung bestehen aus Wert und Quelle. Ohne Quelle nimmt das Programm nichts an. Fehlt eine Angabe, steht „offen“ in der Liste.

**Tür- und Fensterliste.** Sie nennt Bauart, Rohbau- und Lichtmaß, Anschlag, Beschlag, Schutz und Hinweise. Die Liste entsteht bei jeder Änderung neu aus dem Modell.

## Bedienung

Tore und Türen setzt das vorhandene Türwerkzeug. Die Angaben stehen in den Eigenschaften der Tür. Eine Glastrennwand entsteht über das Kontextmenü der Wand. Der KI-Agent hat dafür die Fachaufträge „Türen und Tore“ und „Glastrennwände“. Hand und Agent nutzen dieselbe Fachoperation, jede Änderung ist ein Schritt für Strg+Z.

## Abnahme

| Fall | Sollwert | Test |
|---|---|---|
| Sektionaltor, Sturz zu niedrig | 0,12 m vorhanden, 0,20 m gebraucht, 8 cm fehlen, höchstens 2,30 m Torhöhe | `tuer/tests.rs` |
| Tor mit 2,30 m Höhe | keine Meldung | `tuer/tests.rs` |
| Tor mit 3,40 m Breite | je Seite fehlen 5 cm | `tuer/tests.rs` |
| Glastrennwand 6,00 m | 14,285 m² Glas, 21,000 m Pfosten, 11,300 m Riegel | `glaswand/tests.rs` |
| Tür auf 1,20 m verbreitert | 13,865 m² Glas, nach der Rücknahme wieder 14,285 m² | `glaswand/tests.rs` |
| Glastür in der Liste | 920 × 2060 mm licht, nach dem Verbreitern 1120 × 2060 mm | `tuer/tests.rs` |
| Schiebetür in der Wand | 0,855 m gebraucht, 0,3575 m oder 4,7575 m frei | `tuer/tests.rs` |

Die Tests decken auch Speichern und erneutes Öffnen, Rücknahme und die Fachaufträge des Agenten ab. Für die Fensterprobe sind sechs Bilder vorbereitet (`src/fensterprobe/tuerbild.rs`).

## Grenzen

- Der Raumbedarf der drei Torarten ist ein Beispielwert ohne Herstellerbezug und so gekennzeichnet. Für die Ausführung gilt das Datenblatt des Tors.
- Feuer-, Rauch- und Schallschutz sind eingetragene Angaben. Das Programm prüft sie nicht und leitet keinen Nachweis ab.
- Glasflächen und Profillängen sind sichtbare Maße ohne Einstand und Verschnitt.
- Eine Glastrennwand ersetzt den Schichtaufbau der Wand. Tragende Wände und Wände mit Fassade lassen sich nicht umwandeln.
