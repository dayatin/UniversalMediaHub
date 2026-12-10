//! Pure-Rust binary EXIF, GPS, and image dimension extractor across JPEG, PNG, WebP, and HEIC/AVIF (`Subphase 4.1.1`).

#![forbid(unsafe_code)]

use std::path::Path;

/// Extracted photographic EXIF, camera optics, dimensions, and GPS telemetry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhotoExifMetadata {
    /// Capture timestamp formatted as ISO 8601 (`YYYY-MM-DDTHH:MM:SSZ`) when present.
    pub date_taken: Option<String>,
    /// Image pixel width.
    pub width: Option<u32>,
    /// Image pixel height.
    pub height: Option<u32>,
    /// EXIF orientation (`1..=8`).
    pub orientation: Option<u16>,
    /// Camera manufacturer (`Make`).
    pub camera_make: Option<String>,
    /// Camera model (`Model`).
    pub camera_model: Option<String>,
    /// Lens model (`LensModel`).
    pub lens_model: Option<String>,
    /// ISO sensitivity (`ISOSpeedRatings`).
    pub iso: Option<u32>,
    /// Exposure time in seconds (`ExposureTime`).
    pub exposure_time_sec: Option<f64>,
    /// Aperture f-number (`FNumber`).
    pub f_number: Option<f32>,
    /// Focal length in millimeters (`FocalLength`).
    pub focal_length_mm: Option<f32>,
    /// Signed decimal WGS84 latitude (`+N` / `-S`).
    pub gps_latitude: Option<f64>,
    /// Signed decimal WGS84 longitude (`+E` / `-W`).
    pub gps_longitude: Option<f64>,
    /// Altitude in meters relative to sea level.
    pub gps_altitude_m: Option<f32>,
}

impl PhotoExifMetadata {
    /// Returns `true` when valid WGS84 latitude and longitude coordinates were extracted.
    pub fn has_gps(&self) -> bool {
        self.gps_latitude.is_some() && self.gps_longitude.is_some()
    }
}

/// Parses EXIF/GPS/dimension metadata directly from an image file on disk.
/// Caps read to header/container metadata budget (`<= 8 MiB`) to protect memory on giant RAW files.
pub fn parse_exif_from_file(path: &Path) -> PhotoExifMetadata {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return PhotoExifMetadata::default();
    };
    let mut buf = Vec::new();
    let _ = (&mut file).take(8 * 1024 * 1024).read_to_end(&mut buf);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    parse_exif_bytes(&buf, ext.as_deref())
}

/// Parses EXIF, GPS coordinates, and image dimensions from raw image file bytes.
pub fn parse_exif_bytes(bytes: &[u8], ext_hint: Option<&str>) -> PhotoExifMetadata {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        return parse_jpeg(bytes);
    }
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return parse_png(bytes);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return parse_webp(bytes);
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return parse_isobmff_heic(bytes);
    }
    if let Some(ext) = ext_hint {
        match ext {
            "heic" | "heif" | "hif" | "avif" => return parse_isobmff_heic(bytes),
            "jpg" | "jpeg" => return parse_jpeg(bytes),
            "png" => return parse_png(bytes),
            "webp" => return parse_webp(bytes),
            _ => {}
        }
    }
    if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        let mut meta = PhotoExifMetadata::default();
        parse_tiff_exif(bytes, &mut meta);
        return meta;
    }
    PhotoExifMetadata::default()
}

fn parse_jpeg(bytes: &[u8]) -> PhotoExifMetadata {
    let mut meta = PhotoExifMetadata::default();
    let mut pos = 2usize;
    while pos + 3 < bytes.len() {
        if bytes[pos] != 0xFF {
            pos += 1;
            continue;
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let marker = bytes[pos];
        pos += 1;
        if marker == 0xD9 || marker == 0xDA || marker == 0x00 {
            break;
        }
        if (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
            continue;
        }
        if pos + 2 > bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > bytes.len() {
            break;
        }
        let payload = &bytes[pos + 2..pos + seg_len];

        if marker == 0xE1 && payload.starts_with(b"Exif\0\0") {
            parse_tiff_exif(&payload[6..], &mut meta);
        } else if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB) && payload.len() >= 5 {
            let h = u32::from(u16::from_be_bytes([payload[1], payload[2]]));
            let w = u32::from(u16::from_be_bytes([payload[3], payload[4]]));
            if w > 0 && h > 0 {
                meta.width = Some(w);
                meta.height = Some(h);
            }
        }
        pos += seg_len;
    }
    meta
}

fn parse_png(bytes: &[u8]) -> PhotoExifMetadata {
    let mut meta = PhotoExifMetadata::default();
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
            as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let Some(data_end) = data_start.checked_add(len) else {
            break;
        };
        if data_end + 4 > bytes.len() {
            break;
        }
        let data = &bytes[data_start..data_end];
        if kind == b"IHDR" && data.len() >= 8 {
            let w = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            let h = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
            if w > 0 && h > 0 {
                meta.width = Some(w);
                meta.height = Some(h);
            }
        } else if kind == b"eXIf" {
            let tiff = if data.starts_with(b"Exif\0\0") {
                &data[6..]
            } else {
                data
            };
            parse_tiff_exif(tiff, &mut meta);
        } else if kind == b"tEXt" && meta.date_taken.is_none() {
            if let Some(nul) = data.iter().position(|&b| b == 0) {
                let k = String::from_utf8_lossy(&data[..nul]);
                if k.eq_ignore_ascii_case("Creation Time") || k.eq_ignore_ascii_case("Date") {
                    let v = String::from_utf8_lossy(&data[nul + 1..]);
                    if let Some(iso) = normalize_exif_datetime(&v) {
                        meta.date_taken = Some(iso);
                    }
                }
            }
        } else if kind == b"IEND" {
            break;
        }
        pos = data_end + 4;
    }
    meta
}

fn parse_webp(bytes: &[u8]) -> PhotoExifMetadata {
    let mut meta = PhotoExifMetadata::default();
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let fourcc = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let data_start = pos + 8;
        let Some(data_end) = data_start.checked_add(size) else {
            break;
        };
        if data_end > bytes.len() {
            break;
        }
        let data = &bytes[data_start..data_end];
        if fourcc == b"VP8X" && data.len() >= 10 {
            let w =
                1 + (u32::from(data[4]) | (u32::from(data[5]) << 8) | (u32::from(data[6]) << 16));
            let h =
                1 + (u32::from(data[7]) | (u32::from(data[8]) << 8) | (u32::from(data[9]) << 16));
            meta.width = Some(w);
            meta.height = Some(h);
        } else if fourcc == b"EXIF" {
            let tiff = if data.starts_with(b"Exif\0\0") {
                &data[6..]
            } else {
                data
            };
            parse_tiff_exif(tiff, &mut meta);
        }
        pos = data_end + (size & 1);
    }
    meta
}

fn parse_isobmff_heic(bytes: &[u8]) -> PhotoExifMetadata {
    let mut meta = PhotoExifMetadata::default();

    // Scan ISO-BMFF `ispe` (Image Spatial Extents) property boxes for pixel width/height
    if let Some(idx) = find_subslice(bytes, b"ispe") {
        // `ispe` box: [version(1)+flags(3)] [width u32 BE] [height u32 BE]
        if idx >= 4 && idx + 16 <= bytes.len() {
            let w = u32::from_be_bytes([
                bytes[idx + 8],
                bytes[idx + 9],
                bytes[idx + 10],
                bytes[idx + 11],
            ]);
            let h = u32::from_be_bytes([
                bytes[idx + 12],
                bytes[idx + 13],
                bytes[idx + 14],
                bytes[idx + 15],
            ]);
            if w > 0 && h > 0 && w <= 65536 && h <= 65536 {
                meta.width = Some(w);
                meta.height = Some(h);
            }
        }
    }

    // Locate embedded Exif header payload inside HEIC/HEIF/AVIF `mdat`/`iloc` region
    if let Some(idx) = find_subslice(bytes, b"Exif\0\0") {
        let candidate = &bytes[idx + 6..];
        if candidate.starts_with(b"II*\0") || candidate.starts_with(b"MM\0*") {
            parse_tiff_exif(candidate, &mut meta);
            return meta;
        }
    }
    for sig in [b"MM\0*".as_slice(), b"II*\0".as_slice()] {
        if let Some(idx) = find_subslice(bytes, sig) {
            parse_tiff_exif(&bytes[idx..], &mut meta);
            if meta.date_taken.is_some()
                || meta.camera_make.is_some()
                || meta.has_gps()
                || meta.iso.is_some()
            {
                break;
            }
        }
    }
    meta
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[derive(Clone, Copy)]
enum Endian {
    Little,
    Big,
}

fn read_u16(data: &[u8], off: usize, endian: Endian) -> Option<u16> {
    let slice = data.get(off..off + 2)?;
    Some(match endian {
        Endian::Little => u16::from_le_bytes([slice[0], slice[1]]),
        Endian::Big => u16::from_be_bytes([slice[0], slice[1]]),
    })
}

fn read_u32(data: &[u8], off: usize, endian: Endian) -> Option<u32> {
    let slice = data.get(off..off + 4)?;
    Some(match endian {
        Endian::Little => u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]),
        Endian::Big => u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]),
    })
}

fn read_rational(data: &[u8], off: usize, endian: Endian) -> Option<f64> {
    let num = read_u32(data, off, endian)? as f64;
    let den = read_u32(data, off + 4, endian)? as f64;
    if den == 0.0 {
        None
    } else {
        Some(num / den)
    }
}

fn read_ascii_tag(
    data: &[u8],
    count: usize,
    value_field_off: usize,
    endian: Endian,
) -> Option<String> {
    if count == 0 {
        return None;
    }
    let raw = if count <= 4 {
        data.get(value_field_off..value_field_off + count)?
    } else {
        let ptr = read_u32(data, value_field_off, endian)? as usize;
        data.get(ptr..ptr.saturating_add(count))?
    };
    let s = String::from_utf8_lossy(raw)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn read_short_tag(
    data: &[u8],
    count: usize,
    value_field_off: usize,
    endian: Endian,
) -> Option<u16> {
    if count == 0 {
        return None;
    }
    if count <= 2 {
        read_u16(data, value_field_off, endian)
    } else {
        let ptr = read_u32(data, value_field_off, endian)? as usize;
        read_u16(data, ptr, endian)
    }
}

fn read_long_or_short_tag(
    data: &[u8],
    ty: u16,
    count: usize,
    value_field_off: usize,
    endian: Endian,
) -> Option<u32> {
    match ty {
        3 => read_short_tag(data, count, value_field_off, endian).map(u32::from),
        4 if count == 1 => read_u32(data, value_field_off, endian),
        _ => None,
    }
}

fn normalize_exif_datetime(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.len() >= 19 && t.as_bytes().get(4) == Some(&b':') && t.as_bytes().get(7) == Some(&b':') {
        let date_part = t[..10].replace(':', "-");
        let time_part = &t[11..19];
        return Some(format!("{date_part}T{time_part}Z"));
    }
    if t.len() >= 10 && t.as_bytes().get(4) == Some(&b'-') {
        if t.len() >= 19 {
            return Some(t.to_string());
        }
        return Some(format!("{}T00:00:00Z", &t[..10]));
    }
    None
}

fn parse_tiff_exif(tiff: &[u8], meta: &mut PhotoExifMetadata) {
    if tiff.len() < 8 {
        return;
    }
    let endian = match &tiff[0..2] {
        b"II" => Endian::Little,
        b"MM" => Endian::Big,
        _ => return,
    };
    if read_u16(tiff, 2, endian) != Some(42) {
        return;
    }
    let Some(ifd0_off) = read_u32(tiff, 4, endian).map(|v| v as usize) else {
        return;
    };

    let mut exif_ifd_off: Option<usize> = None;
    let mut gps_ifd_off: Option<usize> = None;
    let mut fallback_datetime: Option<String> = None;

    if let Some(count) = read_u16(tiff, ifd0_off, endian) {
        for idx in 0..usize::from(count).min(256) {
            let eoff = ifd0_off + 2 + idx * 12;
            if eoff + 12 > tiff.len() {
                break;
            }
            let Some(tag) = read_u16(tiff, eoff, endian) else {
                break;
            };
            let Some(ty) = read_u16(tiff, eoff + 2, endian) else {
                break;
            };
            let Some(cnt) = read_u32(tiff, eoff + 4, endian).map(|v| v as usize) else {
                break;
            };
            let val_off = eoff + 8;

            match tag {
                0x0100 if meta.width.is_none() => {
                    meta.width = read_long_or_short_tag(tiff, ty, cnt, val_off, endian);
                }
                0x0101 if meta.height.is_none() => {
                    meta.height = read_long_or_short_tag(tiff, ty, cnt, val_off, endian);
                }
                0x010F if ty == 2 => {
                    meta.camera_make = read_ascii_tag(tiff, cnt, val_off, endian);
                }
                0x0110 if ty == 2 => {
                    meta.camera_model = read_ascii_tag(tiff, cnt, val_off, endian);
                }
                0x0112 if ty == 3 => {
                    meta.orientation = read_short_tag(tiff, cnt, val_off, endian);
                }
                0x0132 if ty == 2 => {
                    fallback_datetime = read_ascii_tag(tiff, cnt, val_off, endian)
                        .and_then(|s| normalize_exif_datetime(&s));
                }
                0x8769 => {
                    exif_ifd_off = read_u32(tiff, val_off, endian).map(|v| v as usize);
                }
                0x8825 => {
                    gps_ifd_off = read_u32(tiff, val_off, endian).map(|v| v as usize);
                }
                _ => {}
            }
        }
    }

    if let Some(ex_off) = exif_ifd_off {
        if let Some(count) = read_u16(tiff, ex_off, endian) {
            for idx in 0..usize::from(count).min(256) {
                let eoff = ex_off + 2 + idx * 12;
                if eoff + 12 > tiff.len() {
                    break;
                }
                let Some(tag) = read_u16(tiff, eoff, endian) else {
                    break;
                };
                let Some(ty) = read_u16(tiff, eoff + 2, endian) else {
                    break;
                };
                let Some(cnt) = read_u32(tiff, eoff + 4, endian).map(|v| v as usize) else {
                    break;
                };
                let val_off = eoff + 8;

                match tag {
                    0x829A if ty == 5 => {
                        if let Some(ptr) = read_u32(tiff, val_off, endian).map(|v| v as usize) {
                            meta.exposure_time_sec = read_rational(tiff, ptr, endian);
                        }
                    }
                    0x829D if ty == 5 => {
                        if let Some(ptr) = read_u32(tiff, val_off, endian).map(|v| v as usize) {
                            meta.f_number = read_rational(tiff, ptr, endian).map(|v| v as f32);
                        }
                    }
                    0x8827 => {
                        meta.iso = read_long_or_short_tag(tiff, ty, cnt, val_off, endian);
                    }
                    0x9003 if ty == 2 => {
                        if let Some(iso) = read_ascii_tag(tiff, cnt, val_off, endian)
                            .and_then(|s| normalize_exif_datetime(&s))
                        {
                            meta.date_taken = Some(iso);
                        }
                    }
                    0x9004 if ty == 2 && meta.date_taken.is_none() => {
                        if let Some(iso) = read_ascii_tag(tiff, cnt, val_off, endian)
                            .and_then(|s| normalize_exif_datetime(&s))
                        {
                            meta.date_taken = Some(iso);
                        }
                    }
                    0x920A if ty == 5 => {
                        if let Some(ptr) = read_u32(tiff, val_off, endian).map(|v| v as usize) {
                            meta.focal_length_mm =
                                read_rational(tiff, ptr, endian).map(|v| v as f32);
                        }
                    }
                    0xA002 if meta.width.is_none() => {
                        meta.width = read_long_or_short_tag(tiff, ty, cnt, val_off, endian);
                    }
                    0xA003 if meta.height.is_none() => {
                        meta.height = read_long_or_short_tag(tiff, ty, cnt, val_off, endian);
                    }
                    0xA434 if ty == 2 => {
                        meta.lens_model = read_ascii_tag(tiff, cnt, val_off, endian);
                    }
                    _ => {}
                }
            }
        }
    }

    if meta.date_taken.is_none() {
        meta.date_taken = fallback_datetime;
    }

    if let Some(g_off) = gps_ifd_off {
        let mut lat_ref: Option<String> = None;
        let mut lon_ref: Option<String> = None;
        let mut lat_dms: Option<f64> = None;
        let mut lon_dms: Option<f64> = None;
        let mut alt_ref: u8 = 0;
        let mut alt_val: Option<f32> = None;

        if let Some(count) = read_u16(tiff, g_off, endian) {
            for idx in 0..usize::from(count).min(64) {
                let eoff = g_off + 2 + idx * 12;
                if eoff + 12 > tiff.len() {
                    break;
                }
                let Some(tag) = read_u16(tiff, eoff, endian) else {
                    break;
                };
                let Some(ty) = read_u16(tiff, eoff + 2, endian) else {
                    break;
                };
                let Some(cnt) = read_u32(tiff, eoff + 4, endian).map(|v| v as usize) else {
                    break;
                };
                let val_off = eoff + 8;

                match tag {
                    0x0001 if ty == 2 => lat_ref = read_ascii_tag(tiff, cnt, val_off, endian),
                    0x0002 if ty == 5 && cnt >= 3 => {
                        if let Some(ptr) = read_u32(tiff, val_off, endian).map(|v| v as usize) {
                            if let (Some(d), Some(m), Some(s)) = (
                                read_rational(tiff, ptr, endian),
                                read_rational(tiff, ptr + 8, endian),
                                read_rational(tiff, ptr + 16, endian),
                            ) {
                                lat_dms = Some(d + m / 60.0 + s / 3600.0);
                            }
                        }
                    }
                    0x0003 if ty == 2 => lon_ref = read_ascii_tag(tiff, cnt, val_off, endian),
                    0x0004 if ty == 5 && cnt >= 3 => {
                        if let Some(ptr) = read_u32(tiff, val_off, endian).map(|v| v as usize) {
                            if let (Some(d), Some(m), Some(s)) = (
                                read_rational(tiff, ptr, endian),
                                read_rational(tiff, ptr + 8, endian),
                                read_rational(tiff, ptr + 16, endian),
                            ) {
                                lon_dms = Some(d + m / 60.0 + s / 3600.0);
                            }
                        }
                    }
                    0x0005 => {
                        alt_ref = *tiff.get(val_off).unwrap_or(&0);
                    }
                    0x0006 if ty == 5 => {
                        if let Some(ptr) = read_u32(tiff, val_off, endian).map(|v| v as usize) {
                            alt_val = read_rational(tiff, ptr, endian).map(|v| v as f32);
                        }
                    }
                    _ => {}
                }
            }
        }

        if let Some(lat) = lat_dms {
            let signed = if lat_ref.as_deref() == Some("S") {
                -lat
            } else {
                lat
            };
            if (-90.0..=90.0).contains(&signed) {
                meta.gps_latitude = Some(signed);
            }
        }
        if let Some(lon) = lon_dms {
            let signed = if lon_ref.as_deref() == Some("W") {
                -lon
            } else {
                lon
            };
            if (-180.0..=180.0).contains(&signed) {
                meta.gps_longitude = Some(signed);
            }
        }
        if let Some(alt) = alt_val {
            meta.gps_altitude_m = Some(if alt_ref == 1 { -alt } else { alt });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_tiff_with_gps() -> Vec<u8> {
        let mut buf = Vec::new();
        // Little-endian TIFF header + IFD0 at offset 8
        buf.extend_from_slice(b"II");
        buf.extend_from_slice(&42u16.to_le_bytes());
        buf.extend_from_slice(&8u32.to_le_bytes());

        // Compute layout cleanly
        // IFD0: 5 entries @ offset 8 -> size 2 + 60 + 4 = 66 (ends @ 74)
        let ifd0_off = 8usize;
        let exif_ifd_off = 74usize; // 6 entries -> size 2 + 72 + 4 = 78 (ends @ 152)
        let gps_ifd_off = 152usize; // 4 entries -> size 2 + 48 + 4 = 54 (ends @ 206)
        let mut data_off = 206usize;
        let mut extra_data = Vec::new();

        let mut alloc = |bytes: &[u8]| -> u32 {
            let off = data_off;
            extra_data.extend_from_slice(bytes);
            data_off += bytes.len();
            off as u32
        };

        let make_off = alloc(b"Sony\0");
        let model_off = alloc(b"ILCE-7M4\0");
        let dt_off = alloc(b"2025:06:15 18:30:45\0");
        let lens_off = alloc(b"FE 35mm F1.4 GM\0");

        let mut rat_pair = |num: u32, den: u32| -> u32 {
            let mut tmp = [0u8; 8];
            tmp[..4].copy_from_slice(&num.to_le_bytes());
            tmp[4..].copy_from_slice(&den.to_le_bytes());
            alloc(&tmp)
        };
        let exp_off = rat_pair(1, 250);
        let fnum_off = rat_pair(14, 10);
        let focal_off = rat_pair(35, 1);

        // GPS Latitude 35 deg 40 min 34.32 sec North -> Tokyo
        let mut lat_bytes = Vec::new();
        for (n, d) in [(35u32, 1u32), (40, 1), (3432, 100)] {
            lat_bytes.extend_from_slice(&n.to_le_bytes());
            lat_bytes.extend_from_slice(&d.to_le_bytes());
        }
        let lat_off = alloc(&lat_bytes);

        // GPS Longitude 139 deg 39 min 1.08 sec East
        let mut lon_bytes = Vec::new();
        for (n, d) in [(139u32, 1u32), (39, 1), (108, 100)] {
            lon_bytes.extend_from_slice(&n.to_le_bytes());
            lon_bytes.extend_from_slice(&d.to_le_bytes());
        }
        let lon_off = alloc(&lon_bytes);

        let push_entry = |dst: &mut Vec<u8>, tag: u16, ty: u16, cnt: u32, val: u32| {
            dst.extend_from_slice(&tag.to_le_bytes());
            dst.extend_from_slice(&ty.to_le_bytes());
            dst.extend_from_slice(&cnt.to_le_bytes());
            dst.extend_from_slice(&val.to_le_bytes());
        };

        // Write IFD0
        debug_assert_eq!(buf.len(), ifd0_off);
        buf.extend_from_slice(&5u16.to_le_bytes());
        push_entry(&mut buf, 0x010F, 2, 5, make_off);
        push_entry(&mut buf, 0x0110, 2, 9, model_off);
        push_entry(&mut buf, 0x0112, 3, 1, 6);
        push_entry(&mut buf, 0x8769, 4, 1, exif_ifd_off as u32);
        push_entry(&mut buf, 0x8825, 4, 1, gps_ifd_off as u32);
        buf.extend_from_slice(&0u32.to_le_bytes());

        // Write ExifIFD
        debug_assert_eq!(buf.len(), exif_ifd_off);
        buf.extend_from_slice(&6u16.to_le_bytes());
        push_entry(&mut buf, 0x829A, 5, 1, exp_off);
        push_entry(&mut buf, 0x829D, 5, 1, fnum_off);
        push_entry(&mut buf, 0x8827, 3, 1, 400);
        push_entry(&mut buf, 0x9003, 2, 20, dt_off);
        push_entry(&mut buf, 0x920A, 5, 1, focal_off);
        push_entry(&mut buf, 0xA434, 2, 16, lens_off);
        buf.extend_from_slice(&0u32.to_le_bytes());

        // Write GPSIFD
        debug_assert_eq!(buf.len(), gps_ifd_off);
        buf.extend_from_slice(&4u16.to_le_bytes());
        push_entry(&mut buf, 0x0001, 2, 2, u32::from_le_bytes([b'N', 0, 0, 0]));
        push_entry(&mut buf, 0x0002, 5, 3, lat_off);
        push_entry(&mut buf, 0x0003, 2, 2, u32::from_le_bytes([b'E', 0, 0, 0]));
        push_entry(&mut buf, 0x0004, 5, 3, lon_off);
        buf.extend_from_slice(&0u32.to_le_bytes());

        buf.extend_from_slice(&extra_data);
        buf
    }

    #[test]
    fn test_parse_jpeg_png_and_heic_exif_with_gps() {
        let tiff = build_synthetic_tiff_with_gps();

        // 1. JPEG with APP1 Exif + SOF0 dimensions (4032 x 3024)
        let mut jpeg = vec![0xFF, 0xD8];
        let app1_len = (2 + 6 + tiff.len()) as u16;
        jpeg.extend_from_slice(&[0xFF, 0xE1]);
        jpeg.extend_from_slice(&app1_len.to_be_bytes());
        jpeg.extend_from_slice(b"Exif\0\0");
        jpeg.extend_from_slice(&tiff);
        // SOF0 marker: length=11, precision=8, height=3024, width=4032, components=1
        jpeg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08]);
        jpeg.extend_from_slice(&3024u16.to_be_bytes());
        jpeg.extend_from_slice(&4032u16.to_be_bytes());
        jpeg.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);

        let m_jpg = parse_exif_bytes(&jpeg, Some("jpg"));
        assert_eq!(m_jpg.width, Some(4032));
        assert_eq!(m_jpg.height, Some(3024));
        assert_eq!(m_jpg.orientation, Some(6));
        assert_eq!(m_jpg.camera_make.as_deref(), Some("Sony"));
        assert_eq!(m_jpg.camera_model.as_deref(), Some("ILCE-7M4"));
        assert_eq!(m_jpg.lens_model.as_deref(), Some("FE 35mm F1.4 GM"));
        assert_eq!(m_jpg.iso, Some(400));
        assert_eq!(m_jpg.date_taken.as_deref(), Some("2025-06-15T18:30:45Z"));
        assert!((m_jpg.f_number.unwrap() - 1.4).abs() < 0.01);
        assert!((m_jpg.focal_length_mm.unwrap() - 35.0).abs() < 0.01);
        assert!(m_jpg.has_gps());
        assert!((m_jpg.gps_latitude.unwrap() - 35.6762).abs() < 0.001);
        assert!((m_jpg.gps_longitude.unwrap() - 139.6503).abs() < 0.001);

        // 2. PNG with IHDR (2560 x 1440) + eXIf chunk
        let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&2560u32.to_be_bytes());
        ihdr.extend_from_slice(&1440u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        png.extend_from_slice(&(ihdr.len() as u32).to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&ihdr);
        png.extend_from_slice(&[0u8; 4]);

        png.extend_from_slice(&(tiff.len() as u32).to_be_bytes());
        png.extend_from_slice(b"eXIf");
        png.extend_from_slice(&tiff);
        png.extend_from_slice(&[0u8; 4]);

        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&[0u8; 4]);

        let m_png = parse_exif_bytes(&png, Some("png"));
        assert_eq!(m_png.width, Some(2560));
        assert_eq!(m_png.height, Some(1440));
        assert_eq!(m_png.camera_model.as_deref(), Some("ILCE-7M4"));
        assert!(m_png.has_gps());

        // 3. HEIC ISO-BMFF container with ftyp heic, ispe (6000x4000), and Exif box payload
        let mut heic = Vec::new();
        heic.extend_from_slice(&24u32.to_be_bytes());
        heic.extend_from_slice(b"ftypheic\0\0\0\0heicmif1");
        heic.extend_from_slice(&20u32.to_be_bytes());
        heic.extend_from_slice(b"ispe\0\0\0\0");
        heic.extend_from_slice(&6000u32.to_be_bytes());
        heic.extend_from_slice(&4000u32.to_be_bytes());
        heic.extend_from_slice(b"Exif\0\0");
        heic.extend_from_slice(&tiff);

        let m_heic = parse_exif_bytes(&heic, Some("heic"));
        assert_eq!(m_heic.width, Some(6000));
        assert_eq!(m_heic.height, Some(4000));
        assert_eq!(m_heic.camera_make.as_deref(), Some("Sony"));
        assert!(m_heic.has_gps());
    }
}
