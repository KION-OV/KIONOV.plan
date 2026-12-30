# STR-06 · Imperfektionen im Tragwerksprobelauf

30. Dezember 2026 · synthetische Referenzen

Im Ergebnis den Bezugsfall auswählen. In den Annahmen zwei vorzeichenbehaftete Amplituden in mm, einen gemeinsamen Lastfaktor λ und die Quelle festlegen. Der [Vergleich](../../Tragwerk/src/lauf/vertiefung.rs) verwendet die erste positive Eigenform des Ausgangsnetzes. Die maximale Translation ist auf eins normiert. PLAN zeigt Ort, Richtung, zusätzlichen Weg und Gesamtauslenkung. Ab λ ≥ αcr bleibt der Weg gesperrt.

## Lokale Gegenrechnung

- [Eulerstab](../../Tragwerk/src/knicklast/tests.rs), beidseitig gelenkig, L = 4 m, E = 210 GPa, quadratisch 20 × 20 cm, P = 2.000 kN. Mit I = 0,2⁴/12 m⁴ ergibt sich αcr = π²EI/(PL²) = 8,635904. Das Maximum liegt in Stabmitte. Bei λ = 0,75 αcr liefert e = e₀/(1−λ/αcr) für −1 und +3 mm die Sollwerte −4 und +12 mm. Der Test prüft auch die Lastumkehr. Grundlage für den sinusförmigen Vergleich ist [Column amplification, Clemson University](https://cecas.clemson.edu/~lonny/wp-content/uploads/2026/10/column_amplification-v2.4.pdf#page=1).
- [Referenzhaus](../../Tragwerk/tests/plan_netz.rs), G, αcr = 111,87368. Bei halber Verzweigungslast ergeben −2 und +4 mm die Werte −4 und +8 mm. Bei λ = 0 ist der Zusatzweg null. Am kritischen Wert erfolgt keine Vergrößerung. Im PLAN-Test werden die Eingaben gespeichert, wieder geöffnet und zurückgenommen.

Der ideale Lastfaktor bleibt bei beiden Ansätzen gleich. Die Projektion setzt kleine Auslenkungen und proportionale Lasten voraus. Eine geometrisch nichtlineare Traglastrechnung, eine Konvergenzprüfung des Eigenwerts und die unabhängige fachliche Freigabe bleiben offen.
