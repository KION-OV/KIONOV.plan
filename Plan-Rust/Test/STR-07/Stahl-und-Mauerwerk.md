# STR-07 · Dimensionierung für Stahl und Mauerwerk

Stand 25. Dezember 2026 · Paket STR-07, Teil Stahl und Mauerwerk · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 auf dem gemeinsamen Zweig aller Bemessungspakete geprüft (nicht optimierter Bau). Bibliothek Tragwerk 402 Tests bestanden, 13 übersprungen. Bewehrung 130 bestanden, 9 übersprungen. Kein Fehler, die Typprüfung des ganzen Programms ist fehlerfrei. Die erwarteten Werte in den Tests sind damit bestätigt. Die Oberfläche wurde nicht am Bildschirm geprüft.

**Danach geändert:** Profildrehung und Platz für den Stützenfuß im Fachstand (`de22df0`). Die Typprüfung mit Tests ist für diese Änderung fehlerfrei und ohne Warnungen, sie lief vor der Übernahme des Sammelzweigs `e32475c`. Die sieben neuen Tests sowie die erweiterten Tests zur Übernahme aus PLAN und zur 3D-Kontur sind noch nicht gelaufen. Auch der zusammengeführte Stand ist noch nicht gebaut. Beides übernimmt die Koordination in der nächsten Runde.

## Was die Suche tut

Der Bemessungslauf fragt für jedes tragende Bauteil nach einem Vorschlag. Für Stahl und Mauerwerk geht die Suche die Kandidaten in fester Reihenfolge durch und rechnet jeden mit dem Nachweis, den es im Tragwerksteil schon gibt. Sie nimmt den ersten Kandidaten, der ausreicht und keine offenen Punkte hat. Reicht keiner aus, nennt sie den besten und seine Ausnutzung. Es gibt keine neuen Rechenverfahren.

Knicklängen, Beiwerte, Feuerwiderstand, Grenzwerte und Belege stammen aus dem Fachstand des Bauteils. Fehlt etwas, steht es unter `offen`, und der Vorschlag lässt sich nicht annehmen.

| Bauteil | Nachweis | Gesucht wird | Suchbereich |
| --- | --- | --- | --- |
| Träger, Stützen, Verbände aus Walzprofilen | 6, dazu 12 Brand und 22 Blechträger | Profil | IPE 80 bis 600, HE 100 bis 1000 A und B |
| Rohre, Kästen, geschweißte Träger | 6, dazu 12 und 22 | Profil | Profile gleicher Form und gleichen Werkstoffs im Modell |
| Stützenfuß | 26 | Plattendicke, Ankerbolzen | HPM L 16 bis 39, Platte 6 bis 80 mm |
| Stahlanschluss | 16 | Dicke des Anschlussblechs, Kehlnaht | Blech 5 bis 40 mm, a = 3 bis 14 mm |
| Kaltprofil | 30 | Profil | Profile gleicher Form und gleichen Werkstoffs im Modell |
| Aluminium | 17 | Profil | Profile gleicher Form und gleichen Werkstoffs im Modell |
| Verbundträger | 14 | Dübel je Trägerhälfte | 2 bis zur vollen Verdübelung |
| Mauerwerkswand und Pfeiler | 13 | Dicke, Stein, Mörtel | im Mauerwerksnachweis belegte Kombinationen |

Ein IPE bleibt ein IPE, ein HE-Profil bleibt in den Reihen A und B. Ein Walzprofil mit anderen Maßen sucht in allen Reihen.

### Reihenfolge an einem Stab

Stützenfuß und Anschlüsse kommen erst an die Reihe, wenn das Profil ausreicht, sich nicht ändert und für den aktuellen Lauf bestätigt ist. Vorher wären ihre Maße hinfällig. Der Bemessungslauf ordnet Vorher-Werte über die Nachweisnummer zu. Deshalb wechselt sie innerhalb eines Laufs nicht.

### Schnittgrößen bei geändertem Querschnitt

Die Schnittgrößen stammen aus dem bestätigten Lauf. Das gilt so:

- **Stahl und Mauerwerk:** Kräfte und Momente des Laufs bleiben, der Querschnitt wechselt. Die Durchbiegung gegen die Stabsehne wird mit dem Verhältnis der Trägheitsmomente umgerechnet. Bei jedem anderen Bezug bleibt sie offen, bis das Gebäude neu gerechnet ist.
- **Aluminium und Kaltprofile:** Eine Kopie des Netzes rechnet mit der neuen Steifigkeit neu, weil diese Nachweise die Steifigkeit mit dem Lauf vergleichen. Das Eigengewicht bleibt das bisherige.
- **Danach:** Nach jeder Annahme muss das Gebäude neu gerechnet werden. Der Hinweis steht bei jedem Vorschlag.

## Handrechnungen

### IPE unter Gleichlast

Einfeldträger 6 m, S355, Gabellager, Last im Schubmittelpunkt, g = 10 kN/m, γG = 1,35, γM1 = 1,1, Durchbiegung L/300 = 20 mm.

M = 1,35 · 10 · 6² / 8 = 60,75 kNm

| | IPE 270 | IPE 300 |
| --- | ---: | ---: |
| Ncr,z | 241,73 kN | 347,61 kN |
| Mcr mit C1 = 1,127 | 72,05 kNm | 101,49 kNm |
| Wpl,y | 484,0 cm³ | 628,4 cm³ |
| λ̄LT = √(Wpl fy / Mcr) | 1,544 | 1,483 |
| χLT, Kurve a | 0,3544 | 0,3799 |
| Mb,Rd | 55,35 kNm | 77,04 kNm |
| M / Mb,Rd | **1,0975** | **0,7886** |
| w = 5 q L⁴ / (384 E I) | 13,88 mm | 9,62 mm |

IPE 270 fällt durch, IPE 300 ist das kleinste ausreichende Profil. Der Wert 0,788554775 steht auch im vorhandenen Test des Stahlnachweises.

Mit einer Grenze von L/800 = 7,5 mm wird die Durchbiegung maßgebend. Nötig sind 8356 · 9,617 / 7,5 = 10 714 cm⁴. IPE 330 hat 11 770 cm⁴, das ergibt 0,910.

Greift die Last am Obergurt an (zg = 150 mm, C2 = 0,454), sinkt Mcr beim IPE 300 auf 78,26 kNm. Mit λ̄LT = 1,688 und χLT = 0,3031 wird Mb,Rd = 61,47 kNm und die Ausnutzung 0,988. Der Test startet mit IPE 400 und prüft, dass die Lasthöhe von 200 auf 150 mm mitwandert.

### Mauerwerkswand

Wand 3 m × 3 m, DE, fk = 5 MPa, γM = 1,5, ζ = 0,85, φ∞ = 1, ρ = 1, mittig belastet. N = 1,35 · 240 + 1,5 · 80 = 444 kN, fd = 0,85 · 5 / 1,5 = 2,8333 MPa.

| | 115 mm | 175 mm | 240 mm |
| --- | ---: | ---: | ---: |
| Schlankheit hef / t | 26,09 | 17,14 | 12,50 |
| Imperfektion hef / 450 | 6,667 mm | 6,667 mm | 6,667 mm |
| Kriechausmitte | 1,445 mm | 1,171 mm | 1,000 mm |
| e, mindestens 0,05 t | 8,111 mm | 8,750 mm | 12,000 mm |
| Φ = min(1 − 2e/t; 1,14 (1 − 2e/t) − 0,024 hef/t) | 0,35310 | 0,61457 | 0,72600 |
| NRd = Φ fd t L | 345,15 kN | 914,18 kN | 1481,04 kN |
| N / NRd | **1,2864** | **0,4857** | 0,2998 |

115 mm fällt durch, 175 mm ist die dünnste ausreichende Wand. Der Wert 1481,04 kN steht auch im vorhandenen Test des Mauerwerksnachweises.

**Teilflächenpressung:** 80 kN auf 0,5 m × 0,1 m und 0,25 MPa aus dem Umfeld ergeben 1,85 MPa. 1,85 / 2,8333 = 0,6529. Das ist mehr als das Knicken der 175-mm-Wand und damit maßgebend.

**Festerer Stein:** Mit fk = 10 MPa verdoppelt sich NRd. Die 115-mm-Wand reicht dann mit 0,6432.

### Weitere Fächer

| Fach | Aufgabe | Kleinster ausreichender Kandidat | Nächstkleinerer |
| --- | --- | --- | --- |
| Aluminium | Rundrohr, t = 5 mm, 3 m, 0,8 kN/m, w ≤ 15 mm | 80 mm: I = 83,20 cm⁴, w = 14,49 mm, 0,966 | 60 mm: I = 32,94 cm⁴, w = 36,60 mm, 2,440 |
| Verbund | IPE 300, Nc = 1264,58 kN, PRd = 49,245 kN, zwei Reihen | 7 je Reihe und Hälfte: η = 0,545 | 6: η = 0,467, unter der Grenze 0,5 |
| Kaltprofil | C 200 × 70 × 20, 4 m, 1,5 kN/m, w ≤ L/500 = 8 mm | 1,5 mm: I = 339,7 cm⁴, w = 7,01 mm | 1,2 mm: I = 274,0 cm⁴, w = 8,69 mm |

Beim Kaltprofil ist I der Bruttowert der Mittellinie. Der Nachweis rechnet mit wirksamen Breiten. Der Test lässt deshalb eine Ausnutzung zwischen 0,876 und 0,948 zu.

Für Stützenfuß, Anschluss und Brand gibt es keine vollständige Handrechnung. Die Tests prüfen dort die Auswahlregeln an den vorhandenen Beispielen.

## Tests

Die Tests liegen in [bemessung/stahl/tests.rs](../../Tragwerk/src/bemessung/stahl/tests.rs), [bemessung/mauerwerk/tests.rs](../../Tragwerk/src/bemessung/mauerwerk/tests.rs), [kaltprofil/suche/tests.rs](../../Tragwerk/src/kaltprofil/suche/tests.rs) und [stahlbau/reihe.rs](../../Tragwerk/src/stahlbau/reihe.rs).

| Vorgabe | Stahl | Mauerwerk |
| --- | --- | --- |
| Von Hand gerechneter Fall, kleinster Kandidat | IPE 300, Aluminium, Verbund, Kaltprofil | 175 mm |
| Nächstkleinerer fällt durch | IPE 270 | 115 mm |
| Fehlende Angabe sperrt | Eintrag, Grenzwerte, Profil, verlangter Brandnachweis | Beleg, Baustoffbestätigung, Eintrag |
| Kein Kandidat reicht aus | 300 kN/m, dazu Anschluss, Aluminium, Verbund, Kaltprofil | N = 4440 kN |
| Lauf nicht bestätigt | ja | ja |
| Bestätigung aus einem früheren Lauf | wird neu gebunden | wird neu gebunden |

## Quellen

- **IPE:** Nennmaße nach EN 10365:2017, abgelesen bei eurocodeapplied.com.
- **HE A und HE B:** Nennmaße nach DIN 1025-3 und DIN 1025-2, abgelesen in der Bibliothek BOLTS (boltsparts.github.io, LGPL 2.1 oder später). Übernommen sind nur die Maße, kein Programmtext. Die Normblätter selbst lagen nicht vor.
- **Querschnittswerte:** Fläche, Iy und Iz rechnet der vorhandene Stahlnachweis aus den Maßen. Bei den IPE liegen sie höchstens 0,05 % neben den Tabellenwerten.
- **Iₜ und Iω:** Näherung nach SCI P385 aus dem vorhandenen Nachweis. Gegenüber der IPE-Tabelle liegt Iₜ bis 1,7 % und Iω 1,1 bis 2,7 % höher. Das ist beim Kippen leicht günstig. IPE 300 und HE 200 B verwenden Tabellenwerte.
- **Ankerbolzen:** HPM L nach ETA-02/0006, wie im vorhandenen Stützenfußnachweis hinterlegt.
- **Platten, Bleche, Nähte:** Suchraster von KIONOV.plan, keine Lieferreihe. Das steht so auch im Vorschlag.
- **Mauerwerk:** ausschließlich Kombinationen mit Beleg aus dem Fachstand. Druckfestigkeiten werden nicht umgerechnet.

## Änderungen an vorhandenen Modulen

- Je Fachmodul eine Datei `suche.rs` als Zugang für die Bemessung, dazu `stahlbau/reihe.rs`.
- [mauerwerk/rechnen.rs](../../Tragwerk/src/mauerwerk/rechnen.rs): `rechnen` ist in Schnittgrößen lesen und Auswerten geteilt. Formeln, Reihenfolge und Ausgabe sind unverändert.
- [nachweisplan.rs](../../Tragwerk/src/nachweisplan.rs): Abfrage `verlangt`, wortgleich mit der Fassung aus STR-15.
- Die Testbeispiele der Fachmodule sind innerhalb des Pakets sichtbar.
- [stahlbau/profil.rs](../../Tragwerk/src/stahlbau/profil.rs), [stabschnitt.rs](../../Tragwerk/src/stabschnitt.rs) und [system.rs](../../Tragwerk/src/system.rs): Profildrehung, dazu je eine Stelle in den Nachweisen der Tabelle unten.
- [plan/staebe.rs](../../Tragwerk/src/plan/staebe.rs): Stützen mit 0° und 180° kommen mit gedrehtem Profil an.
- [bemessung/fachbuch.rs](../../Tragwerk/src/bemessung/fachbuch.rs): Platz für den Stützenfuß.

`Cargo.toml`, `Cargo.lock` und `Roadmap.md` sind unverändert.

## Stahlstützen mit 0° oder 180° Drehung

Diese Stützen rechnen jetzt mit. Das ist die Standardlage in PLAN. Bisher sperrten sie den Lauf, weil das Tragwerk die Stabachsen nur aus der Stabrichtung bildet. Bei lotrechten Stäben liegt lokal z immer in Welt-x.

**Lösung:** Stabachsen und Rechenkern bleiben unverändert. Das Stahlprofil trägt das Merkmal `quer` und liegt dann um 90° gedreht im Querschnitt. Profil y liegt in Stab z, Profil z in Stab −y.

| Stelle | Verhalten bei gedrehtem Profil |
| --- | --- |
| Steifigkeit im Gebäudelauf | Iy und Iz sind vertauscht |
| Stahl kalt, Brand, Ermüdung, Anschluss, Stützenfuß | Schnittgrößen und Achsen des Profils: Vy' = Vz, Vz' = −Vy, My' = Mz, Mz' = −My |
| Verformung | Wege in den Achsen des Profils |
| Fundament unter der Stütze | Fußmaße drehen mit |
| 3D-Ansicht, Messstelle, Randfasern im Bauwerkslauf | gedrehte Kontur |
| Profilsuche | behält die Lage |
| Blechträger, Verbundträger, Aluminium | Meldung statt Nachweis, weil dort ein stehender Steg vorausgesetzt ist |

Knicklängen, Kippen, Verformungsgrenzen und Schnittgrößen von Hand gelten in den Achsen des Profils. Die Eingabe sagt das bei gedrehtem Profil dazu. Die exportierten Schnittgrößen eines Stabs bleiben in den Stabachsen. Ein Profil ohne Drehung wird gespeichert wie bisher, vorhandene Bestätigungen gelten weiter.

Schiefe Winkel und runde Stützen bleiben gesperrt.

**Handrechnung:** Kragstütze IPE 300, 3 m, 10 kN am Kopf in Welt-x, w = F L³ / (3 E I).

| Lage | I | w |
| --- | ---: | ---: |
| Steg in Welt-x (90° in PLAN) | 8356 cm⁴ | 5,129 mm |
| Steg in Welt-y (0° in PLAN) | 603,8 cm⁴ | 70,98 mm |

Weitere Tests drehen Bauteil und Last gemeinsam und erwarten dieselben Ergebnisse. Das betrifft den Träger mit Ausnutzung 0,7886 und w = 9,617 mm, den Stützenfuß und den Brandnachweis.

## Zusammenführung

- **Annahme in STR-18:** Der Stützenfuß (26) steht jetzt in `bemessung/fachbuch.rs`. Plattendicke und Anker lassen sich annehmen. Die Zusage der starren Platte gilt nur weiter, wenn eine Person sie schon gegeben hatte. Brand (12) und Blechträger (22) sind Zusatzkriterien des Stahlprofils und erzeugen keinen eigenen Vorschlag.
- **`LIZENZEN`:** BOLTS ist als Quelle der HE-Maße genannt.

## Grenzen

- **Keine fachliche Freigabe.** Eine unabhängige Gegenprobe steht aus.
- **Profiltafeln:** vor dem Einsatz im Projekt mit Normblatt oder Herstellertabelle abgleichen.
- **Brand:** nur für Stäbe mit Brandangabe. Aluminium, Kaltprofil, Verbund und Mauerwerk haben hier keinen Brandnachweis. Verlangt der Nachweisplan ihn für einen Metallstab, bleibt der Vorschlag offen. Beim Mauerwerk steht der Hinweis unter den Quellen.
- **Blechträger:** Bei einem neuen Profil müssen Steifen, Lastplatten und Nähte neu festgelegt werden. Der Vorschlag bleibt so lange offen.
- **Vorgegebenes Mcr:** gilt nur für das vorhandene Profil. Andere Profile werden dann nicht gerechnet.
- **Stützenfuß:** Eine dünnere Platte oder ein anderer Anker braucht einen neuen Beleg für die starre Platte und bleibt offen.
- **Anschluss:** Schraubenbild, Gegenblech und Lastpfad bleiben unverändert. Reichen die Schrauben nicht, findet die Suche keine Lösung.
- **Verbund:** Profil und Platte bleiben. Sie bestimmen Eigengewicht und Bauzustand.
- **Mauerwerkspfeiler:** Ein Wandausschnitt bleibt immer offen, weil der vorhandene Nachweis Sturz und Lastumlagerung getrennt verlangt. Stabförmige Pfeiler deckt er nicht ab.
- **Anderer E-Modul:** Unterscheidet er sich vom bisherigen Mauerwerk, bleibt der Vorschlag offen, bis das Modell angepasst und neu gerechnet ist.
