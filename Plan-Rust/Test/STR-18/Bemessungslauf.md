# STR-18 · Bemessungslauf über alle tragenden Bauteile

Stand 25. Dezember 2026 · Paket STR-18 · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft, kein Fehler: Hauptprogramm 2238 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 430 bestanden, 13 übersprungen. Bewehrung 148 und 9. Änderungsauftrag, Bemessungslauf und Eingabe der Horizontalkraft sind in vier Fensterbreiten am Bild geprüft. Dabei ragten Eingabefelder bei 720 und 1280 Punkten rechts aus dem Bild. Beschriftung und Feld brechen jetzt gemeinsam um. Ein Teil der Tests des Laufs verwendet erfundene Suchen. Die Suchen der Fächer prüfen STR-07 und STR-08.

## Ablauf

1. Im Nachweisplan „Alle tragenden Bauteile bemessen“ wählen. Dafür braucht es ein bestätigtes und gerechnetes Gesamtmodell.
2. Der Lauf fragt im Hintergrund für jedes tragende Bauteil alle Fächer. Durchlauf und Bauteil werden angezeigt, Abbrechen ist jederzeit möglich.
3. Annehmbare Vorschläge setzt er in einer Kopie ein, rechnet das Gebäude neu und sucht erneut. Das wiederholt er, bis sich kein Maß mehr ändert, höchstens 8 Mal. Modell und Fachstand bleiben dabei unverändert.
   Nennt ein Fach in einem späteren Durchlauf einen anderen Nachweis, etwa nach dem Stab den Anschluss, bleiben beide Ergebnisse im Bericht. Das frühere trägt den Hinweis „aus Durchlauf 1“ und ist nach der Neuberechnung erneut zu prüfen.
4. Die Übersicht ist die vorhandene Bauteilliste. Je Bauteil kommen Nachweis, Maß vorher und nachher, Ausnutzung, maßgebender Fall, Status und offene Angaben dazu. Die Filter heißen Alle, Offen, Überschritten und Vorschlag.
5. Vorschläge einzeln oder gesammelt prüfen. Die Vorschau zeigt Maße, Änderungsauftrag, Facheingaben und Hinweise. Erst „Vorschläge annehmen“ ändert etwas.
6. Danach ist der Gesamtlauf veraltet: Modell bestätigen, rechnen und den Bemessungslauf wiederholen. „Rückgängig“ nimmt eine Annahme in einem Schritt zurück, auch eine gesammelte.

## Wie der Lauf endet

| Ausgang | Bedeutung | Annahme |
| --- | --- | --- |
| Ruhe | Kein Maß ändert sich mehr | möglich |
| Wechsel | Ein Bauteil springt zu einem früheren Maß zurück. Bauteil und Werte werden genannt. | gesperrt |
| Obergrenze | Nach 8 Durchläufen ändert sich noch etwas. Die Bauteile werden genannt. | gesperrt |
| Rechenfehler | Das Gebäude ließ sich mit den neuen Maßen nicht rechnen, etwa weil der Erdbebenansatz an die alten Maße gebunden ist | möglich, mit den Vorschlägen aus dem bestätigten Lauf |

Die 8 ist eine Rechengrenze und kein Normwert. Der Verlauf der Maße bleibt mit der Annahme im Entwurf. So fällt ein Wechsel auch auf, wenn er sich erst über zwei Annahmen zeigt. Er beginnt neu, sobald jemand ein Maß von Hand ändert oder sich Lasten, Lager oder andere Randbedingungen ändern.

## Was nicht annehmbar ist

- Bauteile ohne zuständiges Fach, mit fehlenden Angaben, mit überschrittener Ausnutzung oder mit Sperre. Sie bleiben sichtbar.
- Zwei Fächer schlagen für dasselbe Maß Verschiedenes vor.
- Das Modell oder der Fachstand hat sich seit dem Lauf geändert.
- Regelwerk oder Quelle weichen von den vorhandenen Eingaben desselben Fachs ab.
- Schnittgrößen von Hand.
- Die Dicke gehört zu einem Schichtaufbau, oder das Profil ist in Einzelteile zerlegt.

Ein nicht annehmbares Bauteil sperrt eine Sammelannahme ganz. Es gibt keine halbe Annahme.

## Wohin die Annahme geht

**Fachstand.** Die Eingabe ersetzt nur die Einträge des Bauteils. Bestätigungen werden geleert. Zusagen wie „ausgesteift“ gelten nur weiter, wenn eine Person sie für dieses Bauteil schon gegeben hatte. Welche Felder als Zusage zählen, steht in `fachbuch.rs`. Neue Fächer müssen dort ergänzt werden. Je Bauteil wird festgehalten, wer angenommen hat, aus welchem Lauf und mit welchem Vorschlag.

**Eigenes Tragwerk.** Gibt es das Bauteil nur im Tragwerk, gilt das neue Maß dort sofort.

**PLAN-Modell.** Stammt das Bauteil aus PLAN, entsteht ein Änderungsauftrag. Das Maß im Tragwerk bleibt, bis PLAN eine neue Revision liefert. Der Auftrag zeigt offene Maße an und lässt sich zurückziehen. Als JSON ist er über `Arbeitsplatz::aenderungsauftrag()` abrufbar, für PLAN über `Arbeitsplatz::modellauftrag()`. Im Bericht steht er als `modelChanges`. Er trägt immer `freigabe: false`.

**Fundamente.** Ein neues oder geändertes Fundament aus Nachweis 9 geht in die Gründung und zusätzlich mit Art, Maßen, Sohlenmitte und Drehung in denselben Änderungsauftrag, im Feld `fundamente`. Es bleibt dort, bis jemand den Auftrag zurückzieht. Den Höhenbezug (Geschoss, Rohplatte oder Bodenplatte) kennt die Suche nicht. Er steht im Auftrag als offen und wird in PLAN gewählt. Hat ein Vorschlag offene Punkte, entsteht kein Auftrag.

Überschneiden sich vorgeschlagene Fundamente, sind beide Bauteile gesperrt. Fehlende oder doppelte Lastzuordnung und Abweichungen der Sohlenbilanz sperren die betroffenen Gründungsvorschläge. Er ist kein Nachweis.

## Der Änderungsauftrag in PLAN

1. Solange etwas offen ist, steht über dem Tragwerk eine Leiste mit der Zahl der Maße und Fundamente. Sie erscheint nur, wenn das Tragwerk zum aktuellen Modell passt.
2. „Prüfen und ausführen“ öffnet die Vorschau. Jedes Maß lässt sich abwählen. Zu jedem Fundament ist der Höhenbezug zu wählen, sonst bleibt es offen.
3. Die Vorschau rechnet an einer Kopie, mit denselben Prüfungen wie jede andere Änderung in PLAN. Folgen, etwa höher liegende Geschosse, werden genannt.
4. „Im Modell ändern“ übernimmt alles Gewählte in einem Schritt. Strg+Z nimmt ihn zurück. Danach liest PLAN das Tragwerk neu ein.
5. Ob ein Fundament angelegt ist, liest PLAN jedes Mal aus dem Modell. Nach einer Rücknahme steht es wieder als offen da.

| Bauteil | Wird geändert | Nicht möglich, mit Grund in der Vorschau |
| --- | --- | --- |
| Wand | Dicke, auch in einem anderen Geschoss | Wand mit Schichtaufbau, Kellerwand eines freien Baukörpers |
| Decke, Dachplatte, freie Platte | Dicke, bei Geschossen bleibt die lichte Höhe | Holzbalkendecke, mehrschichtiger Deckentyp, Dicke außerhalb der Grenzen von PLAN |
| Stütze, Träger | Rechteckmaße, HEA und HEB in den Größen von PLAN | andere Profile, runde Querschnitte |
| Fundament | Einzel- und Streifenfundament anlegen oder das bisherige ändern | bisheriges Fundament mit Wandbindung oder Abtreppung |

Passt das alte Maß nicht mehr zum Modell, ändert PLAN nichts und nennt beide Werte.

Tragwerk und PLAN haben denselben Ursprung für Lage und Höhe. Es gibt keine Verschiebung und keine Drehung nach Norden. Der Test `lage_und_hoehe_haben_denselben_ursprung` hält das an Platten und Wandachsen des Referenzhauses fest.

## Decken und Wände mit Flächenbewehrung

Eine Fläche in der Bewehrung enthält die Schnittgrößen des Laufs, aus dem sie übernommen wurde. Ändert der Bemessungslauf ein Maß, rechnet er das Gebäude vollständig und erneuert die Flächen in seiner Kopie. Er verwendet denselben Auszug und denselben Import wie „Gesamtberechnung zuordnen“. Eingaben bleiben, Bestätigungen verfallen. Dasselbe geschieht zu Beginn, wenn die Flächen nach einer Annahme noch zum vorigen Lauf gehören. `Auftrag` ist dafür nicht erweitert.

Der wirkliche Entwurf bleibt unverändert. Ein Hinweis nennt die erneuerten Flächen, ihre Zuordnung in der Bewehrung bleibt Handarbeit. Gelingt der Import nicht, bleibt die Fläche offen und der Hinweis nennt den Grund.

## Grenzen

- **Nach der Ausführung in PLAN** Möbel, Leitungen, Öffnungen und Anschlüsse an geänderten Bauteilen ansehen. PLAN prüft nur, was es auch sonst bei Änderungen prüft.
- **Fundamente in PLAN** werden an keine Wandachse gebunden und folgen einer verschobenen Wand nicht. Eine als Höhenbezug gewählte Platte gilt danach als Bodenplatte der Gründung.
- Die Flächenbewehrung (Nachweis 34) gehört zum Fachbuch. Die Annahme setzt die vier Bewehrungslagen und aktualisiert zugehörige Brandangaben. Sie ersetzt weder die Netz- und Lastdaten der Fachakte noch Bestätigungen. Unbekannte Fachangaben stehen weiter zur Handeingabe in der Vorschau.
- Bei Einzelstützen werden nur die bestätigte Dicke und Verlegung mit Belegen zum Stützdetail betrachtet. Ohne Stützennachweis muss der Verzicht zum Lauf und zur Fläche belegt sein. Eine Brandpflicht erfordert den passenden Brandnachweis. [Fachprüfung DE und AT](Fachpruefung-DE-AT.md) beschreibt die Voraussetzungen und Grenzen.
- **Lastansatz:** Nach einer Annahme mit neuen Maßen muss ihn ein Mensch erneuern und bestätigen. Ändern sich dabei die Lasten, beginnt auch der gespeicherte Verlauf neu. Ein Hin und Her über mehrere Annahmen erkennt der Lauf dann nicht.
- **Querdruck bei Holz:** Der belegte Verzicht auf den örtlichen Querdruck ist nur ein Hinweis und sperrt nicht. Ein gerechneter Querdruck über 100 % zählt weiter als Überschreitung, und ohne Beleg rechnet das Holzmodul nicht.
- **Überschneidungen neuer Fundamente** sperren beide Bauteile, bis Lage oder Form geklärt ist. Das gilt auch für Streifenfundamente, die sich an Wandecken kreuzen. Der Lauf schlägt dort kein gemeinsames Fundament vor. Die Grundstücksgrenze kennt er nicht. Weichen die Lasten an den Sohlen von den Auflagerkräften ab, steht das als Hinweis unter dem Ergebnis.
- **Beim Anlegen in PLAN** prüft der Gründungsplan Überschneidungen auch gegen vorhandene Fundamente. Die Grundstücksgrenze prüft er dabei nicht.
- Schichtaufbauten und Grundrissmaße, etwa die Länge eines Fundaments, ändert der Lauf nicht.
- Der Lauf endet, sobald sich kein Maß mehr ändert. Liefert ein Fach je Durchlauf nur einen Nachweis, können weitere Details erst beim nächsten Bemessungslauf erscheinen.
- Die Zwischenläufe rechnen ohne feineres Kontrollnetz. Es läuft erst beim nächsten bestätigten Gesamtlauf wieder mit. Ausnahme: Müssen Flächen erneuert werden, rechnet der Zwischenlauf vollständig und dauert entsprechend länger.
- Die Rechenzeit großer Gebäude ist nicht gemessen. Jeder Durchlauf enthält eine vollständige Gebäuderechnung.
- Der Lauf prüft nicht, ob eine Suche fachlich richtig ist. Es gibt keine fachliche Freigabe, die unabhängige Gegenprobe ist offen.

## Lokale Aufträge an den KI-Agenten

Mit `/bemessung starten` läuft dieselbe Suche wie im Nachweisplan. `/bemessung anzeigen` öffnet die Übersicht und `/bemessung vorschau` prüft die Annahme für das ausgewählte Bauteil. Diese Aufträge benötigen den aktuellen bestätigten Gebäudelauf und gehen an keinen externen Dienst. Auch eine Änderung der Prüfpflichten macht eine frühere Vorschau ungültig. Die Übernahme bleibt im Nachweisplan.

## Tests

| Datei | Inhalt |
| --- | --- |
| `bemessung/verlauf.rs` | Schreibweise von Maßen, Ruhe, Wechsel, Eingriff von Hand |
| `bemessung/probe.rs` | Zuständigkeit, Sperren, Annahme einzeln und gesammelt, veralteter Lauf, Wechsel, Obergrenze, Abbruch, wechselnder Nachweis, mehrere Anschlüsse eines Bauteils, Überschneidung von Fundamenten, Änderungsauftrag für Maße und Fundamente, Speichern und Lesen, Zusagen, Profilwechsel und Decke mit Lastansatz im wirklichen Gebäudelauf |
| `wand_test.rs` | Bewehrungsfläche folgt nach einer Maßänderung dem neuen Gebäudelauf |
| `bemessung/lauf.rs` | Verwerfen beendet den Hintergrundlauf |
| `nachweisplan/bemessung.rs` | Bedientest vom Start über Filter, Sprung und Vorschau bis zur Annahme |
| `app.rs` | Gesammelte Annahme und Rücknahme als ein Schritt |
| PLAN `tragwerkslauf/tests.rs` | Gemeinsamer Ursprung von Tragwerk und PLAN |
| PLAN `tragwerksbereich/auftrag/tests.rs` | Maße in anderen Geschossen, Stützen, Träger, Profile, Fundament anlegen, wiederfinden und ändern, abgelehnte Fälle |
| PLAN `tragwerksbereich/tests.rs` | Bedientest von der Leiste über die Vorschau bis zur Rücknahme, Dialog bei 720 Punkten |
| PLAN `fensterprobe/fachbild.rs` | Alle Fachbilder in beiden Reihenfolgen, bei den drei neuen auch die erwarteten Texte |

Filter für den Lauf in der Koordination: in `tragwerk` `bemessung::`, `nachweisplan::`, `lastansatz::`, `gesammelte_annahme` und `bewehrungsflaeche_folgt`, in `kionov-plan` `tragwerksbereich::`, `tragwerkslauf::`, `gruendung::` und `fensterprobe::`, in `struct-bewehrung` `fundament::`. Weil `Ergebnis` geändert ist, gehören auch `arbeit::` und `bauwerkslauf::` dazu.

## Fensterprobe

Drei Bilder stehen am Ende der Fachbilder in `src/fensterprobe/fachbild.rs`. Alle Werte sind synthetisch, die Vorgaben zu Stahl und Fundament liegen in `src/fensterprobe/tragwerk.json`. `--fensterprobe=<Breite> --pruefab=231` beginnt bei den Fachbildern, die drei neuen haben die Nummern 240 bis 242.

| Bild | Zeigt | Über den normalen Weg | Vorbereitet |
| --- | --- | --- | --- |
| Tragwerksauftrag | Leiste „Änderungen aus der Bemessung“ und geöffneter Dialog mit einem Maß und einem Fundament | Entwurf im Projekt ablegen, einlesen, Vorschau am Modell | Der Auftrag steht schon im Entwurf. Er entsteht nicht durch eine Annahme. |
| Bemessungslauf | Übersicht im Nachweisplan mit zwei Vorschlägen und einem offenen Punkt | Gebäuderechnung und Bemessungslauf mit den wirklichen Suchen | Drei Stahlträger mit Lasten und Bestätigung. Die Bauteile des Wohnhauses sind auf nichttragend gesetzt. |
| Fundamentanschluss | Eingabe „Horizontalkraft am Fuß“ mit Ergebnis | Fundamentrechnung | Der Eintrag des Fundaments steht schon im Entwurf. |

Annahme, Bemessungslauf für ein ganzes Haus und Gründungssuche sind damit nicht im Bild. Der kleine Entwurf hält die Probe kurz. Eine Zeit ist nicht gemessen. Beim Fundament bleiben zwei Punkte offen, die Betondeckung und die Bestätigung der Quellen.

Damit Eingabe und Ergebnis zusammen zu sehen sind, stehen die zuletzt berechneten Werte jetzt auch auf der Seite „Bewehrung“ unter der Eingabe. Nach einer Änderung steht dort nur der Hinweis, neu zu rechnen.

**Breite des Dialogs:** Bei 720 Punkten ist er rechnerisch 692 Punkte breit. Die Auswahl des Höhenbezugs konnte mit einem langen Namen darüber hinauswachsen. Sie richtet sich jetzt nach dem Platz und bricht den Namen um. Das prüft `aenderungsauftrag_passt_in_das_schmale_fenster`.

## Beim Zusammenführen

- **STR-07, STR-08:** Die Schnittstelle in `bemessung.rs` ist unverändert. Neu sind dort nur Modulzeilen und eine Ausnahme für ungenutzte Felder in `Auftrag`.
- **Umzugszweig:** `feature/str-11-umzug-struct` (c0df64e) ist übernommen, ohne Textkonflikte. `app/sicherung/faecher.rs::eingaben` hat die nötige Zeile für das neue Feld `Stand.bemessung`. `Ergebnis.m` und `Ergebnis.l` sind jetzt `Arc`.
- **STR-04:** 9f3a173 ist übernommen. Nach jeder Maßänderung ruft der Lauf `lastansatz::nachfuehren` auf. Der Test `lastansatz_folgt_der_deckendicke_nur_in_der_kopie` prüft das im Lauf.
- **STR-08:** Erledigt. `bemessung/lauf.rs::fundamentlage` sperrt überschneidende Vorschläge, `fundamentbilanz` vergleicht am Ende die Lasten. In `baukoerper/gruendung.rs` liegen das Anlegen und Bezeichnen eines Fundaments jetzt bei `Set`, der Gründungsplan verwendet dieselbe Funktion.
- **STR-15:** 0d89177 ist übernommen, der Lauf verwendet dessen `flaechen_erneuern`. Der Hinweis „ungeprüft gekennzeichnet“ gehört nicht in die Liste `FEST`, die Einordnung übernimmt `zwischenlauf` in `bemessung/lauf.rs`.
- **Lesbarkeit älterer Entwürfe:** Ohne Annahme wird das neue Feld nicht geschrieben. Entwürfe mit Annahmen kann ein älterer Stand nicht öffnen, auch KIONOV.struct nicht.
- **Roadmap:** STR-18 ist seit 189070f eingetragen. An `Cargo.toml`, `Cargo.lock` und `LIZENZEN` ist nichts nötig.
