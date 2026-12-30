# STR-03 · Netzkonvergenz

30. Dezember 2026 · synthetische Referenzen

Im Tragwerksprobelauf Kontrollnetz und lokale Verfeinerung einschalten. Relative Toleranz, absolute Toleranzen für jede Einheit, Quelle, Begründung und Aufwand festlegen. Der [Fachdialog](../../src/tragwerkslauf/fenster/pruefwerte.rs) zeigt je Netzpaar Prüfungen, Überschreitungen, offene Bereiche und örtliche Spitzen. Bericht und Eingaben lassen sich kopieren. Zwei vollständig geprüfte, tatsächlich verfeinerte Paare in Folge müssen die Ziele erreichen.

## Lokale Prüfung

- [Sinusplatte](../../Tragwerk/src/bauwerkslauf/schnitte/tests.rs) mit gelenkigen Rändern, Seite 6 m, Dicke 0,4 m, E = 30 GPa, ν = 0,2 und sinusförmiger Last in beiden Achsen mit Spitze 10 kN/m². Mit k = π/6, D = Et³/[12(1−ν²)] und S = 5Et/[12(1+ν)] beträgt der Sollweg in der Mitte 10/(4Dk⁴) + 10/(2Sk²) = 0,203948 mm. Für 8 und 20 Unterteilungen ergaben sich 0,191804 und 0,202206 mm. Bei 20 Unterteilungen liegen Querkraft und Moment im Schnitt bei 1,5 m jeweils innerhalb der im Test gewählten 5 %.
- [Referenzhaus](../../Tragwerk/tests/plan_netz.rs) mit zwölf Fällen und vier aus dem Altvergleich ausgeschlossenen freien Körpern. Keine Abweichung bei den gespeicherten Verschiebungen. Bei 1 % plus 0,001 mm beziehungsweise 0,01 in den Krafteinheiten bleiben von 141 auf 535 und weiter auf 1.672 Knoten 119.706 und 410.616 Feldüberschreitungen. Im zweiten Paar ist ein Vergleich unentschieden. Die **Konvergenz bleibt offen**.
- Die alte Bestätigung reicht nach Änderung der Ziele nicht aus. Das [Projekt](../../src/tragwerkslauf/tests.rs) behält die Eingaben beim Wiederöffnen. Rücknahme und Entwertung nach einer Änderung sind geprüft.

Die Werte sind Regressionsziele. Für ein konkretes Bauwerk fehlen die fachlich begründeten Toleranzen und die unabhängige Prüfung.
