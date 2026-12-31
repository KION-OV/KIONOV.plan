fn display(l: Lang, r: &kh::ResultSet, id: &str) -> String {
    match r.values.get(id) {
        Some(Input::Number(x)) => l.num(*x, if id == "mean_u" { 3 } else { 2 }),
        Some(Input::Flag(x)) => if *x {
            l.t("Ja", "Sì")
        } else {
            l.t("Nein", "No")
        }
        .into(),
        Some(Input::Text(v)) if !v.is_empty() => match v.as_str() {
            "Non soddisfatto" => l.t("nicht erfüllt", "Non soddisfatto").into(),
            "Soddisfatto" => l.t("erfüllt", "Soddisfatto").into(),
            _ => v.clone(),
        },
        _ => "–".into(),
    }
}
fn rating_summary(l: Lang, r: &kh::ResultSet) -> String {
    let overall = display(l, r, "rating");
    let winter = display(l, r, "winter_class");
    if overall == winter || winter == "–" || overall == "–" {
        return overall;
    }
    format!("{overall} · {} {winter}", l.t("Winter", "Inverno"))
}

fn monthly_or_log(ui: &mut Ui, r: Rect, page: usize, l: Lang, a: &kh::ResultSet) -> bool {
    if page == 4 {
        let cols = [
            (l.t("Monat", "Mese"), 0.14),
            ("Qh", 0.15),
            ("Qc", 0.15),
            ("Qh ref", 0.15),
            ("Qc ref", 0.15),
            (l.t("WW", "ACS"), 0.14),
            ("PV", 0.12),
        ];
        let rows = a
            .months
            .iter()
            .map(|m| {
                let mut row = vec![format!("{:02}", m.month)];
                for v in [
                    m.heating,
                    m.cooling,
                    m.heating_ref,
                    m.cooling_ref,
                    m.hot_water,
                    m.pv,
                ] {
                    row.push(opt(l, v, 1, ""));
                }
                row
            })
            .collect::<Vec<_>>();
        table(ui, r, "kh-137-months", &cols, &rows, None);
        return true;
    }
    if page == 8 {
        let rows = a
            .sections
            .iter()
            .map(|x| {
                vec![
                    x.sheet.clone(),
                    x.formulas.to_string(),
                    x.numeric.to_string(),
                    x.unavailable.to_string(),
                    x.engine_errors.to_string(),
                ]
            })
            .collect::<Vec<_>>();
        table(
            ui,
            r,
            "kh-137-log",
            &[
                (l.t("Bereich", "Area"), 0.39),
                (l.t("Formeln", "Formule"), 0.16),
                (l.t("Zahlen", "Numeri"), 0.15),
                (l.t("Fehlwert", "Mancante"), 0.15),
                (l.t("Fehler", "Errori"), 0.15),
            ],
            &rows,
            None,
        );
        return true;
    }
    false
}
