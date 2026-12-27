//! ELT-09 · Reihenklemmen und gemeinsame Fehlerstrom-Schutzgeräte. Beide
//! gehören zu genau einem Verteiler. Wechselt ein Stromkreis den Verteiler,
//! entfällt sein bisheriges Fehlerstrom-Schutzgerät, und seine Klemmen werden
//! im neuen Verteiler vergeben. Andere Stromkreise behalten ihre Nummern.
use super::*;

/// Leiter an einer Reihenklemme, in der Reihenfolge der Vergabe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Leiter {
    L1,
    L2,
    L3,
    N,
    Pe,
    /// Nur in Zuleitungen. In Stromkreisen sind N und PE getrennt.
    Pen,
}
impl Leiter {
    /// Leiter eines Stromkreises.
    pub const ALLE: [Self; 5] = [Self::L1, Self::L2, Self::L3, Self::N, Self::Pe];
    pub fn titel(self) -> &'static str {
        match self {
            Self::L1 => "L1",
            Self::L2 => "L2",
            Self::L3 => "L3",
            Self::N => "N",
            Self::Pe => "PE",
            Self::Pen => "PEN",
        }
    }
    pub fn aussen(self) -> bool {
        self <= Self::L3
    }
}
/// Außenleiter eines Stromkreises. Ohne Phase ist keiner bekannt.
pub(super) fn aussenleiter(p: Option<Phase>) -> &'static [Leiter] {
    match p {
        None => &[],
        Some(Phase::L1) => &[Leiter::L1],
        Some(Phase::L2) => &[Leiter::L2],
        Some(Phase::L3) => &[Leiter::L3],
        Some(Phase::Drehstrom) => &[Leiter::L1, Leiter::L2, Leiter::L3],
    }
}

/// Größte Nummern der Eingabe. Keine fachlichen Grenzwerte.
const LEISTE_MAX: u16 = 99;
const KLEMME_MAX: u16 = 9999;
const GERAET_MAX: u16 = 99;

/// Klemmen eines Stromkreises auf einer Leiste seines Verteilers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Klemmen {
    pub leiste: u16,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub nummern: BTreeMap<Leiter, u16>,
}
impl Klemmen {
    pub fn is_empty(&self) -> bool {
        self.nummern.is_empty()
    }
    /// Eine doppelte Nummer ist hier zulässig. Der Stromlaufplan meldet sie.
    pub(super) fn pruefe(&self, kreis: &str) -> R<()> {
        if self.is_empty() {
            return Ok(());
        }
        if !(1..=LEISTE_MAX).contains(&self.leiste) {
            return Err(format!(
                "{kreis} · Klemmenleiste von 1 bis {LEISTE_MAX} angeben."
            ));
        }
        if self.nummern.values().any(|n| !(1..=KLEMME_MAX).contains(n)) {
            return Err(format!("{kreis} · Klemmen von 1 bis {KLEMME_MAX} angeben."));
        }
        Ok(())
    }
    /// Bereich für Meldungen, etwa `XD1:4 bis 6`.
    pub(super) fn text(&self) -> String {
        bereich(self.leiste, self.nummern.values().copied())
    }
    /// Außenleiter an eine andere Phase des Stromkreises anpassen. Fehlende
    /// Klemmen bleiben offen und erscheinen im Stromlaufplan.
    fn anpassen(&mut self, phase: Option<Phase>) {
        let [neu] = aussenleiter(phase) else {
            return;
        };
        let bisher = self.nummern.iter().find(|(l, _)| l.aussen());
        let nummer = self.nummern.get(neu).copied().or(bisher.map(|(_, &n)| n));
        self.nummern.retain(|l, _| !l.aussen());
        if let Some(n) = nummer {
            self.nummern.insert(*neu, n);
        }
    }
}

/// Lückenlose Nummern als Bereich, andere einzeln.
pub(super) fn bereich(leiste: u16, nummern: impl Iterator<Item = u16>) -> String {
    let nummern: BTreeSet<u16> = nummern.collect();
    let (Some(a), Some(b)) = (nummern.first(), nummern.last()) else {
        return "offen".into();
    };
    if nummern.len() > 1 && usize::from(b - a) + 1 == nummern.len() {
        return format!("XD{leiste}:{a} bis {b}");
    }
    let einzeln: Vec<String> = nummern.iter().map(u16::to_string).collect();
    format!("XD{leiste}:{}", einzeln.join(", "))
}

pub(super) fn geraete_pruefen(v: &Verteiler) -> R<()> {
    for (nr, a) in &v.fehlerstromschutz {
        let was = format!("{} · Fehlerstrom-Schutzgerät FB{nr}", v.name);
        if !(1..=GERAET_MAX).contains(nr) {
            return Err(format!("{was} · Nummer von 1 bis {GERAET_MAX} angeben."));
        }
        a.pruefe(&was)?;
    }
    Ok(())
}

impl Elektro {
    /// Den genannten Leitern die nächsten Nummern nach der höchsten belegten
    /// Klemme der Leiste geben. Vorhandene Nummern bleiben.
    fn vergib(&mut self, nr: u16, leiste: u16, leiter: &BTreeSet<Leiter>) -> R<()> {
        let k = self.kreis(nr)?;
        let id = k.verteiler;
        if !k.klemmen.is_empty() && k.klemmen.leiste != leiste {
            return Err(format!(
                "{} liegt auf XD{}. Zuerst diese Klemmen zurücknehmen.",
                kreisname(nr),
                k.klemmen.leiste
            ));
        }
        let mut hoechste = self.hoechste_klemme(id, leiste);
        let klemmen = &mut self.kreis_mut(nr)?.klemmen;
        klemmen.leiste = leiste;
        for l in leiter {
            if !klemmen.nummern.contains_key(l) {
                hoechste += 1;
                klemmen.nummern.insert(*l, hoechste);
            }
        }
        Ok(())
    }
    pub(super) fn kreis(&self, nr: u16) -> R<&Stromkreis> {
        self.kreise
            .get(&nr)
            .ok_or_else(|| format!("{} gibt es nicht.", kreisname(nr)))
    }
    fn kreis_mut(&mut self, nr: u16) -> R<&mut Stromkreis> {
        self.kreise
            .get_mut(&nr)
            .ok_or_else(|| format!("{} gibt es nicht.", kreisname(nr)))
    }

    /// Vorgang „Klemmen vergeben“ für mehrere Stromkreise nacheinander.
    pub(super) fn klemmen_vergeben(
        &mut self,
        kreise: &[u16],
        leiste: u16,
        neutralleiter: bool,
        schutzleiter: bool,
    ) -> R<String> {
        if kreise.is_empty() {
            return Err("Mindestens einen Stromkreis wählen.".into());
        }
        let mut texte = Vec::new();
        for &nr in kreise {
            let phase = self.kreis(nr)?.phase;
            if phase.is_none() {
                return Err(format!("Zuerst die Phase von {} festlegen.", kreisname(nr)));
            }
            let mut leiter: BTreeSet<Leiter> = aussenleiter(phase).iter().copied().collect();
            leiter.extend(neutralleiter.then_some(Leiter::N));
            leiter.extend(schutzleiter.then_some(Leiter::Pe));
            self.vergib(nr, leiste, &leiter)?;
            texte.push(format!(
                "{} {}",
                kreisname(nr),
                self.kreis(nr)?.klemmen.text()
            ));
        }
        Ok(format!("Klemmen vergeben · {}", texte.join(", ")))
    }
    /// Klemmen eines Stromkreises von Hand. Eine leere Liste nimmt sie zurück.
    pub(super) fn klemmen_setzen(
        &mut self,
        nr: u16,
        leiste: u16,
        nummern: &BTreeMap<Leiter, u16>,
    ) -> R<String> {
        let k = self.kreis_mut(nr)?;
        k.klemmen = if nummern.is_empty() {
            Klemmen::default()
        } else {
            Klemmen {
                leiste,
                nummern: nummern.clone(),
            }
        };
        Ok(format!("{} · Klemmen {}", kreisname(nr), k.klemmen.text()))
    }

    /// Fehlerstrom-Schutzgerät eines Verteilers anlegen, ändern oder entfernen.
    pub(super) fn fehlerstromschutz_setzen(
        &mut self,
        id: u32,
        nr: u16,
        angabe: &Option<Angabe>,
    ) -> R<String> {
        let v = self
            .verteiler
            .get_mut(&id)
            .ok_or_else(|| format!("Verteiler {id} gibt es nicht."))?;
        let ort = format!("{} · FB{nr}", v.name);
        let bisher = v
            .fehlerstromschutz
            .get(&nr)
            .map(|a| a.text.trim().to_string());
        let daran = |k: &Stromkreis| k.verteiler == id && k.fehlerstromgeraet == Some(nr);
        let Some(a) = angabe else {
            if self.kreise.values().any(daran) {
                return Err(format!(
                    "{ort} · Zuerst die Stromkreise von diesem Gerät lösen."
                ));
            }
            v.fehlerstromschutz
                .remove(&nr)
                .ok_or_else(|| format!("{ort} gibt es nicht."))?;
            return Ok(format!("{ort} entfernt"));
        };
        v.fehlerstromschutz.insert(nr, a.clone());
        // Der Bemessungsfehlerstrom gehört zum bisherigen Gerät.
        let mut verworfen = false;
        if bisher.is_some_and(|b| b != a.text.trim()) {
            for k in self.kreise.values_mut().filter(|k| daran(k)) {
                verworfen |= k.fehlerstrom_verwerfen();
            }
        }
        Ok(format!(
            "{ort} {} aus {}{}",
            a.text.trim(),
            a.herkunft(),
            if verworfen { FEHLERSTROM_OFFEN } else { "" }
        ))
    }
    /// Stromkreise einem Gerät ihres Verteilers zuordnen oder davon lösen.
    pub(super) fn fehlerstromschutz_zuordnen(
        &mut self,
        kreise: &[u16],
        geraet: Option<u16>,
    ) -> R<String> {
        if kreise.is_empty() {
            return Err("Mindestens einen Stromkreis wählen.".into());
        }
        let mut verworfen = false;
        for &nr in kreise {
            let id = self.kreis(nr)?.verteiler;
            if let Some(g) = geraet {
                let v = &self.verteiler[&id];
                if !v.fehlerstromschutz.contains_key(&g) {
                    return Err(format!(
                        "{} · FB{g} gibt es in „{}“ nicht.",
                        kreisname(nr),
                        v.name
                    ));
                }
            }
            let k = self.kreis_mut(nr)?;
            if k.fehlerstromgeraet.is_some() && k.fehlerstromgeraet != geraet {
                verworfen |= k.fehlerstrom_verwerfen();
            }
            k.fehlerstromgeraet = geraet;
        }
        let namen: Vec<String> = kreise.iter().map(|&nr| kreisname(nr)).collect();
        Ok(format!(
            "{} {}{}",
            namen.join(", "),
            geraet.map_or_else(
                || "ohne Fehlerstrom-Schutzgerät".to_string(),
                |g| format!("an FB{g}")
            ),
            if verworfen { FEHLERSTROM_OFFEN } else { "" }
        ))
    }

    /// Geräte und Klemmen nach einer Änderung am Stromkreis nachführen. Der
    /// Text nennt, was entfallen oder neu vergeben ist.
    pub(super) fn kreis_nachfuehren(&mut self, nr: u16, bisher: &Stromkreis) -> R<String> {
        let mut folge = String::new();
        let k = self.kreis_mut(nr)?;
        if k.phase != bisher.phase {
            k.klemmen.anpassen(k.phase);
        }
        if k.verteiler == bisher.verteiler {
            return Ok(folge);
        }
        if let Some(g) = k.fehlerstromgeraet.take() {
            folge.push_str(&format!(". Die Zuordnung zu FB{g} entfällt"));
            if k.fehlerstrom_verwerfen() {
                folge.push_str(FEHLERSTROM_OFFEN);
            }
        }
        if !k.klemmen.is_empty() {
            let alt = std::mem::take(&mut k.klemmen);
            let leiter = alt.nummern.keys().copied().collect();
            self.vergib(nr, alt.leiste, &leiter)?;
            folge.push_str(&format!(
                ". Klemmen neu vergeben, {} statt {}",
                self.kreis(nr)?.klemmen.text(),
                alt.text()
            ));
        }
        Ok(folge)
    }
}

const FEHLERSTROM_OFFEN: &str =
    ". Der Bemessungsfehlerstrom gehörte zum bisherigen Gerät und ist offen";

impl Stromkreis {
    fn fehlerstrom_verwerfen(&mut self) -> bool {
        self.bemessung
            .kennwerte
            .remove(&Kennwert::Fehlerstrom)
            .is_some()
    }
}
