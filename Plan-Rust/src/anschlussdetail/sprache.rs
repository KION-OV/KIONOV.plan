//! Texte zu DET-03 und DET-04 auf Deutsch, Italienisch, Englisch und
//! Französisch, in derselben Reihenfolge wie überall im Projekt.
//!
//! Der Fachkern schreibt seine Befunde deutsch. Übersetzt wird erst beim
//! Anzeigen: feste Texte über [`WORTE`], Sätze mit Maßen und Namen über
//! [`VORLAGEN`]. Produktnamen, Quellen und Personen bleiben im Wortlaut, auch
//! wenn sie zufällig einem Fachbegriff gleichen.
use crate::planbuch::Sprache;

/// Feste Texte: Deutsch, Italienisch, Englisch, Französisch.
pub(super) const WORTE: &[[&str; 4]] = &[
    // Anschlüsse, Ebenen und Seiten
    ["Fensterbank", "Davanzale", "Sill", "Appui"],
    ["Laibung", "Spalletta", "Jamb", "Tableau"],
    ["Sturz", "Architrave", "Head", "Linteau"],
    ["Sockel", "Zoccolo", "Base", "Soubassement"],
    ["Deckenrand", "Bordo solaio", "Slab edge", "Rive de dalle"],
    ["Schwelle", "Soglia", "Threshold", "Seuil"],
    ["Dämmung", "Isolante", "Insulation", "Isolation"],
    ["Innere Abdichtung", "Sigillatura interna", "Inner seal", "Étanchéité intérieure"],
    ["Äußere Abdichtung", "Sigillatura esterna", "Outer seal", "Étanchéité extérieure"],
    ["links", "a sinistra", "left", "à gauche"],
    ["rechts", "a destra", "right", "à droite"],
    ["beidseitig", "su entrambi i lati", "both sides", "des deux côtés"],
    // Art der Fundstelle
    ["Konflikt", "Conflitto", "Conflict", "Conflit"],
    ["Kollision", "Collisione", "Clash", "Collision"],
    ["Kein Befestigungsgrund", "Nessun supporto di fissaggio", "No fixing substrate", "Aucun support de fixation"],
    ["Randabstand fehlt", "Distanza dal bordo insufficiente", "Edge distance too small", "Distance au bord insuffisante"],
    ["Platz fehlt", "Spazio insufficiente", "Not enough space", "Place insuffisante"],
    ["Unterbrechung", "Interruzione", "Interruption", "Interruption"],
    ["Nicht angeschlossen", "Non raccordato", "Not connected", "Non raccordé"],
    ["Überdeckung fehlt", "Sovrapposizione insufficiente", "Overlap too small", "Recouvrement insuffisant"],
    ["Offen", "Da definire", "Open", "À définir"],
    ["Hinweis", "Nota", "Note", "Remarque"],
    // Schichten und Bauteile, wie auf den übrigen Blättern
    ["Außenputz", "Intonaco est.", "Render", "Enduit ext."],
    ["Innenputz", "Intonaco int.", "Plaster", "Enduit int."],
    ["Mineralwolle", "Lana minerale", "Mineral wool", "Laine minérale"],
    ["Holzfaser", "Fibra di legno", "Wood fibre", "Fibre de bois"],
    ["Mauerwerk", "Muratura", "Masonry", "Maçonnerie"],
    ["Stahlbeton", "C. armato", "Reinf. concrete", "Béton armé"],
    ["Brettsperrholz", "X-Lam", "CLT", "CLT"],
    ["Stahlständer", "Montanti d’acciaio", "Steel studs", "Montants d’acier"],
    ["Holz-Beton-Verbund", "Legno-calcestruzzo", "Timber–concrete", "Bois-béton"],
    ["Rohdecke", "Solaio grezzo", "Structural slab", "Dalle brute"],
    ["Rahmen", "Telaio", "Frame", "Cadre"],
    ["äußere Laibung", "spalletta esterna", "outer reveal", "tableau extérieur"],
    // Verschattung
    ["Rollladen", "Avvolgibile", "Roller shutter", "Volet roulant"],
    ["Raffstore", "Frangisole a lamelle", "External venetian blind", "Brise-soleil orientable"],
    ["Fensterladen", "Persiana", "Hinged shutter", "Volet battant"],
    ["Aufsatzkasten", "Cassonetto", "Top box", "Coffre"],
    ["Vorbaukasten", "Cassonetto esterno", "Front-mounted box", "Coffre en façade"],
    ["Sturzkasten", "Cassonetto nell’architrave", "Lintel box", "Coffre de linteau"],
    ["Führungsschiene", "Guida laterale", "Guide rail", "Coulisse"],
    ["Wartung von außen", "Manutenzione dall’esterno", "Maintenance from outside", "Entretien par l’extérieur"],
    ["Wartung von innen", "Manutenzione dall’interno", "Maintenance from inside", "Entretien par l’intérieur"],
    ["Wartung von unten", "Manutenzione dal basso", "Maintenance from below", "Entretien par le bas"],
    ["von außen", "dall’esterno", "from outside", "par l’extérieur"],
    ["von innen", "dall’interno", "from inside", "par l’intérieur"],
    ["von unten", "dal basso", "from below", "par le bas"],
    // Herkunft und Einbaumaße
    ["Eingabe", "Inserito", "Entered", "Saisi"],
    ["Fenstertyp", "Tipo finestra", "Window type", "Type de fenêtre"],
    ["Fensterdetail", "Dettaglio finestra", "Window detail", "Détail fenêtre"],
    ["Wandaufbau", "Stratigrafia", "Wall build-up", "Paroi"],
    ["Vorlage", "Modello base", "Template", "Modèle"],
    ["Fuge unten", "Giunto inferiore", "Bottom joint", "Joint bas"],
    ["Fuge seitlich", "Giunto laterale", "Side joint", "Joint latéral"],
    ["Fuge oben", "Giunto superiore", "Top joint", "Joint haut"],
    ["Anschlag seitlich", "Battuta laterale", "Side overlap", "Recouvrement latéral"],
    ["Anschlag oben", "Battuta superiore", "Top overlap", "Recouvrement haut"],
    // Pakete und Fachbegriffe der Eingabe
    ["Dämmung und Abdichtung", "Isolamento e sigillatura", "Insulation and sealing", "Isolation et étanchéité"],
    ["Befestigung und Sonnenschutz", "Fissaggio e schermatura solare", "Fixing and solar shading", "Fixation et protection solaire"],
    ["Abdichtung", "Sigillatura", "Sealing", "Étanchéité"],
    ["Befestigung", "Fissaggio", "Fixing", "Fixation"],
    ["Bezeichnung", "Denominazione", "Designation", "Désignation"],
    ["Breite", "Larghezza", "Width", "Largeur"],
    ["Überdeckung auf dem Rahmen", "Sovrapposizione sul telaio", "Overlap on the frame", "Recouvrement sur le cadre"],
    ["Überdeckung auf dem Bauteil", "Sovrapposizione sulla struttura", "Overlap on the structure", "Recouvrement sur le support"],
    ["Quelle", "Fonte", "Source", "Source"],
    ["Nachweis", "Verifica", "Verification", "Justificatif"],
    ["Befestigungsmittel", "Elemento di fissaggio", "Fixing", "Élément de fixation"],
    ["Achse im Rahmen", "Asse nel telaio", "Axis in the frame", "Axe dans le cadre"],
    ["Eckabstand", "Distanza dall’angolo", "Corner distance", "Distance à l’angle"],
    ["größter Abstand", "interasse massimo", "maximum spacing", "entraxe maximal"],
    ["Größter Abstand", "Interasse massimo", "Maximum spacing", "Entraxe maximal"],
    ["Randabstand", "Distanza dal bordo", "Edge distance", "Distance au bord"],
    ["Verankerungstiefe", "Profondità di ancoraggio", "Embedment depth", "Profondeur d’ancrage"],
    ["Einbauhöhe", "Altezza di posa", "Installation height", "Hauteur de pose"],
    ["Einbautiefe", "Profondità di posa", "Installation depth", "Profondeur de pose"],
    ["Wartungsseite", "Lato di manutenzione", "Maintenance side", "Côté d’entretien"],
    ["Wartungsraum", "Spazio di manutenzione", "Maintenance space", "Espace d’entretien"],
    ["Halterung mit Quelle", "Supporto con fonte", "Bracket with source", "Support avec source"],
    ["Halterung", "Supporto", "Bracket", "Support"],
    ["Tiefe", "Profondità", "Depth", "Profondeur"],
    ["Tiefe der Führungsschiene", "Profondità della guida", "Depth of the guide rail", "Profondeur de la coulisse"],
    ["Tiefe der Vorwandmontage", "Profondità della posa in aggetto", "Depth of the forward mounting", "Profondeur de la pose en avancée"],
    ["Fugendämmung", "Isolante del giunto", "Joint insulation", "Isolation du joint"],
    ["Luftdichte Ebene", "Strato di tenuta all’aria", "Airtight layer", "Couche étanche à l’air"],
    ["Laibungsprofil", "Profilo di spalletta", "Reveal profile", "Profil de tableau"],
    ["Kasten", "Cassonetto", "Box", "Coffre"],
    ["Unterbau", "Sottostruttura", "Substructure", "Sous-structure"],
    ["Name", "Nome", "Name", "Nom"],
    ["Anforderung", "Requisito", "Requirement", "Exigence"],
    ["Feuchte", "Umidità", "Moisture", "Humidité"],
    ["Luftdichtheit", "Tenuta all’aria", "Airtightness", "Étanchéité à l’air"],
    ["Schlagregen", "Pioggia battente", "Driving rain", "Pluie battante"],
    ["Tragfähigkeit", "Capacità portante", "Load-bearing capacity", "Capacité portante"],
    // Beschriftung der Zeichnung
    ["nicht festgelegt", "non definito", "not defined", "non défini"],
    ["unvollständig", "incompleto", "incomplete", "incomplet"],
    ["ohne Grund", "senza supporto", "no substrate", "sans support"],
    ["Grund offen", "Supporto da definire", "Substrate open", "Support à définir"],
    // Befunde ohne Maße
    ["Der Rahmen ragt über die innere Wandfläche hinaus.", "Il telaio sporge oltre la superficie interna della parete.", "The frame projects beyond the inner wall face.", "Le cadre dépasse la face intérieure de la paroi."],
    ["Die Ausstattung des Fensters nennt die andere Wandseite außen als der Wandaufbau.", "Le proprietà della finestra indicano come esterno il lato opposto rispetto alla stratigrafia.", "The window settings name the opposite wall side as outside compared with the wall build-up.", "Les propriétés de la fenêtre indiquent comme extérieur le côté opposé à celui de la paroi."],
    ["Die Ausstattung der Tür nennt die andere Wandseite außen als der Wandaufbau.", "Le proprietà della porta indicano come esterno il lato opposto rispetto alla stratigrafia.", "The door settings name the opposite wall side as outside compared with the wall build-up.", "Les propriétés de la porte indiquent comme extérieur le côté opposé à celui de la paroi."],
    ["Für die Wand ist kein Aufbau gespeichert. Die Schichten folgen nur der Wanddicke.", "Per la parete non è salvata alcuna stratigrafia. Gli strati seguono solo lo spessore.", "No build-up is saved for the wall. The layers only follow the wall thickness.", "Aucune composition n’est enregistrée pour la paroi. Les couches suivent seulement l’épaisseur."],
    ["Bogen, Anlauf oder wechselnde Wanddicke: Der Schnitt gilt nur für eine gerade, lotrechte Wand.", "Parete curva, inclinata o di spessore variabile: la sezione vale solo per una parete diritta e verticale.", "Curved, battered or varying wall thickness: the section only applies to a straight, vertical wall.", "Paroi courbe, inclinée ou d’épaisseur variable : la coupe ne vaut que pour une paroi droite et verticale."],
    ["Die Wand hat keine Dämmschicht.", "La parete non ha uno strato isolante.", "The wall has no insulation layer.", "La paroi n’a pas de couche isolante."],
    ["Die luftdichte Ebene der Wand ist nicht festgelegt. Zu klären ist, ob der Innenputz sie bildet.", "Lo strato di tenuta all’aria della parete non è definito. Chiarire se è formato dall’intonaco interno.", "The airtight layer of the wall is not defined. Clarify whether the interior plaster forms it.", "La couche étanche à l’air de la paroi n’est pas définie. Vérifier si l’enduit intérieur la constitue."],
    ["Die Vorwandmontage zählt erst mit Bezeichnung, Tiefe und Quelle.", "La posa in aggetto vale solo con denominazione, profondità e fonte.", "The forward mounting only counts with designation, depth and source.", "La pose en avancée ne compte qu’avec désignation, profondeur et source."],
    ["Die Befestigung des Rahmens ist nicht festgelegt.", "Il fissaggio del telaio non è definito.", "The fixing of the frame is not defined.", "La fixation du cadre n’est pas définie."],
    ["Die Achse liegt außerhalb der Wand.", "L’asse si trova fuori dalla parete.", "The axis lies outside the wall.", "L’axe se trouve hors de la paroi."],
    ["Kein Sturzbauteil festgelegt. Der Befestigungsgrund über der Öffnung ist offen.", "Nessun architrave definito. Il supporto di fissaggio sopra l’apertura è da definire.", "No lintel is defined. The fixing substrate above the opening is open.", "Aucun linteau défini. Le support de fixation au-dessus de la baie reste à définir."],
    ["Anforderung mit Quelle fehlt.", "Manca il requisito con la fonte.", "Requirement with source is missing.", "L’exigence avec sa source manque."],
    ["Nachweis fehlt. Er entsteht in KIONOV.buildingphysics.", "Manca la verifica. Si esegue in KIONOV.buildingphysics.", "Verification is missing. It is done in KIONOV.buildingphysics.", "Le justificatif manque. Il est établi dans KIONOV.buildingphysics."],
    ["Lasten auf die Befestigung mit Quelle fehlen.", "Mancano i carichi sul fissaggio con la fonte.", "Loads on the fixing with source are missing.", "Les charges sur la fixation avec leur source manquent."],
    ["Nachweis fehlt. Er kommt aus Zulassung oder Tragwerksplanung.", "Manca la verifica. Proviene dal benestare tecnico o dal progetto strutturale.", "Verification is missing. It comes from the technical approval or the structural design.", "Le justificatif manque. Il provient de l’agrément technique ou de l’étude de structure."],
    // Fenster „Anschluss ausarbeiten“
    ["Zuerst den offenen Vorschlag übernehmen oder verwerfen.", "Prima applicare o scartare la proposta aperta.", "First apply or discard the open proposal.", "D’abord appliquer ou rejeter la proposition ouverte."],
    ["Das Modell hat sich geändert. Der Entwurf gehört zum alten Stand.", "Il modello è cambiato. La bozza si riferisce allo stato precedente.", "The model has changed. The draft belongs to the previous state.", "Le modèle a changé. L’ébauche se rapporte à l’état précédent."],
    ["Am neuen Stand prüfen", "Verificare sul nuovo stato", "Check against the new state", "Vérifier sur le nouvel état"],
    ["Übernehmen", "Applica", "Apply", "Appliquer"],
    ["Verwerfen", "Scarta", "Discard", "Rejeter"],
    ["Angaben entfernen", "Rimuovi dati", "Remove entries", "Supprimer les données"],
    ["Entwurf, noch nicht übernommen", "Bozza, non ancora applicata", "Draft, not applied yet", "Ébauche, pas encore appliquée"],
    ["Gespeicherter Stand", "Stato salvato", "Saved state", "État enregistré"],
    ["Vorschau des Entwurfs. Freigeben geht erst nach der Übernahme.", "Anteprima della bozza. L’approvazione è possibile solo dopo l’applicazione.", "Preview of the draft. Approval is only possible once it is applied.", "Aperçu de l’ébauche. La validation n’est possible qu’après l’application."],
    // DET-06: Beschriftung und Entwurf für eine Detailserie
    ["Maße und Texte lassen sich ziehen. Ein Rechtsklick ordnet sie wieder automatisch an.", "Quote e testi si possono trascinare. Un clic destro li ridispone automaticamente.", "Dimensions and texts can be dragged. A right click arranges them automatically again.", "Les cotes et les textes se déplacent à la souris. Un clic droit les replace automatiquement."],
    ["Unbekannter Maßstab.", "Scala sconosciuta.", "Unknown scale.", "Échelle inconnue."],
    ["Vorschlag für die Detailserie. Freigegeben wird unter „Fensterdetails“.", "Proposta per la serie di dettagli. L’approvazione avviene in «Fensterdetails».", "Proposal for the detail series. Approval takes place under “Fensterdetails”.", "Proposition pour la série de détails. La validation se fait sous « Fensterdetails »."],
    ["In den Vorschlag übernehmen", "Aggiungi alla proposta", "Add to the proposal", "Ajouter à la proposition"],
    ["Der Vorschlag wurde entfernt.", "La proposta è stata rimossa.", "The proposal has been removed.", "La proposition a été supprimée."],
    ["Name der Fachperson", "Nome del tecnico", "Name of the specialist", "Nom du spécialiste"],
    ["Freigeben", "Approva", "Approve", "Valider"],
    ["Vorschlag, nicht freigegeben.", "Proposta, non approvata.", "Proposal, not approved.", "Proposition, non validée."],
    ["Geometrische Prüfung der eingegebenen Angaben. Feuchte, Luftdichtheit und Schlagregen weist KIONOV.buildingphysics nach.", "Controllo geometrico dei dati inseriti. Umidità, tenuta all’aria e pioggia battente si verificano in KIONOV.buildingphysics.", "Geometric check of the entered data. Moisture, airtightness and driving rain are verified in KIONOV.buildingphysics.", "Contrôle géométrique des données saisies. L’humidité, l’étanchéité à l’air et la pluie battante se justifient dans KIONOV.buildingphysics."],
    ["Geometrische Prüfung der eingegebenen Angaben. Die Tragfähigkeit der Befestigung wird hier nicht berechnet.", "Controllo geometrico dei dati inseriti. La capacità portante del fissaggio non viene calcolata qui.", "Geometric check of the entered data. The load-bearing capacity of the fixing is not calculated here.", "Contrôle géométrique des données saisies. La capacité portante de la fixation n’est pas calculée ici."],
    ["mm", "mm", "mm", "mm"],
    ["mm · keine Zahl", "mm · non è un numero", "mm · not a number", "mm · pas un nombre"],
    ["offen", "da definire", "open", "à définir"],
    ["Dokument, Abschnitt, Stand", "Documento, sezione, versione", "Document, section, version", "Document, section, version"],
    ["Einbauanleitung, Stand", "Istruzioni di posa, versione", "Installation instructions, version", "Notice de pose, version"],
    ["Anleitung, Zulassung, Stand", "Istruzioni, benestare, versione", "Instructions, approval, version", "Notice, agrément, version"],
    ["Montageanleitung, Stand", "Istruzioni di montaggio, versione", "Mounting instructions, version", "Notice de montage, version"],
    ["Produkt oder Bauart", "Prodotto o tipo", "Product or type", "Produit ou type"],
    ["Unterer Anschluss", "Raccordo inferiore", "Bottom connection", "Raccord inférieur"],
    ["Schwelle, Abdichtung, Dämmung", "Soglia, sigillatura, isolante", "Threshold, sealing, insulation", "Seuil, étanchéité, isolation"],
    ["Für alle Anschlüsse", "Per tutti i nodi", "For all connections", "Pour tous les raccords"],
    ["Dämmung der Fuge", "Isolante del giunto", "Joint insulation", "Isolation du joint"],
    ["Stoff und Ausführung", "Materiale ed esecuzione", "Material and execution", "Matériau et exécution"],
    ["Schicht der Wand", "Strato della parete", "Layer of the wall", "Couche de la paroi"],
    ["Ständer neben der Öffnung", "Montante accanto all’apertura", "Stud beside the opening", "Montant à côté de la baie"],
    ["Vorwandmontage", "Posa in aggetto", "Forward mounting", "Pose en avancée"],
    ["nur falls vorhanden", "solo se presente", "only if present", "seulement si présent"],
    ["Tiefe vor der Tragschicht", "Profondità davanti alla struttura", "Depth in front of the core", "Profondeur devant la structure"],
    ["Kasten einbinden", "Raccordo del cassonetto", "Connect the box", "Raccord du coffre"],
    ["Anforderungen", "Requisiti", "Requirements", "Exigences"],
    ["Beleg aus buildingphysics", "Riferimento da buildingphysics", "Reference from buildingphysics", "Référence de buildingphysics"],
    ["Befestigung des Rahmens", "Fissaggio del telaio", "Fixing of the frame", "Fixation du cadre"],
    ["Hier nicht vorgesehen", "Qui non previsto", "Not intended here", "Non prévu ici"],
    ["Achse ab Außenkante Rahmen", "Asse dal bordo esterno telaio", "Axis from outer frame edge", "Axe depuis le bord ext. du cadre"],
    ["Randabstand im Grund", "Distanza dal bordo nel supporto", "Edge distance in the substrate", "Distance au bord dans le support"],
    ["Unterbau der Schwelle", "Sottostruttura della soglia", "Substructure of the threshold", "Sous-structure du seuil"],
    ["Konsole bis Rohdecke", "Mensola fino al solaio grezzo", "Bracket down to the slab", "Console jusqu’à la dalle brute"],
    ["Einbauhöhe bis UK Kasten", "Altezza di posa fino a sotto cassonetto", "Installation height to box bottom", "Hauteur de pose jusqu’au bas du coffre"],
    ["Wartung", "Manutenzione", "Maintenance", "Entretien"],
    ["Kasten, Führung oder Laden", "Cassonetto, guida o persiana", "Box, guide rail or shutter", "Coffre, coulisse ou volet"],
    ["Quelle der Maße", "Fonte delle misure", "Source of the dimensions", "Source des cotes"],
    ["Tragfähigkeit für alle Anschlüsse", "Capacità portante per tutti i nodi", "Load-bearing capacity for all connections", "Capacité portante pour tous les raccords"],
    ["Lasten", "Carichi", "Loads", "Charges"],
    ["Einwirkungen mit eigenen Worten", "Azioni con parole proprie", "Actions in your own words", "Actions en vos propres termes"],
    ["Zulassung oder Tragwerksplanung", "Benestare o progetto strutturale", "Approval or structural design", "Agrément ou étude de structure"],
    // Meldungen
    ["Diese Öffnung gibt es nicht mehr.", "Questa apertura non esiste più.", "This opening no longer exists.", "Cette baie n’existe plus."],
    ["Die Bezugswand der Öffnung fehlt.", "Manca la parete di riferimento dell’apertura.", "The host wall of the opening is missing.", "La paroi de référence de la baie manque."],
    ["Fenster oder Bezugswand fehlt.", "Manca la finestra o la parete di riferimento.", "Window or host wall is missing.", "La fenêtre ou la paroi de référence manque."],
    ["Die Öffnung liegt in einer Innenwand. Dort gibt es keinen äußeren Anschluss.", "L’apertura si trova in una parete interna. Lì non esiste un nodo esterno.", "The opening is in an internal wall. There is no outer connection there.", "La baie se trouve dans une paroi intérieure. Il n’y a pas de raccord extérieur."],
    ["Der Vorschlag gehört zu einem älteren Modellstand. Nichts wurde geändert.", "La proposta si riferisce a uno stato precedente del modello. Nulla è stato modificato.", "The proposal belongs to an earlier model state. Nothing was changed.", "La proposition se rapporte à un état antérieur du modèle. Rien n’a été modifié."],
    ["Der Anschluss hat keine Fachdaten.", "Il nodo non ha dati tecnici.", "The connection has no technical data.", "Le raccord n’a pas de données techniques."],
    ["Rohbau oder Stock fehlt im Anschluss.", "Nel nodo mancano il grezzo o il telaio.", "Structure or frame is missing in the connection.", "Le brut ou le dormant manque dans le raccord."],
    ["Die Rohbauhöhen des Fensters fehlen.", "Mancano le quote grezze della finestra.", "The structural levels of the window are missing.", "Les niveaux bruts de la fenêtre manquent."],
    ["Hier ist nichts eingegeben.", "Qui non è stato inserito nulla.", "Nothing is entered here.", "Rien n’est saisi ici."],
    ["Der Anschluss hat sich geändert. Bitte den neuen Stand prüfen.", "Il nodo è cambiato. Verificare il nuovo stato.", "The connection has changed. Please check the new state.", "Le raccord a changé. Veuillez vérifier le nouvel état."],
    ["Eine Freigabe braucht den Namen der Fachperson.", "Per l’approvazione serve il nome del tecnico.", "Approval requires the name of the specialist.", "La validation exige le nom du spécialiste."],
    ["Größter Abstand: Unter 50 mm liegt das Maß außerhalb des Eingabebereichs.", "Interasse massimo: sotto 50 mm la misura è fuori dal campo di immissione.", "Maximum spacing: below 50 mm the value is outside the input range.", "Entraxe maximal : en dessous de 50 mm, la valeur sort de la plage de saisie."],
];

/// Sätze mit Lücken. Im deutschen Muster steht die Art der Lücke:
/// `{z}` Zahl, Spanne oder Zahlenliste, `{b}` Fachbegriff aus [`WORTE`], `{l}`
/// Liste davon, `{n}` Fachbegriff oder eigener Name, `{k}` dasselbe im
/// Satzinneren, `{f}` freier Text im Wortlaut, `{s}` ein weiterer Satz. Die
/// Übersetzungen nennen die Lücken nach ihrer Reihenfolge. Das erste passende
/// Muster gilt, allgemeine stehen deshalb am Ende.
pub(super) const VORLAGEN: &[[&str; 4]] = &[
    // Lage einer Fundstelle
    ["{z} mm ab Außenfläche, Höhe {z} mm über Fertigboden", "{0} mm dalla superficie esterna, quota {1} mm sul pavimento finito", "{0} mm from the outer face, level {1} mm above finished floor", "{0} mm depuis la face extérieure, niveau {1} mm au-dessus du sol fini"],
    ["{b}, {z} mm ab Außenfläche, {z} mm ab Rohbaukante", "{0}, {1} mm dalla superficie esterna, {2} mm dal bordo grezzo", "{0}, {1} mm from the outer face, {2} mm from the structural edge", "{0}, {1} mm depuis la face extérieure, {2} mm depuis le bord brut"],
    // Grundlagen aus dem Modell
    ["Der Aufbau ergibt {z} mm, die Wand ist {z} mm dick.", "La stratigrafia misura {0} mm, la parete è spessa {1} mm.", "The build-up adds up to {0} mm, the wall is {1} mm thick.", "La composition mesure {0} mm, la paroi a une épaisseur de {1} mm."],
    ["Der Sturz ragt {z} mm über die Wand.", "L’architrave sporge di {0} mm sopra la parete.", "The lintel projects {0} mm above the wall.", "Le linteau dépasse la paroi de {0} mm."],
    ["{b} {z} mm verdeckt den ganzen Rahmen.", "{0} {1} mm copre tutto il telaio.", "{0} {1} mm covers the whole frame.", "{0} {1} mm couvre tout le cadre."],
    ["{b} {z} mm ohne eigene Eingabe, aus: {b}.", "{0} {1} mm senza dato proprio, da: {2}.", "{0} {1} mm without its own entry, from: {2}.", "{0} {1} mm sans saisie propre, d’après : {2}."],
    ["{b} {z} mm ohne Quelle.", "{0} {1} mm senza fonte.", "{0} {1} mm without source.", "{0} {1} mm sans source."],
    // Dämmung und Abdichtung
    ["Die Dämmung überdeckt den Rahmen nicht. Anschlag {z} mm, davon {z} mm Putz.", "L’isolante non copre il telaio. Battuta {0} mm, di cui {1} mm di intonaco.", "The insulation does not overlap the frame. Overlap {0} mm, of which {1} mm render.", "L’isolation ne recouvre pas le cadre. Recouvrement {0} mm, dont {1} mm d’enduit."],
    ["{b} endet bei {z} mm, der Rahmen beginnt bei {z} mm. Dazwischen fehlt die Dämmung.", "{0}: fine a {1} mm, il telaio inizia a {2} mm. In mezzo manca l’isolante.", "{0} ends at {1} mm, the frame starts at {2} mm. The insulation is missing in between.", "{0} : fin à {1} mm, le cadre commence à {2} mm. L’isolation manque entre les deux."],
    ["Die Dämmung der {z} mm breiten Fuge ist nicht festgelegt.", "L’isolante del giunto largo {0} mm non è definito.", "The insulation of the {0} mm wide joint is not defined.", "L’isolation du joint de {0} mm de large n’est pas définie."],
    ["{b}, {z} mm auf dem Rahmen", "{0}, {1} mm sul telaio", "{0}, {1} mm on the frame", "{0}, {1} mm sur le cadre"],
    ["{b} ist nicht festgelegt.", "{0}: non definito.", "{0} is not defined.", "{0} : non défini."],
    ["Angaben fehlen: {l}.", "Dati mancanti: {0}.", "Missing data: {0}.", "Données manquantes : {0}."],
    ["Der Rahmen endet bei {z} mm, {k} bei {z} mm. Innen bleibt kein Grund.", "Il telaio termina a {0} mm, {1} a {2} mm. All’interno non resta supporto.", "The frame ends at {0} mm, {1} at {2} mm. No substrate remains inside.", "Le cadre s’arrête à {0} mm, {1} à {2} mm. Aucun support ne reste à l’intérieur."],
    ["Der Rahmen endet bei {z} mm in der Dämmebene, der feste Grund beginnt bei {z} mm.", "Il telaio termina a {0} mm nello strato isolante, il supporto solido inizia a {1} mm.", "The frame ends at {0} mm in the insulation layer, the solid substrate starts at {1} mm.", "Le cadre s’arrête à {0} mm dans la couche isolante, le support solide commence à {1} mm."],
    ["Auf der Laibung sind {z} mm frei, nötig sind {z} mm.", "Sulla spalletta sono liberi {0} mm, ne servono {1} mm.", "{0} mm are free on the reveal, {1} mm are needed.", "{0} mm sont libres sur le tableau, il en faut {1} mm."],
    ["Die luftdichte Ebene der Wand ist nicht festgelegt. Bekannt ist nur: {k}.", "Lo strato di tenuta all’aria della parete non è definito. È noto solo: {0}.", "The airtight layer of the wall is not defined. Only known: {0}.", "La couche étanche à l’air de la paroi n’est pas définie. Seule donnée connue : {0}."],
    ["Neben dem Rahmen ({z} bis {z} mm) liegt kein fester Grund. Er reicht von {z} bis {z} mm.", "Accanto al telaio (da {0} a {1} mm) non c’è un supporto solido. Il supporto va da {2} a {3} mm.", "There is no solid substrate beside the frame ({0} to {1} mm). It extends from {2} to {3} mm.", "Il n’y a pas de support solide à côté du cadre ({0} à {1} mm). Il s’étend de {2} à {3} mm."],
    ["Beide Bänder brauchen {z} mm auf dem Rahmen. Er ist {z} mm tief.", "I due nastri richiedono {0} mm sul telaio, profondo {1} mm.", "Both tapes need {0} mm on the frame. It is {1} mm deep.", "Les deux bandes demandent {0} mm sur le cadre. Il a une profondeur de {1} mm."],
    ["{b}: Ständer oder Laibungsprofil neben der Öffnung ist nicht festgelegt.", "{0}: montante o profilo di spalletta accanto all’apertura non definito.", "{0}: stud or reveal profile beside the opening is not defined.", "{0} : montant ou profil de tableau à côté de la baie non défini."],
    ["Die Vorwandmontage ragt {z} mm vor die Dämmschicht.", "La posa in aggetto sporge di {0} mm oltre lo strato isolante.", "The forward mounting projects {0} mm beyond the insulation layer.", "La pose en avancée dépasse la couche isolante de {0} mm."],
    ["Der {z} mm hohe Verschattungskasten unterbricht den Anschluss. Dämmung und Abdichtung rundherum sind nicht festgelegt.", "Il cassonetto alto {0} mm interrompe il nodo. Isolamento e sigillatura attorno non sono definiti.", "The {0} mm high shading box interrupts the connection. Insulation and sealing around it are not defined.", "Le coffre de {0} mm de haut interrompt le raccord. L’isolation et l’étanchéité autour ne sont pas définies."],
    ["Der {z} mm hohe Verschattungskasten liegt vor dem Rahmen. Dämmung und Abdichtung rundherum sind nicht festgelegt.", "Il cassonetto alto {0} mm si trova davanti al telaio. Isolamento e sigillatura attorno non sono definiti.", "The {0} mm high shading box sits in front of the frame. Insulation and sealing around it are not defined.", "Le coffre de {0} mm de haut se trouve devant le cadre. L’isolation et l’étanchéité autour ne sont pas définies."],
    ["Zwischen Rahmen und Rohdecke liegen {z} mm Fuge und Bodenaufbau. Der untere Anschluss ist nicht festgelegt.", "Tra telaio e solaio grezzo ci sono {0} mm di giunto e pavimento. Il raccordo inferiore non è definito.", "Between frame and structural slab there are {0} mm of joint and floor build-up. The bottom connection is not defined.", "Entre le cadre et la dalle brute se trouvent {0} mm de joint et de plancher. Le raccord inférieur n’est pas défini."],
    // Befestigung und Sonnenschutz
    ["Die Achse liegt {z} mm ab Außenkante, der Rahmen ist {z} mm tief.", "L’asse si trova a {0} mm dal bordo esterno, il telaio è profondo {1} mm.", "The axis is {0} mm from the outer edge, the frame is {1} mm deep.", "L’axe se trouve à {0} mm du bord extérieur, le cadre a une profondeur de {1} mm."],
    ["Zwei Eckabstände von {z} mm passen nicht auf {z} mm Stock.", "Due distanze dall’angolo di {0} mm non stanno su {1} mm di telaio.", "Two corner distances of {0} mm do not fit on a {1} mm frame.", "Deux distances à l’angle de {0} mm ne tiennent pas sur {1} mm de dormant."],
    ["{z} Felder: Zusätzliche Punkte an den Pfosten nach Einbauanleitung prüfen.", "{0} campi: verificare punti aggiuntivi ai montanti secondo le istruzioni di posa.", "{0} panels: check additional points at the mullions according to the installation instructions.", "{0} travées : vérifier les points supplémentaires aux meneaux selon la notice de pose."],
    ["Bis zur Rohdecke sind es {z} mm. Konsole oder Unterbau der Schwelle ist nicht festgelegt.", "Fino al solaio grezzo ci sono {0} mm. Mensola o sottostruttura della soglia non definita.", "It is {0} mm down to the structural slab. Bracket or substructure of the threshold is not defined.", "Il y a {0} mm jusqu’à la dalle brute. La console ou la sous-structure du seuil n’est pas définie."],
    ["Die Achse bei {z} mm liegt in der Schicht {k}. Fester Grund reicht von {z} bis {z} mm.", "L’asse a {0} mm si trova nello strato {1}. Il supporto solido va da {2} a {3} mm.", "The axis at {0} mm lies in the layer {1}. Solid substrate extends from {2} to {3} mm.", "L’axe à {0} mm se trouve dans la couche {1}. Le support solide s’étend de {2} à {3} mm."],
    ["{z} mm Abstand zum Rand der Schicht {k}, nötig sind {z} mm.", "{0} mm di distanza dal bordo dello strato {1}, ne servono {2} mm.", "{0} mm distance to the edge of the layer {1}, {2} mm are needed.", "{0} mm de distance au bord de la couche {1}, il en faut {2} mm."],
    ["{b}: Ständer oder Laibungsprofil als Befestigungsgrund ist nicht festgelegt.", "{0}: montante o profilo di spalletta come supporto di fissaggio non definito.", "{0}: stud or reveal profile as fixing substrate is not defined.", "{0} : montant ou profil de tableau comme support de fixation non défini."],
    ["Die Verankerung braucht {z} mm, das Bauteil ist dort {z} mm hoch.", "L’ancoraggio richiede {0} mm, lì l’elemento è alto {1} mm.", "The anchorage needs {0} mm, the component is {1} mm high there.", "L’ancrage demande {0} mm, l’élément y mesure {1} mm de haut."],
    ["Die Befestigung läuft bei {z} mm Tiefe {z} mm durch den {k}.", "A {0} mm di profondità il fissaggio attraversa per {1} mm: {2}.", "At a depth of {0} mm the fixing runs {1} mm through the {2}.", "À {0} mm de profondeur, la fixation traverse sur {1} mm : {2}."],
    ["{b} und {k} beanspruchen {z} mm desselben Raums.", "{0} e {1} occupano {2} mm dello stesso spazio.", "{0} and {1} occupy {2} mm of the same space.", "{0} et {1} occupent {2} mm du même espace."],
    ["Einbauraum: Höhe {z} mm vorhanden, nötig sind {z} mm.", "Spazio di posa: altezza disponibile {0} mm, ne servono {1} mm.", "Installation space: height {0} mm available, {1} mm needed.", "Espace de pose : hauteur disponible {0} mm, il en faut {1} mm."],
    ["Einbauraum: Tiefe {z} mm vorhanden, nötig sind {z} mm.", "Spazio di posa: profondità disponibile {0} mm, ne servono {1} mm.", "Installation space: depth {0} mm available, {1} mm needed.", "Espace de pose : profondeur disponible {0} mm, il en faut {1} mm."],
    // Die Wartungsseite steht fest im Muster. Eine Lücke davor nähme die Art der
    // Fundstelle auf, und „Wartung von innen: Mauerwerk“ gälte als ein Name.
    ["Wartung von außen: {k} ragt {z} mm in den Wartungsraum.", "Manutenzione dall’esterno: {0} sporge di {1} mm nello spazio di manutenzione.", "Maintenance from outside: {0} projects {1} mm into the maintenance space.", "Entretien par l’extérieur : {0} dépasse de {1} mm dans l’espace d’entretien."],
    ["Wartung von innen: {k} ragt {z} mm in den Wartungsraum.", "Manutenzione dall’interno: {0} sporge di {1} mm nello spazio di manutenzione.", "Maintenance from inside: {0} projects {1} mm into the maintenance space.", "Entretien par l’intérieur : {0} dépasse de {1} mm dans l’espace d’entretien."],
    ["Wartung von unten: {k} ragt {z} mm in den Wartungsraum.", "Manutenzione dal basso: {0} sporge di {1} mm nello spazio di manutenzione.", "Maintenance from below: {0} projects {1} mm into the maintenance space.", "Entretien par le bas : {0} dépasse de {1} mm dans l’espace d’entretien."],
    ["{b}, Angaben fehlen: {l}.", "{0}, dati mancanti: {1}.", "{0}, missing data: {1}.", "{0}, données manquantes : {1}."],
    ["Die Führungsschiene steht {z} mm vor der Fassade.", "La guida laterale sporge di {0} mm dalla facciata.", "The guide rail projects {0} mm from the façade.", "La coulisse dépasse de {0} mm de la façade."],
    ["{z} Punkt bei {z} mm ab Stockecke", "{0} punto a {1} mm dall’angolo del telaio", "{0} point at {1} mm from the frame corner", "{0} point à {1} mm de l’angle du dormant"],
    ["{z} Punkte bei {z} mm ab Stockecke", "{0} punti a {1} mm dall’angolo del telaio", "{0} points at {1} mm from the frame corner", "{0} points à {1} mm de l’angle du dormant"],
    // Beschriftung und Fuß der Zeichnung
    ["{n} · {z} Punkt", "{0} · {1} punto", "{0} · {1} point", "{0} · {1} point"],
    ["{n} · {z} Punkte", "{0} · {1} punti", "{0} · {1} points", "{0} · {1} points"],
    ["{b} · {z} mm", "{0} · {1} mm", "{0} · {1} mm", "{0} · {1} mm"],
    ["{z} × {z} mm", "{0} × {1} mm", "{0} × {1} mm", "{0} × {1} mm"],
    ["{z} mm", "{0} mm", "{0} mm", "{0} mm"],
    ["{b}: freigegeben von {f}", "{0}: approvato da {1}", "{0}: approved by {1}", "{0} : validé par {1}"],
    ["{b}: Freigabe veraltet", "{0}: approvazione superata", "{0}: approval outdated", "{0} : validation périmée"],
    ["{b}: Vorschlag, nicht freigegeben", "{0}: proposta, non approvata", "{0}: proposal, not approved", "{0} : proposition, non validée"],
    ["{b}: {z} offen, Freigabe veraltet", "{0}: {1} da definire, approvazione superata", "{0}: {1} open, approval outdated", "{0} : {1} à définir, validation périmée"],
    ["{b}: {z} offen", "{0}: {1} da definire", "{0}: {1} open", "{0} : {1} à définir"],
    // Fenster und Meldungen
    ["Anschluss ausarbeiten · {f}", "Elaborare il nodo · {0}", "Work out connection · {0}", "Élaborer le raccord · {0}"],
    ["Anschluss ausarbeiten geschlossen. {s}", "Elaborazione del nodo chiusa. {0}", "Connection window closed. {0}", "Fenêtre du raccord fermée. {0}"],
    ["Befestigungsgrund: {n}", "Supporto di fissaggio: {0}", "Fixing substrate: {0}", "Support de fixation : {0}"],
    ["Noch {z} Punkte bis zur Freigabe.", "Punti aperti prima dell’approvazione: {0}.", "Open points before approval: {0}.", "Points ouverts avant la validation : {0}."],
    ["Freigegeben von {f}.", "Approvato da {0}.", "Approved by {0}.", "Validé par {0}."],
    ["Freigabe von {f} ist veraltet. Modell oder Angaben haben sich geändert.", "L’approvazione di {0} è superata. Il modello o i dati sono cambiati.", "The approval by {0} is outdated. The model or the data have changed.", "La validation par {0} est périmée. Le modèle ou les données ont changé."],
    ["{f} · {b} übernommen. Strg+Z nimmt es zurück.", "{0} · {1}: applicato. Ctrl+Z annulla.", "{0} · {1} applied. Ctrl+Z undoes it.", "{0} · {1} : appliqué. Ctrl+Z annule."],
    ["{f} · {b} freigegeben. Strg+Z nimmt es zurück.", "{0} · {1}: approvato. Ctrl+Z annulla.", "{0} · {1} approved. Ctrl+Z undoes it.", "{0} · {1} : validé. Ctrl+Z annule."],
    ["Öffnung {z} · Eingaben zum Anschluss entfernt. Strg+Z nimmt es zurück.", "Apertura {0} · Dati del nodo rimossi. Ctrl+Z annulla.", "Opening {0} · Connection entries removed. Ctrl+Z undoes it.", "Baie {0} · Données du raccord supprimées. Ctrl+Z annule."],
    ["{f} hat sich geändert. Vorschlag neu erstellen.", "{0}: è cambiato. Creare una nuova proposta.", "{0} has changed. Create the proposal again.", "{0} a changé. Créer une nouvelle proposition."],
    ["{f} hat noch einen laufenden Auftrag.", "{0}: un incarico è ancora in corso.", "{0} still has a running task.", "{0} : une tâche est encore en cours."],
    ["{f}: Die Rahmentiefe {z} mm kommt aus dem Fenstertyp. Bitte dort ändern oder im Vorschlag zurücksetzen.", "{0}: la profondità del telaio di {1} mm deriva dal tipo di finestra. Modificarla lì o ripristinarla nella proposta.", "{0}: the frame depth of {1} mm comes from the window type. Change it there or reset it in the proposal.", "{0} : la profondeur du cadre de {1} mm provient du type de fenêtre. La modifier là ou la rétablir dans la proposition."],
    ["{f}: Keine Änderung.", "{0}: nessuna modifica.", "{0}: no change.", "{0} : aucune modification."],
    ["{f}: Mit diesen Freiräumen bleibt keine Öffnung. Rohbau {z} × {z} mm, Stock {z} × {z} mm.", "{0}: con questi spazi non resta alcuna apertura. Grezzo {1} × {2} mm, telaio {3} × {4} mm.", "{0}: no opening remains with these clearances. Structure {1} × {2} mm, frame {3} × {4} mm.", "{0} : aucune baie ne reste avec ces jeux. Brut {1} × {2} mm, dormant {3} × {4} mm."],
    ["Noch nicht freigabefähig, {z} offen. {s}", "Non ancora approvabile, {0} da definire. {1}", "Not ready for approval, {0} open. {1}", "Pas encore validable, {0} à définir. {1}"],
    ["{b} ist kein Anschluss einer Öffnung.", "{0}: non è un nodo di un’apertura.", "{0} is not a connection of an opening.", "{0} : ce n’est pas un raccord de baie."],
    ["{b}: Der Text ist länger als {z} Zeichen.", "{0}: il testo supera {1} caratteri.", "{0}: the text is longer than {1} characters.", "{0} : le texte dépasse {1} caractères."],
    ["{b}: Das Maß liegt außerhalb des Eingabebereichs 0 bis {z} mm.", "{0}: la misura è fuori dal campo di immissione da 0 a {1} mm.", "{0}: the value is outside the input range 0 to {1} mm.", "{0} : la valeur sort de la plage de saisie de 0 à {1} mm."],
    ["Offen · {b}: {s}", "Da definire · {0}: {1}", "Open · {0}: {1}", "À définir · {0} : {1}"],
    // Zusammengesetzte Überschriften
    ["{b} · {b}: {s}", "{0} · {1}: {2}", "{0} · {1}: {2}", "{0} · {1} : {2}"],
    ["{b}: {s}", "{0}: {1}", "{0}: {1}", "{0} : {1}"],
    ["{b} · {b}", "{0} · {1}", "{0} · {1}", "{0} · {1}"],
    // Beginnt mit einem Produktnamen, deshalb nach den Überschriften
    ["{f} ist {z} mm breit. Nötig sind {z} + {z} + {z} = {z} mm für Rahmen, Fuge und Bauteil.", "{0} è largo {1} mm. Servono {2} + {3} + {4} = {5} mm per telaio, giunto e struttura.", "{0} is {1} mm wide. {2} + {3} + {4} = {5} mm are needed for frame, joint and structure.", "{0} mesure {1} mm de large. Il faut {2} + {3} + {4} = {5} mm pour cadre, joint et support."],
];

type Luecken<'a> = Vec<(char, &'a str)>;

fn ist_zahl(t: &str) -> bool {
    t.chars().any(|c| c.is_ascii_digit())
        && t.replace(" bis ", " ").chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | ' '))
}

/// Prüft einen Text gegen ein deutsches Muster und sammelt die Lücken.
fn passt<'a>(muster: &str, text: &'a str, luecken: &mut Luecken<'a>) -> bool {
    let Some((vorn, rest)) = muster.split_once('{') else { return muster == text };
    let (Some(text), Some((art, danach))) = (text.strip_prefix(vorn), rest.split_once('}')) else { return false };
    let art = art.chars().next().unwrap_or('f');
    let gueltig = |t: &str| match art {
        'z' => ist_zahl(t),
        'b' => wort(t).is_some(),
        'l' => t.split(", ").all(|t| wort(t).is_some()),
        _ => !t.is_empty(),
    };
    // Bis zum nächsten festen Stück, am Ende der ganze Rest.
    let fest = danach.split('{').next().unwrap_or_default();
    if fest.is_empty() {
        let gut = danach.is_empty() && gueltig(text);
        if gut {
            luecken.push((art, text));
        }
        return gut;
    }
    for (i, _) in text.match_indices(fest) {
        if gueltig(&text[..i]) {
            luecken.push((art, &text[..i]));
            if passt(danach, &text[i..], luecken) {
                return true;
            }
            luecken.pop();
        }
    }
    false
}
fn vorlage(text: &str) -> Option<(&'static [&'static str; 4], Luecken<'_>)> {
    VORLAGEN.iter().find_map(|zeile| {
        let mut luecken = Vec::new();
        passt(zeile[0], text, &mut luecken).then_some((zeile, luecken))
    })
}
fn wort(text: &str) -> Option<&'static [&'static str; 4]> {
    WORTE.iter().find(|zeile| zeile[0] == text)
}

/// Kleiner Anfangsbuchstabe im Satzinneren. Kürzel wie „CLT“ bleiben.
fn klein(t: &str) -> String {
    let mut zeichen = t.chars();
    let erstes = zeichen.next();
    match (erstes, zeichen.clone().next()) {
        (Some(a), Some(b)) if b.is_lowercase() => a.to_lowercase().chain(zeichen).collect(),
        _ => t.to_owned(),
    }
}

/// Setzt die Lücken in eine Zeile der Tabelle ein.
fn einsetzen(muster: &str, werte: &[String]) -> String {
    let (mut aus, mut rest, mut n) = (String::new(), muster, 0usize);
    while let Some((vorn, danach)) = rest.split_once('{') {
        let (lage, hinten) = danach.split_once('}').unwrap_or((danach, ""));
        aus.push_str(vorn);
        // Übersetzungen nennen die Lücke, das deutsche Muster zählt mit.
        aus.push_str(werte.get(lage.parse().unwrap_or(n)).map_or("", String::as_str));
        n += 1;
        rest = hinten;
    }
    aus.push_str(rest);
    aus
}

/// Texte dieses Moduls in der gewählten Sprache.
pub(super) trait Texte {
    /// Fester Text der Oberfläche. Fehlt er in der Tabelle, fällt das in jedem
    /// Test auf, der die Stelle zeigt.
    fn wort(self, de: &'static str) -> &'static str;
    /// Erzeugter Satz mit Maßen und Namen. Unbekannte Texte bleiben deutsch.
    fn satz(self, de: &str) -> String;
    /// Zahl, Spanne oder Zahlenliste.
    fn zahl(self, de: &str) -> String;
    /// Freier Name mit angehängtem Maß, etwa „Probeband · 92,5 mm“.
    fn name_mit_mass(self, de: &str) -> String;
}
impl Texte for Sprache {
    fn wort(self, de: &'static str) -> &'static str {
        let zeile = wort(de);
        #[cfg(test)]
        assert!(zeile.is_some(), "Übersetzung fehlt: {de}");
        zeile.map_or(de, |z| z[self.lang.min(3)])
    }
    fn satz(self, de: &str) -> String {
        let lang = self.lang.min(3);
        if lang == 0 && self.zahlen != 2 {
            return de.to_owned();
        }
        if let Some(z) = wort(de) {
            return z[lang].to_owned();
        }
        let Some((zeile, luecken)) = vorlage(de) else { return de.to_owned() };
        let begriff = |t: &str| wort(t).map_or_else(|| t.to_owned(), |z| z[lang].to_owned());
        let werte: Vec<String> = luecken
            .into_iter()
            .map(|(art, t)| match art {
                'z' => self.zahl(t),
                'b' | 'n' => begriff(t),
                'k' if lang > 0 && wort(t).is_some() => klein(&begriff(t)),
                'k' => begriff(t),
                'l' => t.split(", ").map(begriff).collect::<Vec<_>>().join(", "),
                's' => self.satz(t),
                _ => t.to_owned(),
            })
            .collect();
        einsetzen(zeile[lang], &werte)
    }
    fn zahl(self, de: &str) -> String {
        let t = de.replace(" bis ", [" bis ", " a ", " to ", " à "][self.lang.min(3)]);
        if self.zahlen != 2 {
            return t;
        }
        let zeichen: Vec<char> = t.chars().collect();
        let ziffer = |i: usize| zeichen.get(i).is_some_and(char::is_ascii_digit);
        let punkt = |(i, c): (usize, &char)| if *c == ',' && i > 0 && ziffer(i - 1) && ziffer(i + 1) { '.' } else { *c };
        zeichen.iter().enumerate().map(punkt).collect()
    }
    fn name_mit_mass(self, de: &str) -> String {
        match de.rsplit_once(" · ") {
            Some((name, mass)) if mass.strip_suffix(" mm").is_some_and(ist_zahl) => {
                format!("{name} · {}", self.zahl(mass))
            }
            _ => de.to_owned(),
        }
    }
}

/// Teile eines erzeugten Textes ohne Eintrag in den Tabellen.
#[cfg(test)]
pub(super) fn offen(de: &str) -> Vec<String> {
    if wort(de).is_some() {
        return vec![];
    }
    let Some((_, luecken)) = vorlage(de) else { return vec![de.to_owned()] };
    luecken
        .into_iter()
        .flat_map(|(art, t)| match art {
            'k' | 'n' if wort(t).is_none() => vec![t.to_owned()],
            's' => offen(t),
            _ => vec![],
        })
        .collect()
}
