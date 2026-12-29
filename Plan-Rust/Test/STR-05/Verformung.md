# STR-05 · Verformung und Reaktionen

Stand 29. Dezember 2026 · Status: in Prüfung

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
- Alle Werte beruhen auf Startannahmen und sind kein Nachweis.

## Prüfstand

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md) und lagen vor dem ersten Lauf fest.

@@STR05@@
