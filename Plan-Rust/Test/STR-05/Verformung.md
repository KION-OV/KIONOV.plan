# STR-05 · Verformung und Reaktionen

Stand 30. Dezember 2026 · Status: in Prüfung

## Was das Paket leistet

Das Fenster **Stabmodell aus Stützen und Trägern** zeigt für jede Stütze und jeden Träger den Verlauf von Normalkraft, Querkraft, Moment und Verformung. Der größte Wert steht mit seiner Stelle dabei, der Mauszeiger liest jede andere Stelle ab. Darunter stehen die Auflagerkräfte und ihre Summe neben der Summe der Lasten.

Wählbar sind vier Fälle: G, Q, G + Q und 1,35 G + 1,5 Q. Verformung und Auflagerkräfte liest man üblicherweise bei G + Q, die Nachweise nutzen den letzten Fall.

## Gleichgewicht

Der Löser prüft sein Gleichgewicht selbst. Zusätzlich bildet PLAN die Summen neu, aus den Lasten des Modells und den einzelnen Auflagerkräften. Weichen sie um mehr als 0,1 % ab, gibt es kein Ergebnis, sondern eine Meldung.

## Übergabe an die Nachweise

- **Träger** gehen Feld für Feld mit Lasten und Endmomenten in den Überschlag aus LIVE-05. Vorher vergleicht PLAN, ob daraus derselbe Verlauf entsteht wie im Rechenkern. Sonst bleibt der Nachweis offen.
- **Stützen aus Stahlbeton** gehen mit Normalkraft und Biegung in den vorhandenen Überschlag für Druckglieder.
- **Stützen aus Holz und Stahl** mit Biegung über 0,5 kNm bleiben offen. Dafür enthält der Überschlag keinen Nachweis.

Enthält das Projekt eigene Angaben zum Stabmodell, meldet auch die laufende Mitrechnung ein bewegliches System oder eine Auslastung über 100 %.

## Überholte Ergebnisse

Jedes Ergebnis gehört zu einem Projektstand. Nach einer Änderung rechnet PLAN im Hintergrund neu. Bis dahin bleiben die alten Werte grau stehen, darüber steht **Überholt**.

## Grenzen

- Beton rechnet ohne Risse und ohne Kriechen. Die wirkliche Durchbiegung ist größer.
- Normalkraft, Torsion und Biegung zur Seite stehen bei Trägern als Hinweis und nicht im Nachweis.
- Bei durchlaufenden Betonträgern gilt für die Schlankheit der ungünstige Beiwert des Einfeldträgers.
- Ein Kragträger mit nur einem Auflager hat Schnittgrößen, aber keinen Nachweis.
- Hält die Decke das Geschoss nicht, bleibt der Nachweis der Stützen offen. Das seitliche Ausknicken gehört zu STR-06.
- Q wirkt überall zugleich. Ungünstige Teilflächen sind nicht untersucht.
- **Deckenlast neben Auflagern.** Der Überschlag der Decke rechnet mit starren Auflagern in einem festen Raster. Neben einer Stütze entsteht dabei eine nach oben gerichtete Kraft auf den Träger, im Referenzbüro bei 0,50 m. Die Summe stimmt, das Feldmoment kann aber zu klein sein. Die Querkraft zeigt den Sprung, einen eigenen Hinweis gibt es noch nicht. Ein Hinweis beim Träger und eine Glättung im Überschlag von LIVE-05 bleiben offen.
- Alle Werte beruhen auf Startannahmen und sind kein Nachweis.

## Prüfstand

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und lagen vor dem ersten Lauf fest.

| Prüfung | Soll | Erlaubte Abweichung | Stand |
| --- | --- | --- | --- |
| Einfeldträger, Moment in Feldmitte | 180,0 kNm | 0,000001 kNm | bestanden |
| Einfeldträger, Durchbiegung | 6,968 mm | 0,001 mm | bestanden |
| Träger über zwei Felder, Mittelauflager | 125,0 kN | 0,01 kN | bestanden |
| Rahmen, Verschiebung der Ecken | 2,94 mm | 1 % | bestanden |
| Rahmen, Momente an Fuß und Ecke | 21,02 und 18,98 kNm | 1 % | bestanden |
| Rahmen, Summe der Reaktionen gegen 20 kN | −20,0 kN | 0,000001 kN | bestanden |
| Rahmen unter Gleichlast, Ecke und Riegelmitte | 47,19 und 132,8 kNm | 1 % | bestanden |
| Referenzbüro, Zuwachs je Auflager bei 40 kN | 20,0 kN | 0,02 kN | bestanden |
| Referenzbüro, Zuwachs des Moments | 60,0 kNm | 0,06 kNm | bestanden |
| Referenzbüro, Zuwachs der Durchbiegung | 1,858 mm | 0,019 mm | bestanden |
| Altes Ergebnis nach einer Änderung | als überholt erkannt | | bestanden |

Die Tests stehen in `Tragwerk/src/stabmodell/tests.rs` und `src/stabmodell/tests.rs`. Umfang des Laufs, Prüfbilder und offene Prüfungen stehen im [Bericht zu STR-02](../STR-02/Stabmodell.md#prüfstand).
