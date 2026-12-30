# UX-03 · Modell und Auswertung in PLAN

30. Dezember 2026 · Windows x64 · 0.9.9 · lokale Entwicklung auf Basis von `f2905c4b`

Im Projektbaum oder in der Tabelle ein Bauteil auswählen. **Alt+Links** führt zur vorherigen Auswahl zurück. **Strg+Alt+T** schaltet die Tabelle um. **Stand merken** hält die Maße für den Vergleich im geöffneten Projekt fest. Die rechteckige Rohbauöffnung ist kein thermischer Flächenwert.

## Geprüft

- Wohnhaus F13 ist in Grundriss, 3D, Eigenschaften, Baum und Tabelle markiert. Der Schnitt folgt der Schnittlinie. Das Öffnungsdetail sitzt neben dem Modell oder bei wenig Platz in einem verschiebbaren Fenster.
- Beim Umbau wechselt die Auswahl von W42 aus dem EG ins zweite OG. Die Tragrollenliste zeigt die Wand, ohne sie für eine Sammeländerung anzuhaken.
- Im Hotel ist E.19 im Plan und in der Raumliste ausgewählt. Im Büro bleibt der Transmissionsvergleich auf das Gebäude bezogen. Die Fensterprobe nutzt dafür die vorhandenen synthetischen Eingaben.
- T-01 zeigt bei 3,00 m unter G + Q 433,59 kNm und 15,60 mm. Ohne seitliche Halterung erscheinen die Meldung zum beweglichen System und keine Kurven. Der Überschlag ist kein Nachweis.
- Zehn gezielte Tests bestanden. Darunter sind der Tabellenklick, die geschossübergreifende Auswahl und die Rücknahme einer Tragangabe. Bei der Fensterbreite lassen Esc und eine ungültige Zahl Modell und Verlauf unverändert. Eine gültige Eingabe erzeugt genau einen rücknehmbaren Schritt.

## Fensterprobe

`kionov-plan.exe --cae-probe --fensterprobe=2560-100` erzeugt sieben native Bilder unter `target/CAE/0.9.9/2560-100`. Mit `--cae-kurz` entstehen die beiden Wohnhausbilder. Geprüft wurden zusätzlich 720, 1024, 1280, 1440 und 3440 bei 100 % sowie 3840 × 2160 mit `3072-125`, `2560-150` und `1920-200`. Die sieben WQHD-Bilder wurden nach der Eingabekorrektur erneut erzeugt.

Offen bleiben ein physischer Monitorwechsel mit unterschiedlichen Skalierungen, Bedienrunden an den abgelösten Fenstern und der vollständige Regressionstest. Die neue Bauphysik-Engine und ihre Formulare sind ein separater Arbeitsstrang.
