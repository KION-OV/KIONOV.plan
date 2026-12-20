use super::*;
use std::io::SeekFrom;

fn read_le<R: Read, const N: usize>(r: &mut R) -> Result<[u8; N]> {
    let mut a = [0; N];
    r.read_exact(&mut a).map_err(io)?;
    Ok(a)
}
const MAX_HEADER: u64 = 32 * 1024 * 1024;
fn at(f: &mut impl Seek, n: u64) -> Result<()> {
    f.seek(SeekFrom::Start(n)).map_err(io)?;
    Ok(())
}
// Vor der Dekodierung die variablen Kopfdaten auf die tatsächliche Dateilänge begrenzen.
fn las_header(f: &mut BufReader<impl Read + Seek>, c: &Collector) -> Result<()> {
    let bad = "Ungültiger LAS/LAZ-Kopf oder zu große Metadaten.";
    let h = ::las::raw::Header::read_from(&mut *f).map_err(io)?;
    let len = c.info.bytes;
    let start = h.offset_to_point_data as u64;
    let size = h.point_data_record_length as u64;
    let zipped = (h.point_data_record_format & 0x80) != 0;
    if zipped != (c.info.format == Format::Laz) {
        return Err("LAS- oder LAZ-Kennung weicht von der Dateiendung ab.".into());
    }
    let mut total = u64::from(h.number_of_point_records);
    if let Some(ext) = h.large_file.as_ref() {
        if ext.number_of_point_records > 0 {
            if total > 0 && total != ext.number_of_point_records {
                return Err(bad.into());
            }
            total = ext.number_of_point_records;
        }
    }
    let mut pos = h.header_size as u64;
    if !(1..=LIMIT).contains(&total)
        || !(20..=512).contains(&size)
        || start >= len
        || start > MAX_HEADER
        || pos > start
        || h.number_of_variable_length_records > 65536
    {
        return Err(bad.into());
    }
    for _ in 0..h.number_of_variable_length_records {
        if pos + 54 > start {
            return Err(bad.into());
        }
        at(f, pos + 20)?;
        let n = u16::from_le_bytes(read_le(f)?) as u64;
        pos += 54 + n;
        if pos > start {
            return Err(bad.into());
        }
    }
    let end = if zipped {
        start + 8
    } else {
        start + size * total
    };
    if end > len {
        return Err("Die LAS-Punktliste ist abgeschnitten.".into());
    }
    if let Some(ext) = h.evlr {
        if ext.number_of_evlrs > 0 {
            let mut off = ext.start_of_first_evlr;
            if off < end
                || off > len
                || len - off > MAX_HEADER
                || (!zipped && off - end > MAX_HEADER)
                || ext.number_of_evlrs > 65536
            {
                return Err(bad.into());
            }
            for _ in 0..ext.number_of_evlrs {
                if off + 60 > len {
                    return Err(bad.into());
                }
                at(f, off + 20)?;
                let n = u64::from_le_bytes(read_le(f)?);
                if n > len - off - 60 {
                    return Err(bad.into());
                }
                off += 60 + n;
            }
        }
    }
    if zipped {
        at(f, start)?;
        let offset = i64::from_le_bytes(read_le(f)?);
        if offset > 0 {
            let at_table = offset as u64;
            if at_table < end || at_table + 8 > len {
                return Err("LAZ-Blocktabelle fehlt.".into());
            }
            at(f, at_table + 4)?;
            if u32::from_le_bytes(read_le(f)?) > 4_000_000 {
                return Err("LAZ-Blocktabelle zu groß.".into());
            }
        }
    }
    at(f, 0)
}

pub(super) fn las(
    mut f: BufReader<impl Read + Seek + Send + Sync + 'static>,
    c: &mut Collector,
) -> Result<()> {
    las_header(&mut f, c)?;
    let mut reader = ::las::Reader::new(f).map_err(io)?;
    let head = reader.header();
    let v = head.transforms();
    c.info.las = Some([
        [v.x.scale, v.y.scale, v.z.scale],
        [v.x.offset, v.y.offset, v.z.offset],
    ]);
    c.total = head.number_of_points();
    if c.total == 0 || c.total > LIMIT {
        return Err(BAD.into());
    }
    let n = c.total;
    while c.info.records < n {
        let start = c.info.records;
        let batch = reader.read_points(16384.min(n - start)).map_err(io)?;
        for p in batch.points() {
            let p = p.map_err(io)?;
            if p.is_withheld {
                c.tick()?;
                continue;
            }
            let rgb = p
                .color
                .map(|v| [v.red, v.green, v.blue].map(|n| (n >> 8) as u8));
            c.add([p.x, p.y, p.z], rgb)?;
        }
        if c.info.records == start {
            return Err("Unvollständige LAS-Punktdaten.".into());
        }
    }
    Ok(())
}

pub(super) fn e57(mut f: BufReader<impl Read + Seek>, c: &mut Collector) -> Result<()> {
    if c.info.unit != Unit::Metre {
        return Err("Für E57 gilt die Einheit Meter.".into());
    }
    let h = ::e57::Header::read(&mut f).map_err(io)?;
    if h.phys_length != c.info.bytes
        || h.phys_xml_offset >= h.phys_length
        || h.xml_length > MAX_HEADER
        || h.xml_length > h.phys_length - h.phys_xml_offset
    {
        return Err("Ungültige E57-Länge oder zu große XML-Daten.".into());
    }
    f.rewind().map_err(io)?;
    let mut reader = ::e57::E57Reader::new(f).map_err(io)?;
    let stations = reader.pointclouds();
    if stations.is_empty() || stations.len() > 4096 {
        return Err("Keine passende Anzahl von E57-Stationen.".into());
    }
    for s in &stations {
        if s.records > LIMIT - c.total
            || s.prototype.len() > 256
            || s.file_offset >= c.info.bytes
            || !(s.has_cartesian() || s.has_spherical())
        {
            return Err("Ungültige E57-Punktbeschreibung.".into());
        }
        c.total += s.records;
    }
    for (i, s) in stations.iter().enumerate() {
        c.scan = i as u16;
        let (t, q) = if let Some(transform) = s.transform.as_ref() {
            let a = &transform.translation;
            let b = &transform.rotation;
            ([a.x, a.y, a.z], [b.w, b.x, b.y, b.z])
        } else {
            ([0.; 3], [1., 0., 0., 0.])
        };
        if !valid(t) || !unit_quaternion(q) {
            return Err("Ungültige E57-Stationslage.".into());
        }
        c.info.poses.push(Pose {
            count: s.records,
            t,
            q,
        });
        let mut iter = reader.pointcloud_simple(s).map_err(io)?;
        iter.apply_pose(true);
        iter.spherical_to_cartesian(true);
        iter.cartesian_to_spherical(false);
        iter.normalize_color(true);
        iter.intensity_to_color(false);
        let start = c.info.records;
        for p in iter {
            let p = p.map_err(io)?;
            let ::e57::CartesianCoordinate::Valid { x, y, z } = p.cartesian else {
                c.tick()?;
                continue;
            };
            let rgb = p
                .color
                .map(|a| [a.red, a.green, a.blue].map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
            c.add([x, y, z], rgb)?;
        }
        if c.info.records - start != s.records {
            return Err(format!("E57-Station {} ist unvollständig.", i + 1));
        }
    }
    Ok(())
}
