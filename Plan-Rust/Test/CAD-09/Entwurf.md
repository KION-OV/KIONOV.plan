# CAD-09 · Schacht durch zwei Platten

## Davor und danach

Bei einer Sanierung muss ein schräger Schacht durch zwei Geschossdecken geführt werden. Die Planerin zeichnet seine Kontur einmal und prüft vor der Übernahme, wo genau sie beide Geschosse schneidet. Beim Nachführen einer Außenkante sollen beide Aussparungen richtig bleiben. Eine reine Verschiebung der Kamera ändert keine Maße.

Die Funktion **Körper verschneiden** ist über die Suche und bei den Profilkörpern erreichbar. Der Mittelpunkt des Arbeitsbereichs bleibt eine große Zeichnung. In der 3D-Ansicht und im maßstäblichen horizontalen Schnitt sieht man dieselben Grenzen. Das Zielmaterial erscheint in Petrol, der Werkzeugkörper in einer zurückhaltenden Kontrastfarbe. Anzeigen für vorher, nachher und Werkzeug helfen, schwer erkennbare Durchdringungen aufzulösen. Schnittlage, Höhenlage und Namen müssen ablesbar sein.

## Entscheidungen

1. Einen oder mehrere Zielkörper wählen, dazu das Werkzeug. Benannte Kennungen und Geschossbezug zeigen. Auswahl und aktuelle Revision halten die Eingaben fest.
2. **Abziehen**, **Vereinigen** oder **Schnittmenge** wählen. Das Bild und die je Bauteil aufgeführten Volumina zeigen sofort, welche Form übrig bleibt. Leere Ergebnisse, reine Berührungen oder fachlich ungeklärte Anschlüsse sind erkennbar.
3. Die Lage korrigieren oder den Auftrag verwerfen. Ein eindeutig formulierter Auftrag darf dasselbe Ergebnis vorbereiten. Die verbindliche Änderung läuft bei beiden Wegen durch dieselbe Prüfung.
4. Eine Übernahme speichert die Verknüpfungen. Ausgangskörper bleiben bearbeitbar. Geänderte Konturen lösen eine Neuberechnung vor der Freigabe aus. Rücknahme stellt den vorherigen Gesamtzustand wieder her.

## Grenzen und Gegenprobe

Die erste geometrisch prüfbare Klasse sind ebene Begrenzungen aus geraden, auch schräg extrudierten Profilen. Kreisbögen, Splines und Rotation brauchen eigene gekrümmte Schnittkurven. Solange diese fehlen, dürfen sie nicht als exakte ebene Flächen in die Verschneidung gelangen. Eine entartete oder offene Hülle darf nicht als gültiges Ergebnis erscheinen.

Die Tests vergleichen Volumen und Oberfläche eines schrägen Schachts an zwei Höhen. Hinzu kommen Fläche an Fläche, Kante an Kante, Punkte, millimeterkleine Änderungen, Löcher, umgekehrte Umlaufrichtungen und große Koordinaten. Alle freien Kanten müssen auch nach einem erneuten Projektstart geschlossen sein. Die Referenzen der erhaltenen Flächen sind zu prüfen. Die Darstellung folgt dem KIONOV-Standard einschließlich der schmalen Breiten.
