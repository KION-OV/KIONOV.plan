//! Vertical obstructions in model metres and direct Lambertian lighting.
use super::{light::Map,room::Room};
use crate::model::{Case,Opening,Zone};
use anyhow::{Result,ensure};
use serde::{Deserialize,Serialize};
use std::collections::BTreeMap;
use glam::{DVec2,DVec3};

#[derive(Clone,Debug,Serialize,Deserialize,Default)]
pub struct Screen {
    pub a:[f64;2],pub b:[f64;2],pub bottom:f64,pub top:f64,pub source:String
}
impl Screen{
    pub fn blocks(&self,o:DVec3,d:DVec3)->bool{
        let a=DVec2::from_array(self.a);
        let side=DVec2::from_array(self.b)-a;
        let den=d.truncate().perp_dot(side);
        if den.abs()<1e-10{return false}
        let delta=a-o.truncate();
        let t=delta.perp_dot(side)/den;
        let s=delta.perp_dot(d.truncate())/den;
        t>1e-5 && (0.0..=1.).contains(&s) && (self.bottom..=self.top).contains(&(o.z+t*d.z))
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,Default)]
pub struct Lamp{
    pub position:[f64;3],pub lm:f64,pub watts:f64,pub maintenance:f64,pub source:String,
}
#[derive(Clone,Debug,Serialize,Deserialize,Default)]
pub struct Lighting{
    pub lamps:Vec<Lamp>,pub target_lux:Option<f64>,
}
#[derive(Clone,Debug,Serialize,Deserialize,Default)]
pub struct Scene{
    pub geometric:bool,pub screens:Vec<Screen>,pub lighting:BTreeMap<String,Lighting>
}
impl Scene{
    pub fn empty(&self)->bool{!self.geometric && self.screens.is_empty() && self.lighting.is_empty()}
    pub fn solar_key(&self)->Option<&[Screen]>{self.geometric.then_some(self.screens.as_slice())}
    pub fn light_key(&self,z:Option<&Zone>)->(Option<&[Screen]>,Option<&Lighting>){(self.solar_key(),z.and_then(|z|self.lighting.get(&z.id)))}
    pub fn validate(&self,_c:&Case)->Result<()>{
        if self.geometric {
            ensure!(self.screens.len()<=1024,"Max. 1024 Schirme");
            for s in &self.screens{
                ensure!(s.a!=s.b && s.top>s.bottom && !s.source.trim().is_empty(),"Schirm · Kontur, Höhen und Quelle prüfen");
            }
        }
        Ok(())
    }
    pub fn screens(&self,c:&Case)->Vec<Screen>{
        let mut out=self.screens.clone();
        for f in c.model.faces.iter().filter(|f|f.outside()){
            let z=&c.model.zones[f.from];
            out.push(Screen{a:f.a.v().to_array(),b:f.b.v().to_array(),bottom:z.z,top:z.z+z.height,source:f.token.clone()});
        }
        out
    }
}
pub fn rotate(sun:DVec3,north:f64)->DVec3{
    let (s,c)=north.to_radians().sin_cos();
    DVec3::new(sun.x*c+sun.y*s,-sun.x*s+sun.y*c,sun.z)
}
pub fn samples(o:&Opening,base:f64)->Vec<DVec3>{
    let mut rays=vec![];
    for a in [0.125,0.375,0.625,0.875]{
        let p=o.a.v().lerp(o.b.v(),a);
        for b in [0.125,0.375,0.625,0.875]{rays.push(p.extend(base+o.sill+b*o.height));}
    }
    rays
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Electric{pub artificial:Map,pub combined:Map,pub power_w:f64,pub dim:f64,pub mean_lux:f64}
impl Lighting{
    pub fn solve(&self,room:&Room<'_>,pts:&[Option<DVec3>],day:&Map)->Result<Electric>{
        ensure!(!self.lamps.is_empty() && self.lamps.len()<=256 && self.target_lux.is_none_or(|x|x>0.),"Beleuchtung · Sollwert oder Leuchten prüfen");
        let mut add=day.clone();
        for v in add.values.iter_mut().flatten(){*v=0.;}
        let mut power=0.;
        for l in &self.lamps{
            ensure!(l.lm>0. && l.watts>0. && l.maintenance>0. && l.maintenance<=1. && !l.source.trim().is_empty(),"Leuchtendaten und Quelle ergänzen");
            let pos=room.at(l.position)?;
            power+=l.watts;
            for (p,e) in pts.iter().zip(&mut add.values){
                let (Some(p),Some(e))=(p,e) else{continue};
                let delta=pos-*p;
                ensure!(delta.z>0.01,"Leuchte muss oberhalb der Nutzebene liegen");
                if room.clear(*p,pos){*e+=l.lm*l.maintenance/std::f64::consts::PI*delta.z.powi(2)/delta.length_squared().powi(2);}
            }
        }
        let mean=|m:&Map|m.values.iter().flatten().sum::<f64>()/m.values.iter().flatten().count().max(1) as f64;
        let daylight=mean(day);
        let full=mean(&add);
        let dim=self.target_lux.map_or(1.,|x|if x<=daylight {0.}else if full<=0. {1.}else{((x-daylight)/full).min(1.)});
        let mut combined=day.clone();
        for (extra,total) in add.values.iter_mut().zip(&mut combined.values){
            if let (Some(e),Some(t))=(extra,total){*e*=dim;*t+=*e;}
        }
        Ok(Electric{artificial:add,mean_lux:mean(&combined),combined,power_w:power*dim,dim})
    }
}

#[test]
fn blocking_segment_and_one_lamp()->Result<()>{
    let b=Screen{a:[1.,-2.],b:[1.,2.],bottom:0.,top:4.,source:"Handfall".into()};
    assert!(b.blocks(DVec3::Z,DVec3::X));
    assert!(!b.blocks(DVec3::Z*5.,DVec3::X));
    let p=crate::model::Project::sample();
    let room=Room::new(&p.cases[0],0)?;
    let pos=room.at([0.5,0.5,0.8])?;
    let pt=pos-DVec3::Z;
    let lum=Lighting{lamps:vec![Lamp{position:[0.5,0.5,0.8],lm:1000.,watts:10.,maintenance:1.,source:"Handfall".into()}],target_lux:Some(200.)};
    let res=lum.solve(&room,&[Some(pt)],&Map{cols:1,rows:1,values:vec![Some(100.)]})?;
    assert!((res.mean_lux-200.).abs()<1e-8);
    assert!((res.power_w-std::f64::consts::PI).abs()<1e-8);
    Ok(())
}
