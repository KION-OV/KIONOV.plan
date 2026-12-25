# Tragwerk · Herkunft und Umfang

Diese Bibliothek ist der vollständige Quellstand von [KION-OV/struct](https://github.com/KION-OV/struct), Commit `278eefb`, Lizenz AGPL-3.0-only. Bewehrung und Holzwerk aus KIONOV.rebar und KIONOV.timber sind als Module enthalten. Der Code wurde umgezogen, nicht neu geschrieben. Dateinamen und Aufbau sind gleich geblieben, damit sich beide Stände vergleichen lassen.

## Abweichungen zum Umzug

- `src/main.rs` ist jetzt `src/lib.rs`. Die Aufträge der Kommandozeile laufen über das Prüfwerkzeug `tragwerk-pruefung`.
- Das Modell kommt als `Abbild` aus dem Speicher. Das Lesen einer `.kplan` bleibt für das Prüfwerkzeug und die Tests.
- `app/einbau.rs` bettet die Oberfläche in PLAN ein.
- Die 3D-Ansicht ist die von PLAN (`module/ansicht3d`, 0.2.6 statt 0.2.1). Der Gleichungslöser liegt unverändert in `module/gleichungen`.
- `src/lauf.rs` ist die Schnittstelle für den Probelauf in PLAN. Sie nutzt denselben Ablauf wie Arbeitsplatz und Kommandozeile. Der frühere Auszug `Tragwerkskern` ist damit entfallen.
- Nicht übernommen sind Programmsymbol, Website-Texte und Bildschirmfotos der eigenständigen Anwendung.

Bis zur Abnahme bleibt KIONOV.struct unverändert nutzbar und ist die Vergleichsgrundlage.
