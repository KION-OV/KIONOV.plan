//! Planare Kalibrierung ohne Fremdsolver. Eine Homografie pro Foto liefert
//! die Orientierung und eine erste gemeinsame intrinsische Matrix. Danach
//! werden Optik und Kameraposen zusammen gegen die Bildpunkte ausgeglichen.
use super::{board, control, quality, Lens, Photo, Point, Result, Sample, COUNT};
use nalgebra::{DMatrix, DVector, Matrix3, Rotation3, Vector3};
use std::sync::atomic::{AtomicBool, Ordering};
type Mat = Matrix3<f64>;
type V = Vector3<f64>;
pub(super) fn predict(lens: Lens, pose: &[f64], i: usize) -> Option<Point> {
    let [x, y] = board(i);
    let at = Rotation3::new(V::new(pose[0], pose[1], pose[2])) * V::new(x, y, 0.)
        + V::new(pose[3], pose[4], pose[5]);
    lens.project([at[0], at[1], at[2]])
}
fn solve(a: DMatrix<f64>, b: DVector<f64>) -> Result<DVector<f64>> {
    let s = a.svd(true, true);
    let max = s.singular_values.max();
    if !max.is_finite() || s.singular_values.min() < max * 1.0e-6 || max < 1.0e-9 {
        return Err("Bildachsen nicht ausreichend unabhängig. Messfeld aus schrägen Blickrichtungen aufnehmen.".into());
    }
    s.solve(&b, max * 1.0e-9)
        .map_err(|_| "Kameraparameter nicht bestimmbar.".into())
}
fn approximate(view: &Photo) -> Result<Mat> {
    let [w, h] = view.size.map(f64::from);
    let k = w.max(h);
    let n = (0..COUNT).filter(|i| !control(*i)).count();
    let mut a = DMatrix::zeros(n * 2, 8);
    let mut b = DVector::zeros(n * 2);
    for (j, i) in (0..COUNT).filter(|i| !control(*i)).enumerate() {
        let [x, y] = board(i);
        let [u, v] = view.centers[i];
        let (u, v) = ((u - 0.5 * w) / k, (v - 0.5 * h) / k);
        let r = j * 2;
        for (c, val) in [x, y, 1., 0., 0., 0., -x * u, -y * u]
            .into_iter()
            .enumerate()
        {
            a[(r, c)] = val
        }
        for (c, val) in [0., 0., 0., x, y, 1., -x * v, -y * v]
            .into_iter()
            .enumerate()
        {
            a[(r + 1, c)] = val
        }
        b[r] = u;
        b[r + 1] = v;
    }
    let h = solve(a, b)?;
    Ok(Mat::new(h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1.))
}
fn start_lens(size: [u32; 2], maps: &[Mat]) -> Result<Lens> {
    // Für B = K^-T K^-1 sind die ersten beiden Spalten einer entzerrten
    // Homografie orthogonal und gleich lang. Bildschiefstellung wird hier
    // nicht geschätzt. Den Maßstab von B legen wir über B33=1 fest.
    let row = |x: V, y: V| {
        [
            x.x * y.x,
            x.y * y.y,
            x.x * y.z + x.z * y.x,
            x.y * y.z + x.z * y.y,
            x.z * y.z,
        ]
    };
    let mut a = DMatrix::zeros(2 * maps.len(), 4);
    let mut b = DVector::zeros(2 * maps.len());
    for (i, h) in maps.iter().enumerate() {
        let u = h.column(0).into_owned();
        let v = h.column(1).into_owned();
        let xx = row(u, u);
        let yy = row(v, v);
        let xy = row(u, v);
        let scale = (u.norm_squared() + v.norm_squared()).max(1.0e-12);
        for c in 0..4 {
            a[(i * 2, c)] = xy[c] / scale;
            a[(i * 2 + 1, c)] = (xx[c] - yy[c]) / scale;
        }
        b[i * 2] = -xy[4] / scale;
        b[i * 2 + 1] = (yy[4] - xx[4]) / scale;
    }
    let g = solve(a, b)?;
    let cx = -g[2] / g[0];
    let cy = -g[3] / g[1];
    let q = 1. - g[0] * cx * cx - g[1] * cy * cy;
    let (fx, fy) = ((q / g[0]).sqrt(), (q / g[1]).sqrt());
    let [w, h] = size.map(f64::from);
    let s = w.max(h);
    let m = Lens {
        size,
        fx: fx * s,
        fy: fy * s,
        cx: cx * s + 0.5 * w,
        cy: cy * s + 0.5 * h,
        ..Lens::default()
    };
    m.validate().map_err(|_|"Blickrichtungen oder Abdeckung des Messfelds reichen für eine gemeinsame Kamera nicht aus.".to_owned())?;
    Ok(m)
}
fn start_pose(l: Lens, h: &Mat) -> Result<[f64; 6]> {
    let [w, height] = l.size.map(f64::from);
    let s = w.max(height);
    let inv = Mat::new(
        s / l.fx,
        0.,
        (0.5 * w - l.cx) / l.fx,
        0.,
        s / l.fy,
        (0.5 * height - l.cy) / l.fy,
        0.,
        0.,
        1.,
    );
    let m = inv * h;
    let a = m.column(0).into_owned();
    let b = m.column(1).into_owned();
    let scale = (a.norm() + b.norm()) * 0.5;
    let x = a
        .try_normalize(1.0e-8)
        .ok_or("Erste Achse nicht bestimmbar.")?;
    let z = x
        .cross(&b)
        .try_normalize(1.0e-8)
        .ok_or("Zweite Achse nicht unabhängig.")?;
    let rot =
        Rotation3::from_matrix_unchecked(Mat::from_columns(&[x, z.cross(&x), z])).scaled_axis();
    let t = m.column(2) / scale;
    Ok([rot.x, rot.y, rot.z, t.x, t.y, t.z])
}
fn parameters(p: &[f64], i: usize) -> &[f64] {
    &p[8 + 6 * i..14 + 6 * i]
}
fn cost(views: &[Photo], v: &[f64]) -> f64 {
    let l = Lens::unpack(views[0].size, v);
    let mut err = 0.;
    for (i, frame) in views.iter().enumerate() {
        let r = parameters(v, i);
        for n in 0..COUNT {
            if control(n) {
                continue;
            }
            let Some([x, y]) = predict(l, r, n) else {
                return f64::INFINITY;
            };
            let [u, w] = frame.centers[n];
            let d = (u - x).hypot(w - y);
            err += if d <= 2. { d * d } else { 4. * (d - 1.) };
        }
    }
    err
}
fn normal(views: &[Photo], v: &[f64]) -> Result<(DMatrix<f64>, DVector<f64>)> {
    let mut a = DMatrix::zeros(v.len(), v.len());
    let mut b = DVector::zeros(v.len());
    let lens = Lens::unpack(views[0].size, v);
    for (i, f) in views.iter().enumerate() {
        let pose = parameters(v, i);
        let indices: [usize; 14] = std::array::from_fn(|j| if j < 8 { j } else { j + 6 * i });
        let mut p = [0.; 14];
        p[..8].copy_from_slice(&v[..8]);
        p[8..].copy_from_slice(pose);
        for n in 0..COUNT {
            if control(n) {
                continue;
            }
            let [x, y] = predict(lens, pose, n).ok_or("Ein Messpunkt liegt hinter der Kamera.")?;
            let [u, w] = f.centers[n];
            let err = [u - x, w - y];
            let weight = (2. / err[0].hypot(err[1]).max(2.)).sqrt();
            let mut j = [[0.; 2]; 14];
            for t in 0..14 {
                let mut next = p;
                let step = 1.0e-6 * (1. + p[t].abs());
                next[t] += step;
                let [xx, yy] = predict(Lens::unpack(f.size, &next), &next[8..], n)
                    .ok_or("Instabile Ausgangslage des Messfelds.")?;
                j[t] = [(xx - x) * weight / step, (yy - y) * weight / step];
            }
            for (r, &ii) in indices.iter().enumerate() {
                b[ii] += weight * (err[0] * j[r][0] + err[1] * j[r][1]);
                for (s, &jj) in indices[..=r].iter().enumerate() {
                    a[(ii, jj)] += j[r][0] * j[s][0] + j[r][1] * j[s][1]
                }
            }
        }
    }
    for i in 0..v.len() {
        for j in 0..i {
            a[(j, i)] = a[(i, j)]
        }
    }
    Ok((a, b))
}
pub(super) fn fit(views: &[Photo], stop: &AtomicBool) -> Result<(Lens, Vec<Sample>)> {
    if !(5..=24).contains(&views.len()) {
        return Err("Fünf bis 24 Aufnahmen desselben Messfelds wählen.".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    let size = views[0].size;
    for v in views {
        v.check()?;
        if v.size != size {
            return Err("Unterschiedliche Bildgrößen. Für jedes Objektiv und jede Auflösung ein eigenes Profil anlegen.".into());
        }
        if !ids.insert(&v.digest) {
            return Err("Dasselbe Foto wurde mehrfach gewählt.".into());
        }
    }
    let maps = views.iter().map(approximate).collect::<Result<Vec<_>>>()?;
    let start = start_lens(size, &maps)?;
    let mut v = start.parameters().to_vec();
    for h in &maps {
        v.extend(start_pose(start, h)?)
    }
    let mut prev = cost(views, &v);
    if !prev.is_finite() {
        return Err("Ungültige Bildprojektion.".into());
    }
    let mut lambda = 1.0e-3_f64;
    for _ in 0..55 {
        if stop.load(Ordering::Relaxed) {
            return Err("Berechnung abgebrochen.".into());
        }
        let (a, b) = normal(views, &v)?;
        let mut gain = 0.;
        let mut any = false;
        for _ in 0..9 {
            let mut lhs = a.clone();
            for i in 0..v.len() {
                lhs[(i, i)] += lambda * a[(i, i)].max(1.0e-8)
            }
            let Some(f) = lhs.cholesky() else {
                lambda *= 10.;
                continue;
            };
            let dv = f.solve(&b);
            let next: Vec<_> = v.iter().zip(&dv).map(|(x, dx)| x + dx).collect();
            let now = cost(views, &next);
            if now < prev {
                gain = (prev - now) / prev.max(1.);
                v = next;
                prev = now;
                any = true;
                lambda = (lambda / 3.).max(1.0e-11);
                break;
            }
            lambda *= 8.;
        }
        if !any || gain < 1.0e-11 {
            break;
        }
    }
    let lens = Lens::unpack(size, &v);
    lens.validate()?;
    let samples = views
        .iter()
        .enumerate()
        .map(|(ix, photo)| Sample {
            photo: photo.clone(),
            pose: parameters(&v, ix).try_into().unwrap(),
        })
        .collect::<Vec<_>>();
    quality(lens, &samples)?;
    Ok((lens, samples))
}
