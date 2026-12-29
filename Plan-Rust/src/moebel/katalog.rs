use super::*;
macro_rules! catalog {
    ($name:ident,$ty:ty,$($id:ident => $v:expr),+ $(,)?)=>{
        #[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Serialize,Deserialize)]
        #[serde(rename_all="snake_case")]
        pub(super) enum $name{$($id),+}
        impl $name{
            pub(super) const ALL:&'static[Self]=&[$(Self::$id),+];
            pub(super) fn data(self)->$ty{match self{$(Self::$id=>$v),+}}
        }
    }
}
catalog!(Finish,(&'static str,[u8;3]),
    Oak=>("Eiche hell",[211,180,139]), Walnut=>("Nussbaum",[150,105,78]),
    Linen=>("Leinen",[225,217,199]),Sage=>("Salbeigrün",[155,179,164]),
    Blue=>("Blaugrau",[134,162,183]),Slate=>("Graphit",[85,99,113]),
    Ceramic=>("Keramik",[240,244,246]),Steel=>("Edelstahl",[185,197,204]),
    White=>("Weiß lackiert",[245,243,235]), Clay=>("Terrakotta",[199,132,107])
);
use Finish::*;
catalog!(Family,(&'static str,[f64;3],Finish),
    Sofa=>("Sofa",[2.24,0.94,0.83],Sage), Chair=>("Sessel",[0.86,0.85,0.84],Blue),
    Coffee=>("Couchtisch",[1.1,0.55,0.41],Walnut), Shelf=>("Regal",[1.2,0.32,1.96],Oak),
    Dining=>("Esstisch mit 4 Stühlen",[1.6,1.94,0.87],Oak),
    Bed=>("Doppelbett",[1.84,2.1,1.0],Linen), Single=>("Einzelbett",[1.,2.08,0.9],Linen),
    Night=>("Nachttisch",[0.44,0.4,0.5],Walnut),Wardrobe=>("Kleiderschrank",[1.8,0.62,2.25],White),
    Desk=>("Schreibtisch mit Stuhl",[1.4,1.32,0.9],Oak), Bench=>("Sitzbank",[1.1,0.42,0.46],Oak),
    Kitchen=>("Küchenzeile",[2.7,0.63,0.92],Oak), Fridge=>("Kühlschrank",[0.65,0.67,1.85],Steel),
    Basin=>("Waschtisch",[0.78,0.49,0.88],Ceramic), Toilet=>("WC",[0.4,0.68,0.46],Ceramic),
    Shower=>("Duschtasse",[0.95,0.95,0.1],Ceramic), Washer=>("Waschmaschine",[0.6,0.64,0.85],White),
    Joinery=>("Tischlermöbel",[0.75,0.32,2.1],Oak)
);
impl Family {
    // Alternative Entwurfsmaße der Katalogfamilien, keine Herstellerprodukte.
    pub(super) fn compact(self, profile: usize) -> Option<[f64; 3]> {
        match self {
            Family::Bed if profile == 1 => Some([1.64, 2.06, 0.82]),
            Family::Bed => Some([1.44, 2.04, 0.82]),
            Family::Night if profile == 2 => Some([0.36, 0.36, 0.5]),
            Family::Wardrobe if profile == 2 => Some([1.50, 0.60, 2.25]),
            _ => None,
        }
    }
}
impl Piece {
    // Normierte Teilkörper. Die Vorderseite liegt bei y = 1.
    pub(super) fn parts(&self, mut part: impl FnMut([f64; 4], f64, f64, [u8; 3])) {
        use Family::*;
        if let Some(s)=&self.shop{return s.parts(self.size,part)}
        if self.asset.is_some(){return self.envelopes(part)}
        let spiegel=self.gespiegelt;
        let mut part=|[x,y,u,v]:[f64;4],low:f64,high:f64,color:[u8;3]| {
            part(if spiegel {[1.-u,y,1.-x,v]} else {[x,y,u,v]},low,high,color)
        };
        let base = self.finish.data().1;
        let light = base.map(|v| v.saturating_add(19));
        let dark = base.map(|v| v.saturating_sub(24));
        let white = White.data().1;
        let steel = Steel.data().1;
        let full = [0., 0., 1., 1.];
        match self.family {
            Bed | Single => {
                part(full, 0., 0.35, dark);
                part([0., 0., 1., 0.05], 0.35, 1., base);
                part([0.02, 0.05, 0.98, 0.99], 0.35, 0.52, white);
                part([0.015, 0.32, 0.985, 0.99], 0.52, 0.58, base);
                part([0.015, 0.27, 0.985, 0.36], 0.58, 0.61, light);
                let n = if self.family == Bed { 2 } else { 1 };
                for i in 0..n {
                    let x = i as f64 / n as f64;
                    part(
                        [x + 0.055, 0.09, x + 1. / n as f64 - 0.055, 0.235],
                        0.52,
                        0.65,
                        white,
                    )
                }
            }
            Sofa | Chair => {
                part(full, 0., 0.35, dark);
                part([0., 0., 1., 0.24], 0.35, 1., base);
                for x in [0., 0.9] {
                    part([x, 0.24, x + 0.1, 1.], 0.35, 0.8, base)
                }
                let n = if self.family == Sofa { 3 } else { 1 };
                for i in 0..n {
                    let x = 0.1 + 0.8 * i as f64 / n as f64;
                    part([x, 0.24, x + 0.8 / n as f64, 1.], 0.35, 0.55, light)
                }
            }
            Coffee | Dining | Desk | Bench => {
                let (t, b, h) = match self.family {
                    Dining => (0.27, 0.73, 0.86),
                    Desk => (0., 0.5, 0.84),
                    _ => (0., 1., 1.),
                };
                for x in [0.04, 0.9] {
                    for y in [t + 0.03, b - 0.09] {
                        part([x, y, x + 0.06, y + 0.06], 0., h - 0.085, dark)
                    }
                }
                part([0., t, 1., b], h - 0.085, h, base);
                if matches!(self.family, Dining | Desk) {
                    let seats: &[f64] = if self.family == Desk {
                        &[0.5]
                    } else {
                        &[0.25, 0.75]
                    };
                    for &x in seats {
                        for upper in [false, true] {
                            if upper && self.family == Desk {
                                continue;
                            }
                            let (y, d) = if upper {
                                (0., t - 0.02)
                            } else {
                                (b + 0.02, 0.98 - b)
                            };
                            for u in [x - 0.13, x + 0.1] {
                                for v in [y, y + d - 0.03] {
                                    part([u, v, u + 0.03, v + 0.03], 0., 0.48, dark)
                                }
                            }
                            part([x - 0.14, y, x + 0.14, y + d], 0.48, 0.54, light);
                            let v = if upper { y } else { y + d - 0.035 };
                            part([x - 0.14, v, x + 0.14, v + 0.035], 0.54, 1., dark)
                        }
                    }
                }
            }
            Shelf | Joinery => {
                for x in [0., 0.965] {
                    part([x, 0., x + 0.035, 1.], 0., 1., dark)
                }
                for i in 0..=5 {
                    let z = i as f64 * 0.196;
                    part([0.035, 0., 0.965, 1.], z, z + 0.02, base)
                }
            }
            Wardrobe | Night | Kitchen | Washer | Fridge => {
                let n = match self.family {
                    Wardrobe => 3,
                    Kitchen => 4,
                    _ => 1,
                };
                for i in 0..n {
                    let x = i as f64 / n as f64;
                    part(
                        [x, 0., x + 1. / n as f64, 0.95],
                        0.,
                        if self.family == Kitchen { 0.99 } else { 1. },
                        base,
                    );
                    part([x, 0.95, x + 1. / n as f64, 1.], 0.03, 0.98, dark)
                }
                if self.family == Kitchen {
                    part([0.08, 0.15, 0.27, 0.8], 0.99, 1., steel);
                    part([0.68, 0.12, 0.9, 0.85], 0.99, 1., Slate.data().1)
                }
            }
            Basin | Shower | Toilet => {
                part(full, 0., 0.8, base);
                part([0., 0., 1., 0.15], 0.8, 1., light);
                for r in [
                    [0., 0.15, 0.1, 1.],
                    [0.9, 0.15, 1., 1.],
                    [0.1, 0.9, 0.9, 1.],
                ] {
                    part(r, 0.8, 1., base)
                }
                part([0.46, 0.24, 0.54, 0.3], 0.8, 0.81, steel)
            }
        }
    }
}
