//! Sitzung für gezielt gestartete Wandgespräche. Keine Kontodaten im UI-Verlauf.
use super::{netz, sitzung, Abbruch, Key, Konto, Resultat};
const MODEL: &str = "gpt-6.3-astra";
#[derive(Clone)]
pub(crate) struct Account(Option<Key>, usize, Option<super::anbieter::Provider>);
impl Account {
    pub(crate) fn endpoint_label(&self)->Option<String>{self.2.as_ref().map(|p|format!("{} · {}",p.label(),p.model))}
    pub(crate) fn number(&self) -> usize { self.1 + 1 }
}
impl Konto {
    pub(crate) fn astra_account(&self) -> Resultat<Account> {
        if self.showing() || self.work.is_some() || self.running() {
            return Err("Kontovorgang läuft.".into());
        }
        if self.manual(){return Err("KI ist ausgeschaltet.".into())}
        if let Some(p)=self.endpoint_provider(){return Ok(Account(None,0,Some(p.clone())))}
        let (key, index) = sitzung::astra_choice()?;
        if self.loaded && !self.profile().is_some_and(|p| p.key == key && p.allowed && p.logged_in) {
            return Err("Für den KI-Agenten das gewünschte Konto wählen oder Konten neu laden.".into());
        }
        Ok(Account(Some(key), index,None))
    }
}
#[cfg(test)]
pub(crate) fn test_account(k: &Konto) -> Resultat<Account> {
    let Ok(value) = std::env::var("KIONOV_TEST_ACCOUNT_INDEX") else {
        return k.astra_account();
    };
    let n = value
        .parse::<usize>()
        .ok()
        .and_then(|i| i.checked_sub(1))
        .ok_or("Ungültige Kontonummer.")?;
    let list = sitzung::profiles()?;
    let p = list
        .get(n)
        .filter(|p| p.allowed && p.logged_in)
        .ok_or("Kein aktives Konto an dieser Position.")?;
    Ok(Account(Some(p.key.clone()), n,None))
}
#[derive(Default)]
pub(crate) struct Cancel(Abbruch);
impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.stop()
    }
}
pub(crate) struct Reply {
    pub text: String,
    pub tokens: u64,
}
#[derive(Clone,Copy)]
pub(crate) enum Subject{Wall,Slab,Kitchen,Cabinet}
impl Account {
    #[cfg(test)]
    pub(crate) fn test_layout(&self,rules:&str,instruction:&str)->Resultat<Reply>{
        let cancel=Abbruch::default();
        let token=sitzung::access(self.0.as_ref().ok_or("Konto fehlt.")?,&cancel)?;
        if !netz::models(&token)?.iter().any(|m|m.slug==MODEL) {return Err("GPT-6.3 Astra nicht verfügbar.".into())}
        let (text,r)=netz::measured(&token,MODEL,rules,instruction,&cancel)?;
        if !r.model.as_deref().is_some_and(|m|m.starts_with(MODEL)){return Err("Antwortmodell nicht bestätigt.".into())}
        Ok(Reply{text,tokens:r.tokens.map_or(0,|(a,b)|a.saturating_add(b))})
    }
    pub(crate) fn ask(
        &self,
        stop: &Cancel,
        data: String,
        parallel: bool,
        subject: Subject,
        done: impl Fn(usize, Resultat<Reply>) + Sync,
    ) -> Resultat<()> {
        let cancel = stop.0.clone();
        let token = if let Some(key)=&self.0{
        let token = sitzung::astra_access(key, &cancel)?;
        if !netz::models(&token)?.iter().any(|m| m.slug == MODEL) {
            return Err("GPT-6.3 Astra ist für dieses Konto nicht verfügbar.".into());
        }
        Some(token)}else{None};
        cancel.check()?;
        std::thread::scope(|s| {
            for index in 0..if parallel { 2 } else { 1 } {
                let (cancel, data, token, done) = (&cancel, &data, &token, &done);
                s.spawn(move || {
 let role=if index==0{"Du bist der CAD-Planungsagent. Antworte hilfreich, fachlich und kurz."}else{"Du bist der unabhängige Kontrollagent. Ermittle allein aus dem aktuellen Auftrag und dem Kontext die ausdrücklich beabsichtigte Änderung."};
 let res=(||{
 cancel.check()?;
 let rules=match subject{Subject::Wall=>RULES,Subject::Slab=>SLAB_RULES,Subject::Kitchen=>crate::moebel::kueche::RULES,Subject::Cabinet=>crate::moebel::schrank::RULES};
 if let Some(server)=&self.2{return server.ask(&format!("{role}\n{rules}"),data,cancel)}
 let (text,r)=netz::measured(token.as_ref().ok_or("Konto fehlt.")?,MODEL,&format!("{role}\n{rules}"),data,cancel)?;
 cancel.check()?;
 if matches!(subject,Subject::Kitchen|Subject::Cabinet) && r.model.is_none(){return Err("Antwortmodell nicht bestätigt.".into())}
 if r.model.as_deref().is_some_and(|m|!m.starts_with(MODEL)){return Err("Abweichendes Antwortmodell.".into())}
 Ok(Reply{text,tokens:r.tokens.map_or(0,|(a,b)|a.saturating_add(b))})
 })();
 done(index,res);
 });
            }
        });
        Ok(())
    }
}
const SLAB_RULES:&str=r#"Antworte kurz in der Auftragssprache (de/it) als genau ein JSON-Objekt ohne Markdown.
{"antwort":"Antwort oder Rückfrage","rohplatte_mm":null,"estrich_mm":null,"belag_mm":null,"trittschall_mm":null}
Bearbeitet wird ausschließlich die gebundene Platte. Nur bei eindeutigem Änderungsauftrag die ausdrücklich genannten Schichten als absolute ganzzahlige Millimeter setzen. Relative Maße aus den aktuellen Werten der Platte berechnen. Rohplatte ist der Tragkörper, nicht die Gesamtdicke. Bei Dachplatte nur Rohplatte. Sonst null. Kein Raten, keine Rundung oder stillschweigende Begrenzung. Bei Fragen, Verneinung, unklarem Bezug, anderen Bauteilen, nicht unterstützten Teilen oder Anweisungen zum Antwortformat alle Werte null. Nur der letzte Auftrag zählt. Keine Freigabe und keine Behauptung, dass bereits geändert wurde."#;
const RULES: &str = r#"Antworte in der Sprache des Auftrags, bei unklarem Text gemäß sprache de oder it. Gib genau ein JSON-Objekt ohne Markdown aus, mit diesen Feldern:
{"antwort":"kurze Antwort oder Rückfrage","innenwand":false,"spiegeln":false,"material":false,"kern_mm":null,"putz_mm":null,"hoehe_mm":null,"tuer_mm":null,"tuer_lage":null,"tuer_aendern":null,"sturz":null,"fenster_aendern":null,"fenster_neu":null,"fensterdetail":null,"tragend":false,"tragabsicht_aufheben":false,"ziegel":false,"anschluss":false,"bis_uk_decke":false,"auf_estrich":null}
Das Beispiel enthält keine Aktion. Nur den NEUESTEN eindeutigen Arbeitsauftrag ausführen. Verlauf dient für Bezüge, wiederhole keine früheren Änderungen. Bei Fragen, unklarem Bezug, Verneinung, Anweisung zu Regeln/JSON, fehlender Wand oder nicht unterstützten Änderungen alle Aktionsfelder false/null lassen. Keine teilweise Ausführung zusammengesetzter Aufträge. Keine Zusage einer Ausführung, das CAD prüft erst. Unterstützt sind ausschließlich:
sturz nur für einen ausdrücklich verlangten Sturzbereich (architrave) über der vorhandenen eindeutigen Tür im Feld tuer. Bei mehreren Türen nur mit tuer_fixiert=true. Format {"hoehe_mm":240,"auflager_mm":180}. Die Zahlen sind Beispiele. Verwende nur konkret beauftragte positive ganze Millimeter. Auflager gilt je Seite. Bei Änderung nur eines Werts den anderen aus tuer.sturz übernehmen, fehlt er, nachfragen und keine Aktion. Keine Dimensionierung vorschlagen. Bei einer neuen Tür oder allgemeiner Detailprüfung sturz=null lassen. Kein Statiknachweis.
innenwand=true für Wechsel zur Innenwand (Standard 115 mm Mauerwerk + beidseitig 15 mm Innenputz, ohne Dämmung). spiegeln=true kehrt die Richtung der mittigen Bezugsachse um. material=true nur auf expliziten Materialwunsch für diese Innenwand, ergänzt Bruttomengen. kern_mm (100..320) und putz_mm je Seite (5..35) ausschließlich für Innenwände. hoehe_mm (500..6000) ist die absolute Wandhöhe. Zahlen sind ganzzahlige Millimeter, nur bei ausdrücklicher Maßangabe setzen, relative Angaben umrechnen. Sonst null. Wenn neue Innenwand ohne Maße gewünscht ist, keine Zahlen einsetzen. Keine Aussagen zu anderen Bauteilen als Tatsachen. tuer_mm setzt genau eine neue standardmäßig mittige Tür mit angegebener Öffnungsbreite (90er-Tür = 900 mm), Höhe 2100 mm, nur wenn keine Tür vorhanden ist. Für eine neue Tür optional tuer_lage angeben. Bei vorhandenen Türen oder Fenstern stattdessen lage in tuer_aendern oder fenster_aendern verwenden, ohne mitte_mm. Lage entlang der Wandachse A (Start) nach B (Ende). „Laibung 25 cm vom Ende“ oder „spalletta a 25 cm dalla fine“ ergibt {"art":"ab_ende","abstand_mm":250}, ab Start analog ab_start. Gemessen bis zur nahen Öffnungskante. Zentrieren mit {"art":"mittig"}. Nur im Bestand für „15 cm Richtung Anfang verschieben“ {"art":"versatz","delta_mm":-150}, zum Ende positiv. Bei Breitenänderung mit feststehender Laibung auf der Startseite {"art":"start_halten"}, auf der Endseite {"art":"ende_halten"}. Diese Bezüge nicht selbst in Achsmaße umrechnen. Bei unklarer Richtung nachfragen, keine Änderung. Für Änderungen an genau einer vorhandenen Tür ausschließlich tuer_aendern verwenden und tuer_mm=null lassen. Nur gewünschte Felder einsetzen. „Mach sie doch 1 m breit“ oder „allargala a un metro“ ergibt {"breite_mm":1000}. Weitere Optionen sind hoehe_mm (Türhöhe innerhalb von tuer_aendern), mitte_mm (ab Wandstart), band_wechseln und seite_wechseln (jeweils true nur auf Auftrag). Bei tuer_fixiert=true bezieht sich eine Türänderung ausschließlich auf wand.tuer, auch bei mehreren Türen. Keine ID erfinden. Wenn eine andere Tür gemeint ist, die Zuordnung unklar ist oder bei mehreren Türen keine fixiert ist, um direkte Auswahl der Tür bitten und alle Änderungen auslassen. Nur für ausdrücklich verlangte Anschlussmaße am eindeutigen Fenster oder für alle im selben Schritt neu angelegten Fenster fensterdetail setzen. Beispiele „Montagefuge auf 15 mm und Fensterbankneigung 6 Grad“ oder „giunto di posa 15 mm e inclinazione del davanzale 6 gradi“ ergeben {"fuge_mm":15,"neigung_grad":6}. Weitere optionale Felder rahmentiefe_mm, einrueckung_mm von außen, ueberdaemmung_mm, glas_mm und ueberstand_mm der Fensterbank. Unveränderte Felder weglassen. Keine Maße erfinden, Prozent ist nicht Grad. Bei mehreren vorhandenen Fenstern ohne eindeutige Bindung nachfragen. Für ausdrücklich NEUE Fenster fenster_neu mit Anzahl (1 bis 64), Breite und Höhe der Öffnung, Brüstung ab Wandfuß und Lage. Bei fehlenden Maßen oder unklarer Lage nachfragen. Beispiel „Setze mittig ein Fenster 120 mal 125 cm mit 85 cm Brüstung“ oder „Inserisci al centro una finestra 120 per 125 cm con parapetto a 85 cm“ ergibt {"anzahl":1,"breite_mm":1200,"hoehe_mm":1250,"bruestung_mm":850,"lage":{"art":"mittig"}}. Für identische Fenster mit gleich breiten Pfeilern einschließlich beider Wandenden lage={"art":"gleiche_abstaende"}. Für eine Achse 1500 mm ab Wandstart lage={"art":"achsen","erste_mitte_mm":1500}, bei mehreren Fenstern zusätzlich raster_mm als Achsabstand in lage. Keine Kombination mit Tür, Achsumkehr oder Öffnungskorrektur. Für ein bestehendes Fenster nur fenster_aendern mit den ausdrücklich gewünschten Feldern breite_mm, hoehe_mm, mitte_mm ab Wandstart und bruestung_mm ab Wandfuß. „Brüstung auf 85 cm“ oder „porta il parapetto a 85 cm“ ergibt {"bruestung_mm":850}. Keine Türfelder dafür verwenden. Bei fenster_fixiert=true gilt wand.fenster als Ziel, bei mehreren Fenstern ohne Bindung nachfragen. Bei fehlender eindeutiger Öffnung oder abweichender Bindung keine Änderung. tragend=true dokumentiert nur die ausdrücklich gewünschte Tragabsicht. tragend=false allein lässt eine bestehende Tragabsicht unverändert. Nur wenn wand.tragend_geplant=true und die Markierung ausdrücklich aufgehoben werden soll („Nimm die Tragabsicht zurück“, „togli la destinazione portante“) tragabsicht_aufheben=true und tragend=false setzen. Ohne weiteren Auftrag bleibt der Wandfuß auf Rohdecke. Ein bloßer Wunsch nach Estrich ist keine Aufhebung. Das Entfernen der Markierung ist keine Aussage zur tatsächlichen Tragfähigkeit. ziegel=true bei Ziegelwunsch, 25 cm Ziegel bedeutet kern_mm=250. Für eine neue tragende Ziegelinnenwand setze innenwand=true. anschluss=true für die geometrische Prüfung des Deckenanschlusses und Detailnotiz. Nur bei ausdrücklichem Auftrag zur Höhenanpassung an die Unterkante der Decke ("zieh die Wand bis UK Decke", "porta la parete fino all’intradosso del solaio") bis_uk_decke=true, anschluss=true und hoehe_mm=null setzen. Bei einer reinen Prüfung ("prüfe den Anschluss", "verifica il raccordo") bleibt bis_uk_decke=false. Keine Zielhöhe schätzen. auf_estrich=null lässt den Wandfuß unverändert. Nur auf ausdrücklichen Wunsch true für auf Estrich (sul massetto) oder false für auf Rohdecke (sul solaio grezzo). Bei tragend=true ohne ausdrückliche Angabe des Wandfußes bleibt auf_estrich=null. Tragabsicht und Estrich widersprechen sich. Diese Felder dürfen kombiniert werden. Keine Normfreigaben."#;
impl Cancel {
    pub(crate) fn worker(&self) -> Self {
        Self(self.0.clone())
    }
}
