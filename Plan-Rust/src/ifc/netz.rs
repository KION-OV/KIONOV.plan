use super::*;
use crate::netze::fachmodell::Product;
impl File {
    pub(super) fn net_product(&mut self, level: Location, v: &Product) -> Id {
        let [x, y, z] = v.p;
        let fremd = v.axis.is_none().then(|| self.fremdes_geraet(v, level.place)).flatten(); // IFC-10
        let pos = fremd.map_or_else(|| self.place(level.place, x, y, z, None), |f| f.0);
        let [w, h] = v.size;
        let mut props = vec![
            ("System", identifier(&v.system)),
            ("Status", identifier(&v.status)),
        ];
        if let Some(value) = v.value {
            props.push(("DesignInput", format!("IFCREAL({})", real(value))));
            props.push(("InputUnit", identifier(v.unit)));
        }
        let solid = if fremd.is_some() {
            0
        } else if let Some([a, b, c]) = v.axis {
            let l = a.hypot(b).hypot(c);
            let xy = a.hypot(b);
            let (rx, ry) = if xy < 1e-8 {
                (1., 0.)
            } else {
                (-b / xy, a / xy)
            };
            let point = self.entity("IFCCARTESIANPOINT((0.,0.,0.))".into());
            let axis = self.entity(format!(
                "IFCDIRECTION(({},{},{}))",
                real(a / l),
                real(b / l),
                real(c / l)
            ));
            let perpendicular =
                self.entity(format!("IFCDIRECTION(({},{},0.))", real(rx), real(ry)));
            let place = self.entity(format!(
                "IFCAXIS2PLACEMENT3D(#{point},#{axis},#{perpendicular})"
            ));
            let rund = self.rundes_profil(v); // IFC-10
            let profile = rund.unwrap_or_else(|| {
                self.entity(format!(
                    "IFCRECTANGLEPROFILEDEF(.AREA.,$,$,{},{} )",
                    real(w),
                    real(h)
                ))
            });
            props.extend([
                ("Length3D", length(l)),
                ("Width", length(w)),
                ("Height", length(h)),
            ]);
            if let Some([a, b]) = v.ends {
                props.push(("FromNode", identifier(&format!("N-{a}"))));
                props.push(("ToNode", identifier(&format!("N-{b}"))));
            }
            self.extrude(profile, place, l, v.color)
        } else {
            props.push(("Symbolic", "IFCBOOLEAN(.T.)".into()));
            if let Some(i) = v.anchor {
                props.push(("SourceItem", identifier(&i.to_string())));
            }
            self.brick([-w * 0.5, -h * 0.5, -0.025], [w, h, 0.05], v.color)
        };
        let rep = fremd.map_or_else(|| self.body(&[solid]), |f| f.1);
        let klasse = self.fremde_klasse(v);
        let id = self.root(
            klasse.as_deref().unwrap_or(v.kind),
            &v.key,
            &v.name,
            &format!("$,#{pos},#{rep},{},.NOTDEFINED.", label(&v.tag)),
        );
        self.properties(id, &v.key, &v.tag, &props);
        self.fremde_angaben(&v.key, id); // IFC-10
        self.systems.entry(v.system.clone()).or_default().push(id);
        id
    }
    pub(super) fn net_systems(&mut self) {
        for (system, ids) in std::mem::take(&mut self.systems) {
            let key = format!("net-system/{system}");
            let fremd = self.fremde_anlage(&system); // IFC-10
            let id = fremd.unwrap_or_else(|| self.root("DISTRIBUTIONSYSTEM", &key, &system, "$,$,.NOTDEFINED."));
            self.root(
                "RELASSIGNSTOGROUP",
                &key,
                "",
                &format!("({}),$,#{id}", refs(&ids)),
            );
        }
    }
}
