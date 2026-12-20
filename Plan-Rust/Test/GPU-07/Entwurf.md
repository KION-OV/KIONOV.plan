# GPU-07 · Verdeckte Tür im 3D-Modell prüfen

Wer im Bestandsmodell an einer Innentür arbeitet, braucht vor allem freie Sicht auf den Einbauort. Im großen 3D-Fenster liegt die Funktion **Schnittbox** bei den räumlichen Werkzeugen. Ein kompakter Bereich zeigt die aktiven Grenzen in den Projektachsen und die Auswahl. Das Gebäude bleibt im Blick. Die normale Zeichenarbeit benötigt keinen zusätzlichen dauerhaften Bereich.

## Sichtbarkeit

Die sechs Seiten der Schnittbox sind einzeln verstellbar. Ziel ist eine schnelle Bewegung mit numerischer Korrektur. Einsetzen, einpassen und zurücksetzen lassen sich jederzeit rückgängig machen, indem man die Sichtbeschränkung abschaltet. Die Box ist eine Ansichtseinstellung. Sie verändert weder Bauteile noch deren Mengen. Beim Drehen sollen dieselben Grenzen in den Projektachsen stehen bleiben.

Eine betroffene Wand lässt sich gezielt aus der Ansicht nehmen oder als transparente Referenz darstellen. Die Bedienung muss zeigen, welche Objekte bei der Auswahl übergangen werden. Die Rückkehr zur unveränderten Ansicht ist mit einem Klick erreichbar. Schnittkanten, Glas und Schattierung sollen die Orientierung unterstützen. Konturen bleiben bei jedem Fenstermaß fein. Die Blickrichtung und der Maßstab bleiben beim Anpassen erhalten.

## Auswahl

Ein Klick muss dem Bauteil gelten, das an dieser Stelle tatsächlich vor dem Zeiger liegt. Das Programm ermittelt die Kennung und berücksichtigt die räumliche Tiefe nach dem Schnitt. Maßgeblich sind die stabilen fachlichen Kennungen. Das Ergebnis ist auch bei mehreren Geschossen einzeln nachvollziehbar. Die spätere Auswahl eines Bauteils darf nicht durch ein Ergebnis aus einer früheren Ansicht ersetzt werden.

Die grafische und die analytische Auswahl werden mit demselben Ausschnitt und denselben Ausblendungen verglichen. Der Eingriff darf keine neue Projektdatei, keinen Eintrag in der Änderungshistorie und keine Berechnung fachlicher Werte erzeugen. Ein Wechsel zu **Grundriss** zeigt die gewählte Tür im richtigen Geschoss. Bleibt die notwendige Gerätefunktion aus, ist der Ersatzpfad erkennbar.

## Test

Im Referenzhaus verdeckt eine Wand eine vorbereitete Tür. Die Messung erfasst das Ausblenden, die Auswahl, die Verschiebung der Schnittbox, die Rückkehr zum vollständigen Modell und die Prüfung im Grundriss. Hinzu kommen schräge Ansichten, Decken vor Öffnungen, ein echtes WGPU-Lesergebnis unter Windows, eine schnelle Folge von Zeigerereignissen und ein Großmodell. Zeiten von GPU-Abfrage, Rückgabe und dem ersten Zeichenaufruf mit Markierung werden getrennt erfasst.
