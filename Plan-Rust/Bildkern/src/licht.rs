use super::*;
/// Sichtrolle in der Szene. Rohgeometrie und Rechenkennwerte bleiben im CAD.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Wall,
    Inside,
    Edge,
    Frame,
    Sill,
    Glass,
    Door,
    Metal,
    Roof,
    Soffit,
    Slab,
    Floor,
    Stair,
    Terrain,
    Construction,
    Timber,
    Ground,
}
impl Role {
    pub const ALL: [Self; 17] = [
        Self::Wall,
        Self::Inside,
        Self::Edge,
        Self::Frame,
        Self::Sill,
        Self::Glass,
        Self::Door,
        Self::Metal,
        Self::Roof,
        Self::Soffit,
        Self::Slab,
        Self::Floor,
        Self::Stair,
        Self::Terrain,
        Self::Construction,
        Self::Timber,
        Self::Ground,
    ];
}
macro_rules! options{
    ($name:ident,$n:literal,$($v:ident=>$s:literal),+)=> {
        #[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
        #[serde(rename_all="snake_case")]
        pub enum $name{$($v),+}
        impl $name{
            pub const ALL:[Self;$n]=[$(Self::$v),+];
            pub fn label(self)->&'static str{match self{$(Self::$v=>$s),+}}
            pub fn code(self)->String{serde_json::to_value(self).unwrap().as_str().unwrap().into()}
        }
    };
}
options!(Plaster,6,Chalk=>"Kalkweiß",Sand=>"Sandstein",Clay=>"Tonrot",Wood=>"Lärche",Sage=>"Salbeigrün",Cement=>"Sichtbeton");
options!(Roof,4,Zinc=>"Zink",Slate=>"Schiefer",Tile=>"Ziegel",Copper=>"Kupfer");
options!(Trim,4,Dark=>"Anthrazit",Oak=>"Eiche",White=>"Cremeweiß",Bronze=>"Bronze");
options!(Site,5,Park=>"Voralpen",Grass=>"Wiese",Gravel=>"Kies",Studio=>"Studio",None=>"Kein Sockel");
options!(Light,4,Day=>"Tageslicht",Soft=>"Bedeckt",Sunset=>"Abendsonne",Blue=>"Blaue Stunde");
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paint {
    #[serde(default, skip_serializing_if = "fassade::Finishes::is_empty")]
    pub surfaces: fassade::Finishes,
    pub plaster: Plaster,
    pub roof: Roof,
    pub trim: Trim,
    pub site: Site,
    pub window_warmth: f32,
}
impl Default for Paint {
    fn default() -> Self {
        Self {
            surfaces: Default::default(),
            plaster: Plaster::Chalk,
            roof: Roof::Zinc,
            trim: Trim::Oak,
            site: Site::Grass,
            window_warmth: 0.,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub camera: Camera,
    pub paint: Paint,
    pub sky: Light,
    pub sun: f32,
    pub elevation: f32,
    pub ev: f32,
    pub grade: f32,
    pub ratio: [u32; 2],
}
impl Default for Recipe {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            paint: Paint::default(),
            sky: Light::Day,
            sun: -43.,
            elevation: 36.,
            ev: 0.,
            grade: -0.18,
            ratio: [16, 10],
        }
    }
}
impl Recipe {
    pub fn mood(&mut self, light: Light) {
        self.sky = light;
        let (angle, warmth) = match light {
            Light::Day => (36., 0.),
            Light::Soft => (41., 0.),
            Light::Sunset => (12., 0.28),
            Light::Blue => (4., 0.85),
        };
        self.elevation = angle;
        self.paint.window_warmth = warmth;
    }
    pub fn sky_vector(&self) -> V {
        let (s, c) = self.sun.to_radians().sin_cos();
        let (h, d) = self.elevation.to_radians().sin_cos();
        V(s * d, -c * d, h)
    }
    pub fn validate(&self) -> R<()> {
        self.camera.validate()?;
        if !(-360.0..=360.0).contains(&self.sun)
            || !(1.0..=89.99).contains(&self.elevation)
            || !(-3.0..=3.0).contains(&self.ev)
            || !(-1000.0..=20000.).contains(&self.grade)
            || !(0.0..=1.0).contains(&self.paint.window_warmth)
            || self.ratio.iter().any(|q| !(1..=200).contains(q))
            || !(0.25..=4.0).contains(&self.aspect())
        {
            return Err(
                "Beleuchtung, freie Höhe oder Bildformat liegen außerhalb des Bereichs.".into(),
            );
        }
        Ok(())
    }
    pub fn aspect(&self) -> f32 {
        self.ratio[0] as f32 / self.ratio[1] as f32
    }
    pub fn dimensions(&self, long: u32) -> R<[u32; 2]> {
        self.validate()?;
        if !(64..=8192).contains(&long) {
            return Err("Lange Bildkante muss zwischen 64 und 8192 Pixeln liegen.".into());
        }
        let r = self.aspect();
        Ok(if r >= 1. {
            [long, (long as f32 / r).round() as u32]
        } else {
            [(long as f32 * r).round() as u32, long]
        })
    }
    pub fn sun_rgb(&self) -> (V, V) {
        match self.sky {
            Light::Day => (V(1.0, 0.86, 0.68) * 2.6, V(0.58, 0.72, 0.96)),
            Light::Soft => (V(1., 0.95, 0.86) * 0.20, V(0.89, 0.94, 1.0)),
            Light::Sunset => (V(1., 0.54, 0.24) * 3.2, V(0.48, 0.51, 0.68)),
            Light::Blue => (V(0.50, 0.64, 1.) * 0.12, V(0.31, 0.43, 0.74)),
        }
    }
}
impl Paint {
    pub fn srgb(self, k: Role) -> [u8; 3] {
        match k {
            Role::Wall => match self.plaster {
                Plaster::Chalk => [235, 231, 218],
                Plaster::Sand => [213, 188, 153],
                Plaster::Clay => [177, 104, 75],
                Plaster::Wood => [176, 126, 82],
                Plaster::Sage => [166, 181, 160],
                Plaster::Cement => [175, 173, 165],
            },
            Role::Roof => match self.roof {
                Roof::Zinc => [83, 95, 98],
                Roof::Slate => [64, 69, 76],
                Roof::Tile => [151, 73, 46],
                Roof::Copper => [157, 91, 63],
            },
            Role::Frame => match self.trim {
                Trim::Dark => [52, 57, 58],
                Trim::Oak => [150, 105, 66],
                Trim::White => [221, 220, 210],
                Trim::Bronze => [107, 84, 66],
            },
            Role::Sill => [178, 180, 174],
            Role::Soffit => [141, 126, 109],
            Role::Metal => [72, 75, 79],
            Role::Inside => [235, 232, 224],
            Role::Floor => [202, 174, 144],
            Role::Door | Role::Stair | Role::Timber => [177, 127, 83],
            Role::Slab => [181, 179, 174],
            Role::Construction => [139, 150, 151],
            Role::Edge => [121, 123, 118],
            Role::Glass => [140, 180, 201],
            Role::Terrain => [137, 149, 112],
            Role::Ground => match self.site {
                Site::Grass => [121, 142, 93],
                Site::Park => [104, 127, 78],
                Site::Gravel => [181, 175, 161],
                Site::Studio | Site::None => [217, 214, 208],
            },
        }
    }
    pub fn linear(self, k: Role) -> V {
        V::from(
            self.srgb(k)
                .map(|p| ((p as f32 / 255. + 0.055) / 1.055).powf(2.4)),
        )
    }
}
