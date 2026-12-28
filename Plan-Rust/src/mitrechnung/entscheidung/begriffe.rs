//! Kurze Erklärungen, wo ein Fachwort steht.

/// Wortteil in Kleinbuchstaben und Erklärung. Der erste Treffer gilt.
const BEGRIFFE: &[(&str, &str)] = &[
    ("heizlast", "So viel Leistung braucht die Heizung am kältesten Tag. Weniger ist besser."),
    ("heizwärmebedarf", "So viel Wärme braucht das Gebäude im Jahr. Weniger ist besser."),
    ("wärmeverlust", "So viel Wärme geht über Wände, Fenster, Dach und Boden verloren."),
    ("auslastung", "Zeigt, wie viel der Tragfähigkeit genutzt wird. Über 100 % ist das Bauteil zu schwach."),
    ("ausnutzung", "Zeigt, wie viel der Tragfähigkeit genutzt wird. Über 100 % ist das Bauteil zu schwach."),
    ("spannweite", "Freier Abstand zwischen zwei Auflagern, etwa zwischen tragenden Wänden."),
    ("sturz", "Balken über einem Fenster oder einer Tür. Er trägt die Last darüber."),
    ("übertemperatur", "Stunden im Jahr, in denen es im Raum zu warm ist. Weniger ist besser."),
    ("überhitzung", "Gibt an, wie stark sich Räume im Sommer aufheizen. Weniger ist besser."),
    ("luftwechsel", "So oft wird die Raumluft in einer Stunde erneuert."),
    ("co₂", "Steigt der Wert, ist die Luft verbraucht. Lüften senkt ihn."),
    ("co2", "Steigt der Wert, ist die Luft verbraucht. Lüften senkt ihn."),
    ("tageslicht", "Zeigt, wie viel Licht von außen in den Raum kommt. Mehr ist meist besser."),
    ("u-wert", "Zeigt, wie viel Wärme durch ein Bauteil geht. Ein kleiner Wert heißt: gut gedämmt."),
    ("kosten", "Summe der bekannten Preise. Fehlende Preise sind nicht enthalten und werden genannt."),
];
pub(crate) const UEBERSCHLAG: &str =
    "Mit Startannahmen gerechnet. Gut zum Vergleichen, aber kein Nachweis und kein Angebot.";

pub(crate) fn erklaerung(wort: &str) -> Option<&'static str> {
    let wort = wort.to_lowercase();
    BEGRIFFE.iter().find(|(b, _)| wort.contains(b)).map(|(_, t)| *t)
}
