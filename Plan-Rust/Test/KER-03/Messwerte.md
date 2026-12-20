# KER-03 · Projektdatei und parametrische Änderungen

Synthetische Büroparkmodelle aus Test/Campus. Jeder Wert beschreibt einen lokalen Durchlauf in Millisekunden. Die Migrationszeit umfasst auch das Lesen des JSON-Projekts und die Prüfung vor dem Speichern. Das inkrementelle Speichern prüft weiterhin den vollständigen Stand.

| Modell | Objekte | JSON in Byte | KPLAN in Byte | Migration | Öffnen im Editor | Modelländerung | Speichern | Objektzeilen | Erneut laden | Ergebnis |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| klein (`Bueropark-klein-02.kplan`, lokal) | 688 | 316559 | 229376 | 22,48 | 6,94 | 7,07 | 16,42 | 1 | 6,35 | Bestanden |
| mittel (`Bueropark-mittel-01.kplan`, lokal) | 10176 | 2013688 | 3272704 | 219,33 | 101,07 | 111,67 | 190,57 | 1 | 90,08 | Bestanden |
| gross (`Bueropark-gross-02.kplan`, lokal) | 54144 | 10954365 | 17723392 | 972,9 | 587,72 | 662,41 | 1183,67 | 1 | 543,4 | Bestanden |
| xxl (`Bueropark-xxl-02.kplan`, lokal) | 107904 | 21970397 | 35532800 | 2239,83 | 1267,0 | 1339,4 | 2068,9 | 1 | 1204,65 | Bestanden |

Geprüft werden alle Geschosse, Projektinformationen, Kennungen und die Rückkehr zum Format 1. Das letzte waagerechte Fenster der aktiven Ebene wird um 125 mm entlang seiner Wand versetzt. Der Plan prüft die Änderung und nimmt sie anschließend zurück. Veraltete Transaktionen und Schreibzugriffe müssen scheitern. Die dritte Dateirevision muss das ursprüngliche Modell enthalten. Erneutes Speichern ohne Änderung darf keine Objektzeile schreiben.

Prüfwerte, Revisionen und etwaige Fehler (`Messwerte.json`, lokal)
