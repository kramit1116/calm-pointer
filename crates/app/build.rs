//! Makes the program's resources: the manifest (present-day controls, no administrator, sharp at every scaling) and
//! the icon, drawn here: a tangled line that becomes a straight one.

use std::{env, fs, path::PathBuf, process::Command};

const PAPER: [f64; 3] = [246.0, 242.0, 234.0];
const INDIGO: [f64; 3] = [43.0, 63.0, 140.0];

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default());
    let manifest = fs::read(here.join("app.manifest")).expect("app.manifest");

    // A .res file: a list of resources, each with a small header. It begins with an empty one.
    let mut res = vec![];
    resource(&mut res, 0, 0, &[]);
    let sizes = [16u32, 20, 24, 32, 48, 64];
    let mut group = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    for (i, size) in sizes.into_iter().enumerate() {
        let image = icon(size);
        let id = i as u16 + 1;
        group.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((image.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
        resource(&mut res, 3, id, &image); // RT_ICON
    }
    resource(&mut res, 14, 1, &group); // RT_GROUP_ICON
    resource(&mut res, 24, 1, &manifest); // RT_MANIFEST
    let file = out.join("app.res");
    fs::write(&file, res).expect("writing app.res");

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // The linker takes a .res as it is. It must not add a manifest of its own beside ours.
        println!("cargo:rustc-link-arg-bins={}", file.display());
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    } else {
        let object = out.join("app.res.o");
        let made = Command::new("x86_64-w64-mingw32-windres")
            .args(["-J", "res", "-O", "coff"])
            .arg(&file)
            .arg(&object)
            .status();
        if made.is_ok_and(|s| s.success()) {
            println!("cargo:rustc-link-arg-bins={}", object.display());
        } else {
            println!("cargo:warning=windres not found: no icon, and old-fashioned controls");
        }
    }
}

fn resource(res: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes()); // the length of this header
    for number in [kind, name] {
        res.extend(0xFFFFu16.to_le_bytes());
        res.extend(number.to_le_bytes());
    }
    res.extend([0; 4]); // data version
    res.extend(if kind == 0 { 0u16 } else { 0x1030 }.to_le_bytes()); // may be moved and thrown out of memory
    res.extend(if kind == 0 { 0u16 } else { 0x0409 }.to_le_bytes()); // language
    res.extend([0; 8]); // version and characteristics
    res.extend(data);
    res.resize(res.len().div_ceil(4) * 4, 0);
}

/// The line on an indigo tile, `size` pixels square, as the bitmap an icon holds.
fn icon(size: u32) -> Vec<u8> {
    let line: Vec<[f64; 2]> = (0..=200)
        .map(|i| {
            let t = f64::from(i) / 200.0;
            let tangle = (1.0 - t / 0.65).max(0.0);
            // At small sizes fewer, bigger waves, or they run together.
            let waves = if size < 32 { 1.5 } else { 2.0 };
            let y = 0.5 + 0.27 * tangle.sqrt() * (t / 0.65 * waves * std::f64::consts::TAU).sin();
            [0.13 + 0.74 * t, y]
        })
        .collect();
    let width = if size < 32 { 0.095 } else { 0.062 };
    let px = f64::from(size);

    let mut data = vec![];
    data.extend(40u32.to_le_bytes());
    data.extend(size.to_le_bytes());
    data.extend((size * 2).to_le_bytes()); // the picture and its mask
    data.extend(1u16.to_le_bytes());
    data.extend(32u16.to_le_bytes());
    data.extend([0; 24]);
    for row in (0..size).rev() {
        for column in 0..size {
            let (mut tile, mut ink) = (0.0, 0.0);
            for s in 0..16 {
                let x = (f64::from(column) + (f64::from(s % 4) + 0.5) / 4.0) / px;
                let y = (f64::from(row) + (f64::from(s / 4) + 0.5) / 4.0) / px;
                // A square with rounded corners.
                let corner = 0.2;
                let (dx, dy) = ((x - 0.5).abs() - (0.5 - corner), (y - 0.5).abs() - (0.5 - corner));
                if dx.max(0.0).hypot(dy.max(0.0)) <= corner {
                    tile += 1.0 / 16.0;
                    let near = line.windows(2).any(|w| distance([x, y], w[0], w[1]) <= width / 2.0);
                    // The dot at the end: the pointer, come to rest.
                    if near || (x - 0.85).hypot(y - 0.5) <= width * 0.95 {
                        ink += 1.0 / 16.0;
                    }
                }
            }
            let part = if tile > 0.0 { ink / tile } else { 0.0 };
            for c in [2, 1, 0] {
                data.push((INDIGO[c] + (PAPER[c] - INDIGO[c]) * part) as u8);
            }
            data.push((tile * 255.0) as u8);
        }
    }
    // The mask: all zero, since the picture has its own transparency.
    data.resize(data.len() + (size.div_ceil(32) * 4 * size) as usize, 0);
    data
}

fn distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12)).clamp(0.0, 1.0);
    (ap[0] - ab[0] * t).hypot(ap[1] - ab[1] * t)
}
