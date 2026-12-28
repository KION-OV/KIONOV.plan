//! BIM-22 · Solaranlage als IfcSolarDevice je gültigem Modul. Ein
//! IfcDistributionSystem je Modulfeld trägt die gemeinsamen Angaben mit ihrer
//! Quelle. Ungültige Module und die Unterkonstruktion werden nicht geschrieben.
use super::*;
use crate::solar::{auswerten, modulkoerper, Art};

/// Text einer belegten Angabe oder „offen“.
fn wert(v: Option<f64>, art: fn(f64) -> String) -> String {
    v.map_or_else(|| identifier("offen"), art)
}
fn reell(v: f64) -> String {
    format!("IFCREAL({})", real(v))
}
impl File {
    pub(super) fn solaranlage(&mut self, m: &Meta, level: Location, book: &Book, i: usize, contained: &mut Vec<Id>) {
        for f in auswerten(book).felder.iter().filter(|f| f.ebene == Some(i) && f.anzahl > 0) {
            let Some(x) = book.solar.feld(&f.id) else { continue };
            let Some(modul) = book.solar.modul(&x.angabe.modul) else { continue };
            let (typ, system, rgb) = match f.art {
                Art::Photovoltaik => ("SOLARPANEL", "POWERGENERATION", 0x1e3058),
                Art::Solarthermie => ("SOLARCOLLECTOR", "HEATING", 0x8e4e24),
            };
            let titel = match f.art {
                Art::Photovoltaik => tr(m, ["PV-Modul", "Modulo fotovoltaico", "PV module", "Module photovoltaïque"]),
                Art::Solarthermie => tr(m, ["Kollektor", "Collettore solare", "Solar collector", "Capteur solaire"]),
            };
            let mut ids = Vec::with_capacity(f.anzahl);
            for p in f.plaetze.iter().filter(|p| p.grund.is_none()) {
                let [s, r] = p.platz;
                let mut faces = Vec::with_capacity(12);
                modulkoerper(f, p, 0., |points, color| faces.push(crate::baukoerper::Face { points, color }));
                let shape = self.triangulated(&faces, rgb);
                let at = self.place(level.place, 0., 0., 0., None);
                let key = format!("solar/{}/{s}/{r}", f.id);
                let tag = format!("{}-{}-{}", f.name, r + 1, s + 1);
                let id = self.root(
                    "SOLARDEVICE",
                    &key,
                    &format!("{titel} {}", modul.name),
                    &format!("$,#{at},#{shape},{},.{typ}.", label(&tag)),
                );
                let seite = f.seiten.get(p.seite);
                self.properties(id, &key, &tag, &[
                    ("Row", format!("IFCINTEGER({})", r + 1)),
                    ("Column", format!("IFCINTEGER({})", s + 1)),
                    ("TiltDegree", reell(f.neigung)),
                    ("AzimuthDegreeFromNorth", wert(seite.and_then(|s| s.azimut), reell)),
                ]);
                ids.push(id);
            }
            let key = format!("solar-field/{}", f.id);
            let feld = self.root("DISTRIBUTIONSYSTEM", &key, &f.name, &format!("$,$,.{system}."));
            self.root("RELASSIGNSTOGROUP", &key, "", &format!("({}),$,#{feld}", refs(&ids)));
            let mut werte = vec![
                ("ModuleCount", format!("IFCINTEGER({})", f.anzahl)),
                ("ModuleWidth", length(modul.breite / 1000.)),
                ("ModuleLength", length(modul.laenge / 1000.)),
                ("ModuleThickness", wert(f.dicke, length)),
                ("ModuleArea", area(f.modulflaeche)),
                ("ModuleMassKg", wert(modul.masse, reell)),
                ("SubstructureMassKgPerModule", wert(x.angabe.unterbau.as_ref().map(|u| u.wert), reell)),
                ("ModuleSource", identifier(&modul.beleg.text())),
            ];
            match f.art {
                Art::Photovoltaik => {
                    werte.push(("NominalPowerWattPerModule", wert(modul.leistung, reell)));
                    werte.push(("InstalledPowerKilowattPeak", wert(f.leistung, reell)));
                }
                Art::Solarthermie => werte.push(("ApertureAreaPerCollector", wert(modul.apertur, area))),
            }
            self.properties(feld, &key, &f.name, &werte);
            contained.extend(ids);
        }
    }
}
