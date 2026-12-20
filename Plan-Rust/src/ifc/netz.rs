use super::*;
use crate::netze::fachmodell::Product;
impl File {
    pub(super) fn net_product(&mut self, level: Location, v: &Product) -> Id {
        let [x, y, z] = v.p;
        let pos = self.place(level.place, x, y, z, None);
        let [w, h] = v.size;
        let mut props = vec![
            ("System", identifier(&v.system)),
            ("Status", identifier(&v.status)),
        ];
        if let Some(value) = v.value {
            props.push(("DesignInput", format!("IFCREAL({})", real(value))));
            props.push(("InputUnit", identifier(v.unit)));
        }
        let solid = if let Some([a, b, c]) = v.axis {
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
            let profile = self.entity(format!(
                "IFCRECTANGLEPROFILEDEF(.AREA.,$,$,{},{} )",
                real(w),
                real(h)
            ));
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
        let rep = self.body(&[solid]);
        let id = self.root(
            v.kind,
            &v.key,
            &v.name,
            &format!("$,#{pos},#{rep},{},.NOTDEFINED.", label(&v.tag)),
        );
        self.properties(id, &v.key, &v.tag, &props);
        self.systems.entry(v.system.clone()).or_default().push(id);
        id
    }
    pub(super) fn net_systems(&mut self) {
        for (system, ids) in std::mem::take(&mut self.systems) {
            let key = format!("net-system/{system}");
            let id = self.root("DISTRIBUTIONSYSTEM", &key, &system, "$,$,.NOTDEFINED.");
            self.root(
                "RELASSIGNSTOGROUP",
                &key,
                "",
                &format!("({}),$,#{id}", refs(&ids)),
            );
        }
    }
}
