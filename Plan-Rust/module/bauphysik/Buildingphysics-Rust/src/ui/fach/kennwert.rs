pub fn stat(p: &Painter, r: Rect, label: &str, value: &str, accent: bool) {
    fit(
        p,
        boxat(r.left() + 13., r.top() + 8., r.width() - 26., 17.),
        label,
        font(12.),
        DIM,
    );
    fit(
        p,
        boxat(r.left() + 13., r.top() + 26., r.width() - 26., 30.),
        value,
        title(18.),
        if accent { PET } else { INK },
    );
}
