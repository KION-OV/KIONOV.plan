# ENT-03 · Handskizzen in PLAN

**Stand 30.12.2026 · in Prüfung.** `--entwurf` → **Handskizze** → Gebäude oder Einzelraum. Freihand schließen oder Foto laden. Vier Ecken im Uhrzeigersinn ab links oben wählen, bei Bedarf Seitenverhältnis vorgeben. Wände vorschlagen oder nachziehen, zwei Punkte und Länge setzen, Annahmen markieren. Unter **Annahmen und Lage** Wand 1 am Bestand ausrichten. Außenkontur fixieren, innen weiterzeichnen oder Raumnamen zur einfachen Teilung eingeben. **Entwurf prüfen** vor der Übernahme. Weitere Ausschnitte einzeln Geschossen zuweisen. Im Projektbrowser unter **Geschosse** die Skizze ausblenden.

## Bildvergleich

Vorher lief `Photo::trace` am ganzen Bild. Nachher liefen `Photo::load`, `linien::detect`, `Sketch::floor`, `insert`, `kern::validate` und `raeume::erkennen` in einer schmalen lokalen Rust-Prüfung. Für die Wiederholungen dienten die von PLAN dekodierten Graubilder als PNG. Ausschnitte sind x/y/Breite/Höhe in der auf höchstens 1440 px verkleinerten Vorlage. Zeiten ab dekodiertem Graubild bis zum editierbaren Doc einschließlich vorgegebener Korrekturen, ohne Bedienzeit, Projektbuch oder 3D. Angaben in Metern sind Entwurfswerte. Keine DXF-Vorgaben.

| Vorlage | Vorher | Ergebnis und Korrekturen | Zeit |
|---|---|---|---|
| Studio 02 · 250/180/1020/760 | Blattrand, keine Öffnung | 4 Außenachsen, 2 Badwände, 2 Türen, 2 Fenster an den sichtbaren Stellen. 2 Räume ohne Möbelwände. 0 topologische Korrekturen. Maßstrecke 950 px für 4,80 m ergibt 662,5 × 4,80 / 950 = 3,35 m Achstiefe. Die angegebenen 3,60 m sind nicht bestätigt. Badtür mit 0,44 m auffällig, alle Breiten prüfen. | 1,30 s |
| Zimmer · ganz | keine Hülle | 8 Ecken mit beiden Versprüngen. 307 px laut Maßleiste 1 m. 2 untere Ecken auf y = 1014 korrigiert, 1 Tür ergänzt. Die beschrifteten 0,80 m lassen keinen Eckabstand. Nur als Test 195 px ≈ 0,64 m eingesetzt. | 0,67 s |
| Chalet · 135/155/430/440 | keine Hülle | Oberer Plan weiterhin zu blass. 4 Eckpunkte von Hand für die äußere Näherung. Unterer Plan, Raumteilung und Öffnungen offen. | 0,06 s |
| Gegenprobe Clark · 245/440/475/700 | keine Hülle | Keine belastbare Hülle. 4 Punkte für den rechten Flügel gesetzt. Hof, übrige Flügel und Öffnungen offen. | 0,10 s |
| Gegenprobe Seehaus · 388/226/590/365 | keine Hülle | Umgang als Wand fehlgedeutet. Vorschlag verworfen, 4 Ecken des Mittelbaus gesetzt. Rundungen, Anbauten und Öffnungen offen. | 0,17 s |

Bei den drei historischen Skizzen dienten frei gewählte Längen von 12, 10 und 12 m ausschließlich zur Prüfung der Übernahme. Die Gegenproben wurden erst nach der ersten Implementierung angesehen.

**Regression.** H1-Bild mit vier Achsen wie bisher, synthetisches L mit sechs Ecken. L mit Innenwand, Fenster und Tür ergibt zwei Räume. Schräger Anbau an umgekehrter Achse ergänzt drei Wände, alle neun bisherigen Objekte bleiben gleich. Innenaufteilung bei fester Kontur ebenfalls mit zwei Räumen geprüft. Das Skizzenfeld wurde separat mit egui typgeprüft. Noch offen sind die vollständigen App-Tests `cargo test --locked -p kionov-plan skizze_l_form_anbau_und_ruecknahme` und `cargo test --locked -p kionov-plan entwurf_hanghaus_skizze_raumprogramm_und_kontrolle`, Stift, Fenstergrößen, 3D, Geschosswechsel, Rücknahme und Wiederöffnen. Schräge Fotokanten, Handschrift und Türsymbole brauchen manuelle Kontrolle.

<details><summary>Originale, Nutzungsrechte und SHA-256</summary>

- [hfrun, Studio 02](https://huggingface.co/datasets/hfrun/floorplan-sketch-to-dxf-samples/resolve/main/inputs/02_hand_drawn_sketch_photo.png) · [CC BY 4.0](https://huggingface.co/datasets/hfrun/floorplan-sketch-to-dxf-samples) · `3d41ca847e39a1584e9cc6a01673b1507393c3c234a6414e1edc074db5a6adcd`
- [CyberThing, BedroomHandDrawnPlan](https://commons.wikimedia.org/wiki/File:BedroomHandDrawnPlan.jpg) · CC BY-SA 3.0 · `e7c27e7b9ab653104edffea3b9c32e5076039370f810134610923a59007d86dc`
- [Joseph Lister, Wellcome Collection, L0035001](https://commons.wikimedia.org/wiki/File:Two_sketches_showing_examples_of_houses,_floor_plans_Wellcome_L0035001.jpg) · CC BY 4.0 · `d4b073218fd856b5c32549dac40c6f573f2f16f9c77d4bec3bef6bae39c07cba`
- [Main and Pine, ca. 1830, Missouri Historical Society](https://commons.wikimedia.org/wiki/File:Sketch_plan_of_house_at_corner_of_Main_and_Pine,_ca._1830.jpg) · unbekannt, Public Domain Mark · `db1e2bf4758336fd35253da08b97776d8133b4496fa43df3cb759ee4b652e4d7`
- [Sketch of Floor Plan Facing a Lake, 1922, Cooper Hewitt](https://commons.wikimedia.org/wiki/File:Drawing,_Sketch_of_Floor_Plan_Facing_a_Lake,_for_Stage_Set,_June_13,_1922_%28CH_18479903%29.jpg) · unbekannt, Public Domain Mark · `ee8f3facdf5f1b1822df48f4ad83618f54f7662b083d21ac9d0662426d697363`

</details>
