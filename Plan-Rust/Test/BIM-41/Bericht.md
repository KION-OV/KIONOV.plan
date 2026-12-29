# BIM-41 · Ausbau

**Stand 29. Dezember 2026:** Umgesetzt. Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Prüfbilder sind aufgenommen und angesehen. Eine Abnahme am laufenden Programm steht aus.

Die Sollwerte stehen im [Prüfblatt](Pruefblatt.md). Sie sind von Hand gerechnet und lagen vor dem ersten Programmlauf fest. Das Paket erweitert den Innenausbau aus BIM-17.

## Was neu ist

**Doppel- und Hohlboden.** Zwei Aufbauten mit Installationsraum. Die Aufbauhöhe lässt sich einstellen, der Hohlraum passt sich an. Ist die Höhe zu klein, nennt die Meldung die kleinste mögliche.

**Abgehängte Decke.** Die Unterkante lässt sich als Höhe über dem Fußboden angeben. Boden und Decke können ein Feldraster tragen. Es liegt mittig, damit die Randfelder möglichst breit sind. Das Programm zählt ganze Felder und Randfelder.

**Revisionsöffnungen.** Sie sitzen in Boden oder Decke. Mit Raster wird ein ganzes Feld herausnehmbar. Eine Öffnung muss vollständig in der Fläche liegen und darf keine andere überdecken. Passt sie nach einem Umbau nicht mehr, bleibt sie erhalten und wird gemeldet.

**Wandfliesen.** Eine Wandbekleidung kann eine eigene Höhe haben. Sie steht dann auf dem fertigen Fußboden. Türen und Fenster zählen nur so weit als Abzug, wie sie in die Höhe der Fliesen reichen.

**Sockelleiste.** Sie läuft an allen oder an gewählten Wänden eines Raums. Türen und bodentiefe Fenster unterbrechen sie. Steht eine Bekleidung an der Wand, sitzt die Leiste davor.

**Höhen und Barrierefreiheit.** Lichte Raumhöhe, Stufe an der Tür und lichte Durchgangshöhe folgen dem Aufbau. Das Fenster „Innenausbau“ nennt jede Stufe mit Maß und Abhilfe. Die Prüfung der Türhöhen in „Barrierefreiheit“ rechnet mit dem höheren Fußboden an der Tür. Die Suche nach stufenlosen Wegen nutzte die Fußbodenhöhe schon vorher.

## Bedienung

Rechtsklick in einen Raum, „Innenausbau …“. Der angeklickte Punkt ist auch der Ort für eine neue Revisionsöffnung. Der KI-Agent hat den Fachauftrag „Innenausbau“. Hand und Agent nutzen dieselbe Fachoperation, jede Änderung ist ein Schritt für Strg+Z.

## Mengen und IFC

Jede Zeile hat eine dauerhafte Kennung, eine Menge, eine Einheit und den Baustoff. „A-03/2“ ist die zweite Schicht des Bauteils A-03, „A-03/F“ zählt seine Felder und „A-03/R“ seine Revisionsöffnungen. Sockelleisten zählen in Metern, Flächen in Quadratmetern, Felder und Öffnungen als Stück.

Im IFC-Export steht jedes Bauteil als `IfcCovering` mit einem Körper je Schicht. Wo ein Raum einen eigenen Fußboden hat, entfällt dort die allgemeine Fußbodenzone der Geschossplatte.

## Abnahme

| Fall | Sollwert |
|---|---|
| Büroraum 6,00 × 5,00 m, Hohlboden 110 mm, Decke auf 2,60 m | 30,00 m², lichte Höhe 2,600 m |
| Hohlboden 160 mm | lichte Höhe 2,550 m, 50 mm Stufe, 2,010 m Durchgang |
| Hohlboden 50 mm | wird abgewiesen, mindestens 70 mm |
| Rasterdecke 625 × 625 mm | 64 ganze Felder, 16 Randfelder |
| Doppelboden 600 × 600 mm | 70 ganze Platten, 20 Randplatten |
| Sockelleiste | 21,00 m, nach dem Verbreitern der Tür 20,80 m, nach der Rücknahme 21,00 m |
| Fliesen 2,00 m und 2,50 m hoch | 42,00 m² und 52,90 m² |

Alle Fälle stehen in `src/ausbau/tests/ausbau41.rs`, dazu Speichern und erneutes Öffnen, alte Projektdateien, der Fachauftrag und der IFC-Export. Für die Fensterprobe sind vier Bilder vorbereitet (`src/fensterprobe/ausbaubild.rs`).

## Grenzen

- Die Aufbauten sind Beispiele ohne Herstellerbezug. Tragfähigkeit, Brand- und Schallschutz sind nicht enthalten.
- An einer Wandfläche ist nur eine Bekleidung möglich. Fliesen auf einer Vorsatzschale brauchen einen eigenen Aufbau.
- Felder sind Grundrissmaße ohne Fugenbreite, Randwinkel und Verschnitt.
- Im Schnitt erscheinen die Fugen des Rasters, eine Revisionsöffnung ist dort nicht eigens gekennzeichnet.
- Im IFC-Export fehlen die Fensterlaibungen. Feldraster und Revisionsöffnungen stehen dort als Anzahl.
- Ohne eigenen Fußbodenaufbau auf der anderen Seite einer Tür gilt dort die Fußbodenhöhe des Geschosses.
