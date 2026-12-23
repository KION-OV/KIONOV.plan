//! Textmuster aus `xs:pattern`. Unterstützt ist der Teil, den die IDS-Anleitung
//! beschreibt: feste Zeichen, Punkt, Zeichenklassen, Gruppen, Alternativen und
//! Wiederholungen. Ein Muster gilt immer für den ganzen Text. Die Auswertung
//! verfolgt alle Zweige gleichzeitig. Fremde Muster können sie deshalb nicht
//! durch Rückverfolgung aufhalten.
const MAX_BEFEHLE: usize = 4000;
const MAX_AUFWAND: usize = 20_000;
const MAX_WIEDERHOLUNG: usize = 1000;
const MAX_GRUPPEN: usize = 24;

#[derive(Clone, Debug, PartialEq)]
enum Teil {
    Bereich(char, char),
    Ziffer(bool),
    Leerraum(bool),
}
impl Teil {
    fn trifft(&self, c: char) -> bool {
        match self {
            Self::Bereich(a, b) => (*a..=*b).contains(&c),
            Self::Ziffer(ja) => c.is_ascii_digit() == *ja,
            Self::Leerraum(ja) => matches!(c, ' ' | '\t' | '\n' | '\r') == *ja,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
enum Zeichen {
    /// Der Punkt steht für jedes Zeichen außer einem Zeilenumbruch.
    Beliebig,
    Klasse {
        ausser: bool,
        teile: Vec<Teil>,
    },
}
impl Zeichen {
    fn trifft(&self, c: char) -> bool {
        match self {
            Self::Beliebig => c != '\n' && c != '\r',
            Self::Klasse { ausser, teile } => teile.iter().any(|t| t.trifft(c)) != *ausser,
        }
    }
}
enum Baum {
    Zeichen(Zeichen),
    Folge(Vec<Baum>),
    Oder(Vec<Baum>),
    Mal(Box<Baum>, usize, Option<usize>),
}
#[derive(Clone, Debug, PartialEq)]
enum Befehl {
    Zeichen(Zeichen),
    Sprung(usize),
    Gabel(usize, usize),
    Ende,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Muster {
    pub quelle: String,
    programm: Vec<Befehl>,
}
impl Muster {
    pub fn neu(quelle: &str) -> Result<Self, String> {
        // In XSD sind ^ und $ außerhalb einer Klasse gewöhnliche Zeichen. Wer
        // sie als Anker schreibt, meint etwas anderes. Nicht raten.
        if quelle.starts_with('^') || quelle.ends_with('$') && !quelle.ends_with("\\$") {
            return Err(
                "Das Muster nutzt ^ oder $ als Anker. In IDS gelten Muster ohnehin für den ganzen Text."
                    .into(),
            );
        }
        let zeichen: Vec<char> = quelle.chars().collect();
        let mut leser = Leser {
            zeichen: &zeichen,
            pos: 0,
            gruppen: 0,
        };
        let baum = leser.oder()?;
        if leser.pos != zeichen.len() {
            return Err("Im Muster fehlt eine öffnende Klammer.".into());
        }
        let mut bau = Bau::default();
        bau.ausgeben(&baum)?;
        bau.befehle.push(Befehl::Ende);
        Ok(Self {
            quelle: quelle.into(),
            programm: bau.befehle,
        })
    }
    pub fn passt(&self, text: &str) -> bool {
        let mut stand = Vec::new();
        let mut neu = Vec::new();
        let mut gesehen = vec![false; self.programm.len()];
        self.folgen(0, &mut stand, &mut gesehen);
        for c in text.chars() {
            if stand.is_empty() {
                return false;
            }
            gesehen.fill(false);
            neu.clear();
            for &i in &stand {
                if let Befehl::Zeichen(z) = &self.programm[i] {
                    if z.trifft(c) {
                        self.folgen(i + 1, &mut neu, &mut gesehen);
                    }
                }
            }
            std::mem::swap(&mut stand, &mut neu);
        }
        stand
            .iter()
            .any(|&i| matches!(self.programm[i], Befehl::Ende))
    }
    fn folgen(&self, start: usize, ziel: &mut Vec<usize>, gesehen: &mut [bool]) {
        let mut offen = vec![start];
        while let Some(i) = offen.pop() {
            if std::mem::replace(&mut gesehen[i], true) {
                continue;
            }
            match &self.programm[i] {
                Befehl::Sprung(a) => offen.push(*a),
                Befehl::Gabel(a, b) => {
                    offen.push(*b);
                    offen.push(*a);
                }
                _ => ziel.push(i),
            }
        }
    }
}

#[derive(Default)]
struct Bau {
    befehle: Vec<Befehl>,
    aufwand: usize,
}
impl Bau {
    fn ausgeben(&mut self, baum: &Baum) -> Result<(), String> {
        self.aufwand += 1;
        if self.aufwand > MAX_AUFWAND || self.befehle.len() > MAX_BEFEHLE {
            return Err("Das Muster ist zu umfangreich.".into());
        }
        match baum {
            Baum::Zeichen(z) => self.befehle.push(Befehl::Zeichen(z.clone())),
            Baum::Folge(teile) => {
                for t in teile {
                    self.ausgeben(t)?;
                }
            }
            Baum::Oder(zweige) => {
                let mut enden = Vec::new();
                for (i, z) in zweige.iter().enumerate() {
                    if i + 1 == zweige.len() {
                        self.ausgeben(z)?;
                        break;
                    }
                    let gabel = self.befehle.len();
                    self.befehle.push(Befehl::Gabel(gabel + 1, 0));
                    self.ausgeben(z)?;
                    enden.push(self.befehle.len());
                    self.befehle.push(Befehl::Sprung(0));
                    let weiter = self.befehle.len();
                    self.befehle[gabel] = Befehl::Gabel(gabel + 1, weiter);
                }
                let ende = self.befehle.len();
                for i in enden {
                    self.befehle[i] = Befehl::Sprung(ende);
                }
            }
            Baum::Mal(teil, min, max) => {
                for _ in 0..*min {
                    self.ausgeben(teil)?;
                }
                match max {
                    None => {
                        let gabel = self.befehle.len();
                        self.befehle.push(Befehl::Gabel(gabel + 1, 0));
                        self.ausgeben(teil)?;
                        self.befehle.push(Befehl::Sprung(gabel));
                        let weiter = self.befehle.len();
                        self.befehle[gabel] = Befehl::Gabel(gabel + 1, weiter);
                    }
                    Some(max) => {
                        let mut gabeln = Vec::new();
                        for _ in *min..*max {
                            gabeln.push(self.befehle.len());
                            self.befehle.push(Befehl::Ende);
                            self.ausgeben(teil)?;
                        }
                        let ende = self.befehle.len();
                        for g in gabeln {
                            self.befehle[g] = Befehl::Gabel(g + 1, ende);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

struct Leser<'a> {
    zeichen: &'a [char],
    pos: usize,
    gruppen: usize,
}
impl Leser<'_> {
    fn blick(&self) -> Option<char> {
        self.zeichen.get(self.pos).copied()
    }
    fn weiter(&mut self) -> Option<char> {
        let c = self.blick();
        self.pos += usize::from(c.is_some());
        c
    }
    fn oder(&mut self) -> Result<Baum, String> {
        let mut zweige = vec![self.folge()?];
        while self.blick() == Some('|') {
            self.pos += 1;
            zweige.push(self.folge()?);
        }
        Ok(if zweige.len() == 1 {
            zweige.remove(0)
        } else {
            Baum::Oder(zweige)
        })
    }
    fn folge(&mut self) -> Result<Baum, String> {
        let mut teile = Vec::new();
        while let Some(c) = self.blick() {
            if matches!(c, '|' | ')') {
                break;
            }
            let atom = self.atom()?;
            teile.push(self.wiederholung(atom)?);
        }
        Ok(Baum::Folge(teile))
    }
    fn atom(&mut self) -> Result<Baum, String> {
        let c = self.weiter().ok_or("Das Muster endet unerwartet.")?;
        Ok(match c {
            '(' => {
                self.gruppen += 1;
                if self.gruppen > MAX_GRUPPEN {
                    return Err("Das Muster ist zu tief verschachtelt.".into());
                }
                if self.blick() == Some('?') {
                    return Err("Besondere Gruppen mit (? gibt es in IDS-Mustern nicht.".into());
                }
                let innen = self.oder()?;
                if self.weiter() != Some(')') {
                    return Err("Im Muster fehlt eine schließende Klammer.".into());
                }
                self.gruppen -= 1;
                innen
            }
            '[' => Baum::Zeichen(self.klasse()?),
            '.' => Baum::Zeichen(Zeichen::Beliebig),
            '\\' => {
                let teil = self.maskiert()?;
                Baum::Zeichen(Zeichen::Klasse {
                    ausser: false,
                    teile: vec![teil],
                })
            }
            '*' | '+' | '?' | '{' | '}' | ']' => {
                return Err(format!(
                    "Das Zeichen {c} steht im Muster an falscher Stelle."
                ))
            }
            c => Baum::Zeichen(Zeichen::Klasse {
                ausser: false,
                teile: vec![Teil::Bereich(c, c)],
            }),
        })
    }
    fn maskiert(&mut self) -> Result<Teil, String> {
        let c = self.weiter().ok_or("Das Muster endet mit einem \\.")?;
        Ok(match c {
            'd' => Teil::Ziffer(true),
            'D' => Teil::Ziffer(false),
            's' => Teil::Leerraum(true),
            'S' => Teil::Leerraum(false),
            'n' => Teil::Bereich('\n', '\n'),
            'r' => Teil::Bereich('\r', '\r'),
            't' => Teil::Bereich('\t', '\t'),
            '\\' | '|' | '.' | '-' | '^' | '$' | '?' | '*' | '+' | '{' | '}' | '(' | ')' | '['
            | ']' => Teil::Bereich(c, c),
            c => {
                return Err(format!(
                    "Die Angabe \\{c} wird in Mustern nicht unterstützt."
                ))
            }
        })
    }
    fn klasse(&mut self) -> Result<Zeichen, String> {
        let ausser = self.blick() == Some('^');
        self.pos += usize::from(ausser);
        let mut teile = Vec::new();
        loop {
            let c = self
                .weiter()
                .ok_or("Im Muster fehlt das Ende einer Zeichenklasse.")?;
            let teil = match c {
                ']' if !teile.is_empty() => break,
                ']' | '[' => {
                    return Err("Diese Zeichenklasse im Muster wird nicht unterstützt.".into())
                }
                '\\' => self.maskiert()?,
                c => Teil::Bereich(c, c),
            };
            let bereich = self.blick() == Some('-')
                && self.zeichen.get(self.pos + 1).is_some_and(|n| *n != ']');
            if !bereich {
                teile.push(teil);
                continue;
            }
            self.pos += 1;
            let ende = match self.weiter() {
                Some('[') | None => {
                    return Err("Abgezogene Zeichenklassen werden nicht unterstützt.".into())
                }
                Some('\\') => self.maskiert()?,
                Some(c) => Teil::Bereich(c, c),
            };
            match (teil, ende) {
                (Teil::Bereich(a, x), Teil::Bereich(b, y)) if a == x && b == y && a <= b => {
                    teile.push(Teil::Bereich(a, b))
                }
                _ => return Err("Ein Zeichenbereich im Muster ist ungültig.".into()),
            }
        }
        Ok(Zeichen::Klasse { ausser, teile })
    }
    fn wiederholung(&mut self, atom: Baum) -> Result<Baum, String> {
        let (min, max) = match self.blick() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                self.pos += 1;
                let min = self.zahl()?.ok_or("Im Muster fehlt eine Anzahl.")?;
                let max = if self.blick() == Some(',') {
                    self.pos += 1;
                    self.zahl()?
                } else {
                    Some(min)
                };
                if self.blick() != Some('}') || max.is_some_and(|m| m < min) {
                    return Err("Eine Wiederholung im Muster ist ungültig.".into());
                }
                (min, max)
            }
            _ => return Ok(atom),
        };
        self.pos += 1;
        if matches!(self.blick(), Some('*' | '+' | '?' | '{')) {
            return Err("Doppelte Wiederholungen gibt es in IDS-Mustern nicht.".into());
        }
        Ok(Baum::Mal(Box::new(atom), min, max))
    }
    fn zahl(&mut self) -> Result<Option<usize>, String> {
        let mut n = None;
        while let Some(z) = self.blick().and_then(|c| c.to_digit(10)) {
            let wert = n.unwrap_or(0) * 10 + z as usize;
            if wert > MAX_WIEDERHOLUNG {
                return Err("Eine Wiederholung im Muster ist größer als 1000.".into());
            }
            n = Some(wert);
            self.pos += 1;
        }
        Ok(n)
    }
}
