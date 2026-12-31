// Ear clipping for concave rooms. Order of points may be clockwise or anticlockwise.
pub(super) fn outline(p: &Painter, points: &[Pos2], fill: Color32) {
    if points.len() < 3 || points.len() > 1500 {
        return;
    }
    let cross = |v: Vec2, w: Vec2| v.x * w.y - v.y * w.x;
    let a = (0..points.len())
        .map(|i| {
            cross(
                points[i].to_vec2(),
                points[(i + 1) % points.len()].to_vec2(),
            )
        })
        .sum::<f32>()
        .signum();
    let mut ring = points.to_vec();
    let mut mesh = Mesh::default();
    for _ in 0..points.len() {
        if ring.len() < 3 {
            break;
        }
        let n = ring.len();
        let mut cut = false;
        for i in 0..n {
            let u = ring[(i + n - 1) % n];
            let v = ring[i];
            let w = ring[(i + 1) % n];
            let signed = a * cross(v - u, w - u);
            if signed.abs() < 0.0001 {
                ring.remove(i);
                cut = true;
                break;
            }
            if signed < 0. {
                continue;
            }
            if ring.iter().any(|&q| {
                q != u
                    && q != v
                    && q != w
                    && a * cross(v - u, q - u) >= 0.
                    && a * cross(w - v, q - v) >= 0.
                    && a * cross(u - w, q - w) >= 0.
            }) {
                continue;
            }
            let b = mesh.vertices.len() as u32;
            for x in [u, v, w] {
                mesh.colored_vertex(x, fill)
            }
            mesh.add_triangle(b, b + 1, b + 2);
            ring.remove(i);
            cut = true;
            break;
        }
        if !cut {
            break;
        }
    }
    if !mesh.vertices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}
