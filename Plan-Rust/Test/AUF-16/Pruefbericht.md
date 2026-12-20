# AUF-16 · Unabhängige Maßkontrolle

Der Windows-Entwicklungsstand 0.9.8 „Kontrolle-1“ wurde am 13. Dezember 2026 mit **--masskontrolle-test** am synthetischen Wohnhaus geprüft. SHA-256 `35F5E7031A1C6365F0AFE3A8E9BCA18C3D54983628069060D76888AF78C35F72`. Die [unabhängige Python-Auswertung](Pruefen.py) liest die Projektdatenbank (`0.9.8-01/Kontrollen.kplan`, lokal), CSV-Dateien und Prüfberichte. Sie verwendet keine Funktionen des Rust-Kerns.

| Kontrollstand | Messwerte | Ergebnis |
|---|---|---|
| Gebäude (`0.9.8-01/Gebaeude/Kontrolle.md`, lokal) | 1 von 2 im Ziel, P95 27 mm | Gesperrt |
| Anschlussdetail (`0.9.8-01/Detail/Kontrolle.md`, lokal) | 1 von 1, Abweichung 3 mm | Synthetischer Vermerk |
| Tür (`0.9.8-01/Tuer/Kontrolle.md`, lokal) | Differenz 0 mm, Einzelbeleg fehlt | Gesperrt |
| Mit separatem Vermerk (`0.9.8-01/VorOrt/Kontrolle.md`, lokal) | 1 von 1, Differenz 0 mm | Synthetischer Vermerk |
| Tür um 125 mm versetzt (`0.9.8-01/Versetzt/Kontrolle.md`, lokal) | Länge unverändert | Veraltet |
| Rücknahme (`0.9.8-01/Ruecknahme/Kontrolle.md`, lokal) | Ursprüngliche Lage und Belege | Wieder gültiger Übungsstand |
| 19 von 20 am Gebäude (`0.9.8-01/Haus-19/Kontrolle.md`, lokal) und 18 von 20 (`0.9.8-01/Haus-18/Kontrolle.md`, lokal) | P95 20,0 und 20,1 mm | Bestätigung möglich, danach gesperrt |
| 19 von 20 am Detail (`0.9.8-01/Anschluss-19/Kontrolle.md`, lokal) und 18 von 20 (`0.9.8-01/Anschluss-18/Kontrolle.md`, lokal) | P95 5,0 und 5,1 mm | Bestätigung möglich, danach gesperrt |

Die fünf Revisionen schreiben 116, 0, 0, 1 und 1 Zeichnungsobjekte. Zwei Vermerke ändern nur die zusätzlichen Projektdaten. Der Test öffnet jede Revision erneut und vergleicht Dokument, Fachinformationen und Revisionsnummer. Weitere Rust-Tests prüfen die Trennung von Skalierung und Kontrolle, gegenläufige oder doppelte Endpunkte, die Rücknahme, den Namens- und Datumsbezug, die Messunsicherheit und absichtlich beschädigte Originalaufnahmen.

## Optimierter Stand 0.9.8

Erneute Gegenrechnung · Maßkontrolle (`0.9.8-02/Gegenrechnung.json`, lokal) nach **--masskontrolle-test** unter Windows. Geprüfte Programmdatei KIONOV.plan (`../../KIONOV-plan-0.9.8.exe`, lokal) mit SHA-256 `E67975282733CBC950185AFC125C1DBF8CD4B0B37F68C788F0FB51B391C3055A`. Die unabhängige Auswertung lief auch für diesen Stand vollständig durch.

## Aussagekraft

Diese Prüfungen zeigen, wie CAD NG über eine vorgegebene Stichprobe entscheidet. Die Bestätigung einer synthetischen Messreihe sagt nichts über die Güte eines realen Scans aus. Für eine fachliche Abnahme fehlen freigegebene reale Räume, unabhängige Messprotokolle, ein repräsentativer räumlicher Stichprobenplan und eine externe Fachprüfung.

[Bedienweg](Masskontrolle.md) · [Genauigkeit bei Bildern](../AUF-08/Pruefbericht.md)
