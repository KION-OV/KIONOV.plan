# AUF-15 · Vom Scan zum editierbaren Bauteil

Stand 30. Dezember 2026 · synthetische Daten

Im Scan zuerst die Flächen bestimmen, fehlende Flächen über **Drei Punkte** und **Fläche ergänzen** in derselben Prüfmenge hinzufügen, dann unter **Bauteile** suchen und vormerken. Den Befund auswählen, die fehlenden Angaben ergänzen und mit **Prüfen** die Vorschau ansehen. **Bestätigen** übernimmt die Änderung in einem Schritt. **Verwerfen** verlangt einen Grund. Vor dem erneuten Öffnen eines Befunds die verknüpften Teile entfernen oder die Übernahme zurücknehmen.

| Befund | Fachentscheidung und Ergebnis |
| --- | --- |
| Rechteckige oder runde Stütze, rechteckiger Unterzug | Typ auswählen. Der gemessene Querschnitt bleibt mit der editierbaren Stütze oder dem Träger vergleichbar. |
| Gerader Lauf mit oberem Podest | Geschosspaar, Öffnungsrand und Überdeckung prüfen. Bei mehr als 20 mm Abweichung der Stufenhöhen bleibt die Übernahme offen. Das obere Podest liegt auf der Zielplatte. |
| Zwei Dachflächen | Traufen und First stammen aus den beobachteten Kanten. Stärke eingeben. Nur ein geometrisch passendes Satteldach wird zum Dachkörper. Einzelne Schrägen nachmessen. |
| Senkrechte Front | Erst die Person ordnet die Nutzung zu. Heizkörper als Heizfläche im eindeutigen Raum anlegen und Leistungsdaten ergänzen. Für Waschtisch, WC oder Dusche Tiefe und Seite angeben. Anschlüsse bleiben offen. |
| Gerades Rohr | Als Bestand bestätigen oder Medium, Strang, DN, Außenmaß und Richtung prüfen. Nur sichtbare Stücke werden Netzstrecken mit offenen Enden. Verdeckungen, Bögen und Abzweige bleiben zu klären. |

Die [Suche](../../Aufmasskern/src/kandidaten/flaechenbau.rs) verwendet die Messflächen und ihre Punktnummern. Die [Übernahme](../../src/laserscan/kandidaten/uebernahme.rs) behält Scanprüfsumme, Bezug und Befund. Messung, Ableitung und Annahme bleiben getrennt. Die Unsicherheit pro Maß beschreibt die Passung der Punkte. Geräte- und Registrierfehler sind darin nicht enthalten.

## Prüfstand

Elf [Kerntests](../../Aufmasskern/src/kandidaten/tests.rs), elf App-Tests zum Scan und acht zur [Bestandsprüfung](../../src/bestandspruefung/tests/bauteile.rs) bestanden. Geprüft sind auch Vorschau, Rücknahme, Wiederholung und Wiederöffnen der KPLAN-Datei. Die [App-Prüfung](../../src/laserscan/kandidaten/tests.rs) verwendet einen synthetischen Technikraum und ein Wohnhaus mit einzeln bestimmten Messflächen. Die automatische Flächensuche an echten Treppen, Dächern und Fronten sowie eine unabhängige fachliche Prüfung stehen aus. Es wurden keine echten Scans verwendet.
