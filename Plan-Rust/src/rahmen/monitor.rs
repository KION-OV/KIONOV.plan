//! Eine gespeicherte Fensterposition gilt auf dem virtuellen Desktop in Pixeln.
//! Fenstergrößen bleiben in egui-Punkten und folgen der lokalen Skalierung.
use eframe::egui::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Lage {
    position: [i32; 2],
    groesse: [f32; 2],
}

#[derive(Clone, Copy)]
pub(crate) enum Fenster {
    Tabelle,
    Detail,
    Diagramme,
    Raeume,
}
const ALLE: [Fenster; 4] = [
    Fenster::Tabelle,
    Fenster::Detail,
    Fenster::Diagramme,
    Fenster::Raeume,
];

fn titel_erreichbar([x, y]: [i32; 2], [l, t, r, b]: [i32; 4], s: f32) -> bool {
    x.saturating_add((144. * s) as i32) <= r
        && x >= l - (16. * s) as i32
        && y >= t - (12. * s) as i32
        && y.saturating_add((36. * s) as i32) <= b
}
fn passt(mut lage: Lage, bereich: Option<[i32; 4]>, s: f32) -> Option<Lage> {
    let [l, t, r, b] = bereich?;
    if !titel_erreichbar(lage.position, [l, t, r, b], s) || !s.is_finite() || s <= 0. {
        return None;
    }
    let [x, y] = lage.position;
    for (i, (abstand, min)) in [(r - x, 430.), (b - y, 260.)].into_iter().enumerate() {
        let max = abstand as f32 / s - if i == 0 { 16. } else { 46. };
        if max < min {
            return None;
        }
        lage.groesse[i] = lage.groesse[i].clamp(min, max);
    }
    Some(lage)
}

#[cfg(windows)]
fn arbeitsflaeche([x, y]: [i32; 2]) -> Option<[i32; 4]> {
    #[repr(C)]
    struct Info {
        size: u32,
        monitor: [i32; 4],
        work: [i32; 4],
        flags: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MonitorFromRect(rect: *const [i32; 4], flags: u32) -> *mut std::ffi::c_void;
        fn GetMonitorInfoW(handle: *mut std::ffi::c_void, info: *mut Info) -> i32;
    }
    let rect = [x, y, x.saturating_add(100), y.saturating_add(32)];
    let mut info = Info {
        size: std::mem::size_of::<Info>() as u32,
        monitor: [0; 4],
        work: [0; 4],
        flags: 0,
    };
    // SAFETY: RECT sind vier LONG, Info entspricht MONITORINFO. Beide Puffer
    // bleiben für die synchronen Win32-Aufrufe gültig. Kein Zugriff bei NULL.
    unsafe {
        let h = MonitorFromRect(&rect, 0);
        (!h.is_null() && GetMonitorInfoW(h, &mut info) != 0).then_some(info.work)
    }
}
#[cfg(not(windows))]
fn arbeitsflaeche(_position: [i32; 2]) -> Option<[i32; 4]> {
    None
}

pub(super) fn lesen(c: &Context) -> [Option<Lage>; 4] {
    ALLE.map(|f| c.data(|d| d.get_temp(f.id())))
}
pub(super) fn setzen(c: &Context, orte: [Option<Lage>; 4]) {
    c.data_mut(|d| {
        for (f, ort) in ALLE.into_iter().zip(orte) {
            d.remove::<Lage>(f.id());
            d.remove::<Option<Lage>>(f.id().with("Start"));
            if let Some(l) = ort {
                d.insert_temp(f.id(), l);
            }
        }
    });
}
pub(super) fn zurueck(c: &Context) -> bool {
    c.data_mut(|d| d.remove_temp::<bool>(Id::new("Alle andocken")))
        .unwrap_or_default()
}
impl Fenster {
    fn id(self) -> Id {
        Id::new(("CAE-Fenster", self as u8))
    }
    pub(crate) fn starten(self, c: &Context, titel: String, groesse: [f32; 2]) -> ViewportBuilder {
        let b = ViewportBuilder::default()
            .with_title(titel)
            .with_inner_size(groesse)
            .with_min_inner_size([430., 260.]);
        if std::env::args_os().any(|a| a == "--cae-probe") {
            return b
                .with_active(false)
                .with_position([-7200., 0.])
                .with_taskbar(false);
        }
        let s = c.pixels_per_point();
        // Den Builder während eines Ziehvorgangs unverändert lassen.
        let start = c.data_mut(|d| {
            let k = self.id().with("Start");
            if let Some(l) = d.get_temp::<Option<Lage>>(k) {
                return l;
            }
            let l = d
                .get_temp::<Lage>(self.id())
                .and_then(|l| passt(l, arbeitsflaeche(l.position), s));
            d.insert_temp(k, l);
            l
        });
        if let Some(l) = start {
            b.with_position(l.position.map(|p| p as f32 / s))
                .with_inner_size(l.groesse)
        } else {
            let max = c
                .input(|i| i.viewport().monitor_size)
                .unwrap_or(vec2(1200., 900.));
            b.with_inner_size([
                groesse[0].min((max.x - 50.).max(430.)),
                groesse[1].min((max.y - 120.).max(260.)),
            ])
        }
    }

    pub(crate) fn andocken(self, c: &Context, klasse: ViewportClass) -> bool {
        let alle = c.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::Home));
        if alle {
            c.data_mut(|d| d.insert_temp(Id::new("Alle andocken"), true));
        }
        let mut ende = alle
            || klasse == ViewportClass::Embedded
            || c.input(|i| i.viewport().close_requested())
            || (!c.wants_keyboard_input()
                && c.input_mut(|i| {
                    i.consume_key(Modifiers::CTRL, Key::Enter)
                        || i.consume_key(Modifiers::COMMAND, Key::Enter)
                }));
        if cfg!(windows) && !std::env::args_os().any(|a| a == "--cae-probe") {
            let v = c.input(|i| i.viewport().clone());
            if let (Some(a), Some(b)) = (v.outer_rect, v.inner_rect) {
                if v.minimized != Some(true) && v.maximized != Some(true) && b.is_positive() {
                    let s = c.pixels_per_point();
                    let position = [a.left(), a.top()].map(|x| (x * s).round() as i32);
                    let ort = Lage {
                        position,
                        groesse: [b.width(), b.height()],
                    };
                    let bereich = arbeitsflaeche(position);
                    let seit = self.id().with("außerhalb");
                    if let Some(l) = passt(ort, bereich, s) {
                        c.data_mut(|d| d.remove::<f64>(seit));
                        c.data_mut(|d| d.insert_temp(self.id(), l));
                        if let Some([x, y, r, u]) = bereich {
                            if a.width() * s > (r - x) as f32 + 20.
                                || a.height() * s > (u - y) as f32 + 20.
                            {
                                c.send_viewport_cmd(ViewportCommand::InnerSize(l.groesse.into()));
                            }
                        }
                    } else if !bereich.is_some_and(|b| titel_erreichbar(position, b, s))
                        && !c.input(|i| i.pointer.any_down())
                    {
                        // Beim Ziehen über eine Kante kann die Titelleiste
                        // kurzzeitig zwischen zwei Arbeitsflächen liegen.
                        let jetzt = c.input(|i| i.time);
                        let beginn = c.data_mut(|d| *d.get_temp_mut_or_insert_with(seit, || jetzt));
                        if jetzt - beginn > 0.85 {
                            ende = true;
                            c.data_mut(|d| d.remove::<Lage>(self.id()));
                        } else {
                            c.request_repaint_after(std::time::Duration::from_secs(1));
                        }
                    }
                }
            }
            c.request_repaint_after(std::time::Duration::from_secs(2));
        }
        if ende {
            c.data_mut(|d| d.remove::<Option<Lage>>(self.id().with("Start")));
            c.request_repaint_of(ViewportId::ROOT);
        }
        ende
    }
    pub(super) fn beenden(self, c: &Context) {
        c.data_mut(|d| {
            d.remove::<Option<Lage>>(self.id().with("Start"));
            d.remove::<f64>(self.id().with("außerhalb"));
        });
    }
}

#[test]
fn monitorwechsel_und_skalierung() {
    let l = Lage {
        position: [-1910, 12],
        groesse: [1340., 800.],
    };
    let links = Some([-1920, 0, 0, 1080]);
    assert!(passt(l, None, 1.).is_none());
    assert!(passt(l, Some([0, 0, 1920, 1080]), 1.).is_none());
    assert_eq!(passt(l, links, 1.25).unwrap().groesse, l.groesse);
    let klein = passt(l, links, 2.).unwrap();
    assert!(klein.groesse[0] < 960. && klein.groesse[1] < 540.);
    assert!(passt(l, Some([-1920, 0, -1280, 480]), 2.).is_none());
}
