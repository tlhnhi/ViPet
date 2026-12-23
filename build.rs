//! Builds one character into the program: the folder in `characters` that the
//! VIPET_CHARACTER environment variable names, or the masked lovebird.
//! Also embeds its icon (made from its first idle frame if it has no icon.ico), the version details, and the manifest, which gives the
//! settings window the current Windows look.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

const DEFAULT_CHARACTER: &str = "masked-lovebird";

fn files_in(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap_or_else(|e| panic!("cannot read {}: {e}", folder.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() { files_in(&path, found) } else { found.push(path) }
    }
}

/// Makes an icon from a PNG: what is drawn in it, without the empty space around, in a square.
fn icon_from(picture: &Path) -> Vec<u8> {
    let fail = |e: &dyn std::fmt::Display| -> ! { panic!("cannot make an icon from {}: {e}", picture.display()) };
    let data = fs::read(picture).unwrap_or_else(|e| fail(&e));
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().unwrap_or_else(|e| fail(&e));
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or_else(|| fail(&"it is too large"))];
    let info = reader.next_frame(&mut pixels).unwrap_or_else(|e| fail(&e));
    let (width, height) = (info.width as usize, info.height as usize);
    let samples = info.color_type.samples(); // 4, or 2 for a gray picture.
    let pixel = |x: usize, y: usize| &pixels[(y * width + x) * samples..][..samples];

    let drawn = |x: usize, y: usize| pixel(x, y)[samples - 1] > 0;
    let columns: Vec<_> = (0..width).filter(|&x| (0..height).any(|y| drawn(x, y))).collect();
    let rows: Vec<_> = (0..height).filter(|&y| (0..width).any(|x| drawn(x, y))).collect();
    let (Some(left), Some(top)) = (columns.first(), rows.first()) else { fail(&"it is empty") };
    let (w, h) = (columns[columns.len() - 1] - left + 1, rows[rows.len() - 1] - top + 1);
    let side = w.max(h);
    let (margin_x, margin_y) = ((side - w) / 2, (side - h) / 2);

    // Only sizes that need no enlarging; Windows does that better.
    let pictures: Vec<(usize, Vec<u8>)> = [16, 24, 32, 48, 64, 128, 256]
        .into_iter()
        .filter(|&size| size <= side.max(16))
        .map(|size| {
            let span = |i: usize| i * side / size..((i + 1) * side / size).max(i * side / size + 1);
            let mut rgba = Vec::with_capacity(size * size * 4);
            for y in 0..size {
                for x in 0..size {
                    // The average color of the covered pixels, weighted by their alpha.
                    let (mut sum, mut alpha, mut count) = ([0u64; 3], 0u64, 0u64);
                    for sy in span(y) {
                        for sx in span(x) {
                            count += 1;
                            if !(margin_x..margin_x + w).contains(&sx) || !(margin_y..margin_y + h).contains(&sy) {
                                continue;
                            }
                            let p = pixel(left + sx - margin_x, top + sy - margin_y);
                            let a = u64::from(p[samples - 1]);
                            for (i, s) in sum.iter_mut().enumerate() {
                                *s += u64::from(p[i.min(samples - 2)]) * a;
                            }
                            alpha += a;
                        }
                    }
                    rgba.extend(sum.map(|s| (s / alpha.max(1)) as u8));
                    rgba.push((alpha / count) as u8);
                }
            }
            let mut file = Vec::new();
            let mut encoder = png::Encoder::new(&mut file, size as u32, size as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.write_header().and_then(|mut w| w.write_image_data(&rgba)).unwrap_or_else(|e| fail(&e));
            (size, file)
        })
        .collect();

    let mut ico: Vec<u8> = [0, 1, pictures.len() as u16].into_iter().flat_map(u16::to_le_bytes).collect();
    let mut offset = 6 + 16 * pictures.len();
    for (size, file) in &pictures {
        let side = *size as u8; // 256 is stored as 0, as the format asks.
        ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend((file.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        offset += file.len();
    }
    ico.extend(pictures.into_iter().flat_map(|(_, file)| file));
    ico
}

fn main() {
    let project = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by Cargo"));
    let name = env::var("VIPET_CHARACTER").unwrap_or_else(|_| DEFAULT_CHARACTER.into());
    let character = project.join("characters").join(&name);
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by Cargo"));
    let mut icon = character.join("icon.ico");
    println!("cargo:rerun-if-env-changed=VIPET_CHARACTER");
    println!("cargo:rerun-if-changed={}", character.display());
    println!("cargo:rerun-if-changed=vipet.manifest");

    let mut files = Vec::new();
    files_in(&character, &mut files);
    files.retain(|file| *file != icon);
    files.sort();
    let mut code = String::from("&[\n");
    for file in files {
        let inside = file.strip_prefix(&character).unwrap().to_str().expect("a plain file name").replace('\\', "/");
        writeln!(code, "({inside:?}, include_bytes!({file:?})),").unwrap();
    }
    code.push(']');
    fs::write(out.join("built_in.rs"), code).unwrap();
    if !icon.is_file() {
        icon = out.join("icon.ico");
        fs::write(&icon, icon_from(&character.join("idle/00.png"))).unwrap();
    }

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", project.join("vipet.manifest").display());
        winresource::WindowsResource::new()
            .set_icon(icon.to_str().expect("a plain path"))
            .set("ProductName", "ViPet")
            .set("FileDescription", "ViPet")
            .set("LegalCopyright", "ViPet contributors, MIT License")
            .compile()
            .expect("cannot embed the icon; is the Windows SDK installed?");
    }
}
