# KI-15 und KI-16 · Wiedereinstieg am 1. Januar 2027

## Ausführen

Aus `Plan-Rust` mit dem bereits gebauten Programm und der eingerichteten lokalen PLAN-KI. Genügend freien Speicher für das Modell vorsehen. Keine Konten, externen Dienste oder echten Projekte verwenden.

```powershell
.\target\debug\kionov-plan.exe --fensterprobe=2560-100 --werkplanprobe --sprachfolgeprobe
```

Der Aufruf legt zwei synthetische Projekte im Speicher an. Eingaben gehen über `Plan::agent_senden`. Das Programm wartet jeweils auf die echte Antwort und prüft Modell, Blätter und Verlauf. Erst nach der Vorschau simuliert die Probe die menschliche Annahme. Bei der ersten verletzten Bedingung bricht sie ab. Nur Rückgabe 0 belegt die ganze Folge. Bilder unter `Test/Fenster/0.10.0/2560-100/Sprache-*.png` anhand des Zeitstempels zuordnen. Ohne `--sprachfolgeprobe` läuft die bisherige Werkplanprobe ohne Modell.

## Prüfsätze und erwartetes Verhalten

1. „Das Büro links wird unser Besprechungsraum. Nimm dafür den Bodenaufbau, den ich gerade ausgewählt habe, und zieh die betroffenen Pläne mit.“ Zwei gleich benannte Büros, kein gewählter Aufbau. Nur den Aufbau erfragen. Linken Raum, Namen und Planauftrag behalten. Vor der Antwort darf keine Teiländerung vorliegen.
2. „Nimm bitte FB-01.“ Die Katalogkennung wird lokal aufgelöst. Die Mappe muss Boden und Raumnamen zusammen mit den betroffenen Plänen zeigen. „Was ändert sich an Kosten und Technik?“ muss dieselbe Auswahl erhalten. Fehlende Preise und die fehlende Zuordnung einer Fußbodenheizung offen zeigen. Nach ausdrücklicher Annahme muss rechts alles unverändert sein. Einmal rückgängig machen.
3. „Ändere bei der Fußbodenheizung BH-03 den Verlegeabstand auf 12 cm. Führe den Heizungsplan nach.“ Im HEI-03-Beispiel gibt es zwei Heizflächen und einen bestehenden Plan. Die zulässige Bodentemperatur für den Aufenthaltsraum fehlt absichtlich. Rohrführung und Plan vergleichen, BH-04 unverändert lassen. Eine manuelle Änderung des Planindex auf B muss die alte Annahme sperren. Auf dem neuen Stand prüfen, gemeinsam annehmen, einmal zurücknehmen. Modell und Planbuch müssen wieder dem manuellen Stand entsprechen. Den Sprung von BH-03 zur Eingabemaske prüfen.

## Stand und nächste Schritte

Der Programmeinstieg mit Qwen3.5-9B-Q4_K_M hat beim ersten Bürosatz nach 6,76 s Start und 38,81 s Zuordnung fälschlich `raumtypen` gewählt. Er fragte noch einmal nach dem bereits genannten Namen. Die Probe stoppte vor jeder Änderung. Im daraufhin erfolgreich gebauten Stand bestimmt das Modell zuerst die Auftragsart und erst dann deren Angaben. Die bisherige technische Abnahme mit vorbereiteten Fachoperationen steht im [Bericht](Bericht.md).

Die letzte Zuordnung mit geändertem Schema, die anschließende Kostenfrage und die Heizungsfolge sind noch nicht als vollständiger Ablauf belegt. Zuerst die obige Probe mit dem vorhandenen Programm ausführen.

- Fachwahl und Eingabe in `src/rahmen/agent/fach/zuordnung.rs` und `folge.rs` prüfen. Bei unklarer Zuordnung die Auswahl erfragen. Weder Boden noch Maße ergänzen. Für die eigentliche Ausführung gelten die vorhandenen Fachaufträge.
- Erst nach der Sprachprobe weitere Formulierungen und den Fall mit bereits im Ausbauwerkzeug gewähltem Boden prüfen. Auch die frühere reine Planreifefrage und den Geschossbezug mit dem geänderten Schema erneut prüfen.
- Bei Fehlern nach der Zuordnung in `src/rahmen/agent/fach/sprachprobe.rs` die erste unerfüllte Bedingung suchen. Die Auswahl liegt in `mappe.rs`, der gemeinsame Vergleich in `src/agentenlauf/folge.rs`. Eigene Berechnungen und fachliche Freigaben bleiben getrennt. Nur synchron vollständig rücknehmbare Folgen dürfen in eine gemeinsame Änderung.
