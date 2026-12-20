use crate::{
    kern::{self, Doc, Item, Kind, Op, Pt},
    lokal,
};

pub fn ai() -> Result<(), String> {
    let started = std::time::Instant::now();
    let server = lokal::Backend::launch()?;
    println!(
        "Lokales Modell bereit nach {:.1} s",
        started.elapsed().as_secs_f32()
    );
    let doc = kern::apply(
        &Doc::default(),
        &[Op::Add {
            item: Item {
                kind: Kind::Wall,
                a: Pt::new(0., 2.),
                b: Pt::new(8., 2.),
                ..Default::default()
            },
        }],
    )?;
    let ops=server.ask(&doc,Some(1),"Setze in die gewählte Wand mittig ein 2 Meter breites Fenster. Brüstung 0,90 m, Höhe 1,50 m. Sonst nichts ändern.")?;
    println!("{}", serde_json::to_string(&ops).unwrap());
    let next = kern::apply(&doc, &ops)?;
    if next.items.len() != 2
        || doc.items[0] != next.items[0]
        || !next.items.iter().any(|o| {
            o.kind == Kind::Window
                && o.host == 1
                && (o.a.x - 3.).abs() < 0.001
                && (o.b.x - 5.).abs() < 0.001
                && (o.sill - 0.9).abs() < 0.001
                && (o.height - 1.5).abs() < 0.001
        })
    {
        return Err("Fensterposition oder Maße falsch".into());
    }
    println!(
        "Fensterprüfung OK nach {:.1} s",
        started.elapsed().as_secs_f32()
    );
    let ops=server.ask(&next,Some(1),"Verschiebe die gewählte Wand um 40 Zentimeter nach rechts. Ihre Öffnungen folgen automatisch. Nur move für die Wand.")?;
    println!("{}", serde_json::to_string(&ops).unwrap());
    let final_doc = kern::apply(&next, &ops)?;
    if final_doc.items.len() != 2
        || (final_doc.items[0].a.x - 0.4).abs() > 1e-6
        || (final_doc.items[1].a.x - 3.4).abs() > 1e-6
    {
        return Err("Bewegung falsch".into());
    }
    println!(
        "Mitgeführte Öffnung OK nach {:.1} s",
        started.elapsed().as_secs_f32()
    );
    Ok(())
}
