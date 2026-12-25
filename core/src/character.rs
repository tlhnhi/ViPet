//! Loads a character: `character.toml` plus one folder of PNGs per animation.
//! One character is built into the program; others can be in folders beside it.

use crate::sound::Sound;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::{borrow::Cow, collections::HashMap, fs, io};

pub type Result<T> = std::result::Result<T, String>;

/// Path and content of every file of the built-in character; made by build.rs.
static BUILT_IN: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/built_in.rs"));
/// What stands for the built-in character where others have their folder name.
pub const BUILT_IN_ID: &str = "";

/// The sounds that the pet can make.
const SOUNDS: [&str; 6] = ["sing", "happy", "surprised", "annoyed", "held", "chirp"];

/// Where the files of a character are.
pub enum Source {
    BuiltIn,
    Folder(PathBuf),
}

impl Source {
    /// `folder` holds the characters that the user added.
    pub fn new(folder: &Path, id: &str) -> Self {
        if id == BUILT_IN_ID { Self::BuiltIn } else { Self::Folder(folder.join(id)) }
    }

    pub fn exists(&self) -> bool {
        match self {
            Self::BuiltIn => true,
            Self::Folder(dir) => dir.join("character.toml").is_file(),
        }
    }

    /// For error messages.
    fn describe(&self, file: &str) -> String {
        match self {
            Self::BuiltIn => format!("built-in {file}"),
            Self::Folder(dir) => dir.join(file).display().to_string(),
        }
    }

    /// `None` when there is no such file. `file` uses forward slashes.
    fn read(&self, file: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match self {
            Self::BuiltIn => Ok(BUILT_IN.iter().find(|(name, _)| *name == file).map(|&(_, data)| data.into())),
            Self::Folder(dir) => match fs::read(dir.join(file)) {
                Ok(data) => Ok(Some(data.into())),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(format!("{}: {e}", self.describe(file))),
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    #[serde(rename = "name")]
    _name: String,
    // Credits are required, so that shared characters always state their terms.
    #[serde(rename = "author")]
    _author: String,
    #[serde(rename = "license")]
    _license: String,
    display_height: f32,
    baseline: f32,
    stride: f32,
    #[serde(default)]
    notes: Vec<String>,
    animations: HashMap<String, AnimationSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnimationSpec {
    fps: f32,
    sequence: Option<Vec<usize>>,
    /// Only for `carry`: where it holds the mouse pointer, in PNG pixels.
    grip: Option<(f32, f32)>,
}

/// Premultiplied BGRA pixels, the format Windows layered windows expect.
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

pub struct Animation {
    pub fps: f32,
    pub sequence: Vec<usize>,
    pub frames: Vec<Image>,
}

impl Animation {
    pub fn seconds(&self) -> f32 {
        self.sequence.len() as f32 / self.fps
    }

    /// The step of the (looping) sequence shown at `time`.
    pub fn step_at(&self, time: f32) -> usize {
        (time * self.fps) as usize % self.sequence.len()
    }
}

pub struct Character {
    pub width: i32,
    pub height: i32,
    /// Of the screen: 1.0 at 100% Windows scaling. For what does not change with the size of the bird.
    pub display_scale: f32,
    /// Of the bird: the display scale times the size that the user chose.
    pub scale: f32,
    /// Distance from the top of the frame to the feet, in screen pixels.
    pub baseline: i32,
    /// Walking speed in screen pixels per second.
    pub walk_speed: f32,
    /// What it writes on its notes; no notes when empty.
    pub notes: Vec<String>,
    pub feather: Option<Image>,
    /// Where `carry` holds the pointer when facing right, in screen pixels from the feet.
    pub grip: Option<(f32, f32)>,
    /// Variants of each sound.
    sounds: HashMap<String, Vec<Sound>>,
    animations: HashMap<String, Animation>,
}

impl Character {
    /// `display_scale` is 1.0 at 100% Windows scaling, 1.5 at 150%, and so on.
    /// `size` is in percent.
    pub fn load(source: &Source, display_scale: f32, size: u8) -> Result<Self> {
        let bird_scale = display_scale * size as f32 / 100.0;
        let file = source.describe("character.toml");
        let text = source.read("character.toml")?.ok_or_else(|| format!("{file} is missing"))?;
        let m: Manifest = toml::from_slice(&text).map_err(|e| format!("{file}: {e}"))?;
        let positive = |v: f32| v.is_finite() && v > 0.0;
        if !(positive(m.display_height) && positive(m.baseline) && positive(m.stride)) {
            return Err(format!("{}: display_height, baseline and stride must be above 0", file));
        }

        let height = (m.display_height * bird_scale).round().max(1.0) as usize;
        let mut source_size = None;
        let mut grip = None;
        let mut animations = HashMap::new();
        for (name, spec) in m.animations {
            let mut frames = Vec::new();
            loop {
                let png = format!("{name}/{:02}.png", frames.len());
                let Some((w, h, rgba)) = read_png(source, &png)? else {
                    break;
                };
                if *source_size.get_or_insert((w, h)) != (w, h) {
                    return Err(format!("{}: every frame must have the same size", source.describe(&png)));
                }
                let width = (w * height).div_ceil(h);
                frames.push(resize(&rgba, w, h, width, height));
            }
            let sequence = spec.sequence.unwrap_or_else(|| (0..frames.len()).collect());
            if !positive(spec.fps) || sequence.is_empty() || sequence.iter().any(|&i| i >= frames.len()) {
                return Err(format!(
                    "Animation \"{name}\" needs an fps above 0 and a PNG for every frame it uses ({} found in {})",
                    frames.len(),
                    source.describe(&name)
                ));
            }
            if name == "carry" && let Some((x, y)) = spec.grip {
                let (w, h) = source_size.expect("carry has frames");
                if !(0.0..=w as f32).contains(&x) || !(0.0..=h as f32).contains(&y) {
                    return Err(format!("{}: the grip of \"carry\" must be inside the picture", file));
                }
                let scale = height as f32 / h as f32;
                grip = Some(((x - w as f32 / 2.0) * scale, (y - m.baseline) * scale));
            }
            animations.insert(name, Animation { fps: spec.fps, sequence, frames });
        }

        let idle = animations.get("idle").ok_or_else(|| format!("{}: \"idle\" is required", file))?;
        let width = idle.frames[0].width as i32;
        let scale = height as f32 / source_size.expect("idle has frames").1 as f32;
        let walk_speed = animations.get("walk").map_or(0.0, |w| m.stride * scale / w.seconds());
        Ok(Self {
            width,
            height: height as i32,
            display_scale,
            scale: bird_scale,
            baseline: (m.baseline * scale).round() as i32,
            walk_speed,
            notes: m.notes,
            feather: read_prop(source, "feather", scale)?,
            grip,
            sounds: read_sounds(source)?,
            animations,
        })
    }

    /// Frees most of its memory. It cannot be shown after that.
    pub fn drop_pictures(&mut self) {
        self.animations.clear();
    }

    pub fn animations(&self) -> impl Iterator<Item = (&str, &Animation)> {
        self.animations.iter().map(|(name, animation)| (name.as_str(), animation))
    }

    pub fn has(&self, name: &str) -> bool {
        self.animations.contains_key(name)
    }

    /// One variant of a sound, chosen with a number from 0.0 to 1.0.
    pub fn sound(&self, name: &str, choice: f32) -> Option<&Sound> {
        choose(self.sounds.get(name)?, choice)
    }

    /// The text of a note, chosen in the same way.
    pub fn note(&self, choice: f32) -> Option<&str> {
        choose(&self.notes, choice).map(String::as_str)
    }

    /// Falls back to `idle` when a character has no such animation.
    pub fn animation(&self, name: &str) -> &Animation {
        self.animations.get(name).unwrap_or_else(|| &self.animations["idle"])
    }
}

fn choose<T>(from: &[T], choice: f32) -> Option<&T> {
    from.get((choice * from.len() as f32) as usize).or(from.last())
}

/// Id and display name of the built-in character, then of every character in `folder`, sorted by name.
pub fn list(folder: &Path) -> Vec<(String, String)> {
    #[derive(Deserialize)]
    struct Title {
        name: String,
    }
    let title = |id: String| {
        let text = Source::new(folder, &id).read("character.toml").ok()??;
        // A damaged character stays in the list, so that choosing it explains what is wrong.
        let name = toml::from_slice::<Title>(&text).map_or_else(|_| id.clone(), |t| t.name);
        Some((id, name))
    };
    let mut added: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| title(entry.file_name().into_string().ok()?))
        .collect();
    added.sort_by(|a, b| a.1.cmp(&b.1));
    title(BUILT_IN_ID.into()).into_iter().chain(added).collect()
}

/// A small picture that the pet can leave behind, at the same scale as its frames.
fn read_prop(source: &Source, name: &str, scale: f32) -> Result<Option<Image>> {
    let scaled = |v: usize| (v as f32 * scale).round().max(1.0) as usize;
    let picture = read_png(source, &format!("props/{name}.png"))?;
    Ok(picture.map(|(w, h, rgba)| resize(&rgba, w, h, scaled(w), scaled(h))))
}

/// Reads `sounds/<name>/00.wav`, `01.wav` and so on, for every sound the character has.
fn read_sounds(source: &Source) -> Result<HashMap<String, Vec<Sound>>> {
    let mut sounds = HashMap::new();
    for name in SOUNDS {
        let mut variants = Vec::new();
        loop {
            let file = format!("sounds/{name}/{:02}.wav", variants.len());
            let Some(data) = source.read(&file)? else {
                break;
            };
            variants.push(Sound::parse(data.into_owned()).map_err(|e| format!("{} {e}", source.describe(&file)))?);
        }
        if !variants.is_empty() {
            sounds.insert(name.to_string(), variants);
        }
    }
    Ok(sounds)
}

/// Width, height and RGBA pixels, or `None` when there is no such file.
fn read_png(source: &Source, file: &str) -> Result<Option<(usize, usize, Vec<u8>)>> {
    let fail = |e: String| format!("{}: {e}", source.describe(file));
    let Some(data) = source.read(file)? else {
        return Ok(None);
    };
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| fail(e.to_string()))?;
    let size = reader.output_buffer_size().ok_or_else(|| fail("image is too large".into()))?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| fail(e.to_string()))?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|&[grey, a]| [grey, grey, grey, a]).collect(),
        other => return Err(fail(format!("unsupported color type {other:?}"))),
    };
    Ok(Some((info.width as usize, info.height as usize, rgba)))
}

/// For each output pixel, the input pixels it covers and how much of each.
fn coverage(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let ratio = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let (start, end) = (i as f32 * ratio, (i + 1) as f32 * ratio);
            (start as usize..(end.ceil() as usize).min(from))
                .map(|j| (j, (end.min((j + 1) as f32) - start.max(j as f32)).max(0.0) / ratio))
                .collect()
        })
        .collect()
}

/// Area-averaging resize that also converts straight RGBA to premultiplied BGRA.
fn resize(rgba: &[u8], w: usize, h: usize, width: usize, height: usize) -> Image {
    let (columns, rows) = (coverage(w, width), coverage(h, height));
    let mut bgra = Vec::with_capacity(width * height * 4);
    for row in &rows {
        for column in &columns {
            let mut sum = [0.0f32; 4];
            for &(y, wy) in row {
                for &(x, wx) in column {
                    let p = &rgba[(y * w + x) * 4..][..4];
                    let alpha = p[3] as f32 * wx * wy;
                    for c in 0..3 {
                        sum[c] += p[c] as f32 * alpha / 255.0;
                    }
                    sum[3] += alpha;
                }
            }
            let a = sum[3].round().min(255.0);
            let channel = |v: f32| v.round().min(a) as u8;
            bgra.extend([channel(sum[2]), channel(sum[1]), channel(sum[0]), a as u8]);
        }
    }
    Image { width, height, bgra }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The birds of every release. Unlike other characters, they must have everything.
    const RELEASED: [&str; 3] = ["euwing-lovebird", "green-lovebird", "masked-lovebird"];

    fn project_characters() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters")
    }

    fn bundled(name: &str, scale: f32) -> Character {
        Character::load(&Source::new(&project_characters(), name), scale, 100).unwrap()
    }

    fn green_lovebird(scale: f32) -> Character {
        bundled("green-lovebird", scale)
    }

    #[test]
    fn released_characters_load_with_every_state() {
        for name in RELEASED.into_iter().chain([BUILT_IN_ID]) {
            let c = bundled(name, 1.0);
            assert_eq!((c.width, c.height, c.baseline), (128, 128, 120), "{name}");
            for state in ["idle", "walk", "chase", "hop", "sleep", "fly", "carry", "fall", "held", "happy", "surprised", "annoyed", "look_up", "preen", "sing", "play"] {
                assert!(c.has(state), "{name} is missing {state}");
            }
            assert!(c.walk_speed > 0.0, "{name}");
            // The beak is solid at the grip in every frame, so the pointer never floats beside it.
            let (x, y) = c.grip.unwrap();
            let (x, y) = ((x + 64.0) as usize, (y + 120.0) as usize);
            for (i, frame) in c.animation("carry").frames.iter().enumerate() {
                assert!(frame.bgra[(y * frame.width + x) * 4 + 3] > 200, "{name} carry frame {i}");
            }
            assert!(c.feather.is_some() && c.notes.len() > 5, "{name}");
            for sound in SOUNDS {
                assert!(c.sounds.contains_key(sound), "{name} has no {sound} sound");
            }
        }
    }

    #[test]
    fn every_character_in_the_project_loads() {
        for (id, _) in list(&project_characters()) {
            if let Err(problem) = Character::load(&Source::new(&project_characters(), &id), 1.0, 100) {
                panic!("{problem}");
            }
        }
    }

    #[test]
    fn display_scaling_changes_size_and_speed_together() {
        let (small, large) = (green_lovebird(1.0), green_lovebird(1.5));
        assert_eq!(large.height, 192);
        assert!((large.walk_speed / small.walk_speed - 1.5).abs() < 0.01);
    }

    #[test]
    fn a_smaller_bird_is_smaller_in_everything_at_every_display_scaling() {
        for display_scale in [1.0, 1.25] {
            let load = |size| Character::load(&Source::new(&project_characters(), "masked-lovebird"), display_scale, size).unwrap();
            let full = load(100);
            for size in [50, 65] {
                let (small, part) = (load(size), size as f32 / 100.0);
                assert_eq!(small.display_scale, display_scale);
                assert!((small.scale - display_scale * part).abs() < 0.001);
                let near = |a: f32, b: f32| assert!((a - b * part).abs() <= 1.0, "{a} is not {part} of {b}");
                near(small.height as f32, full.height as f32);
                near(small.baseline as f32, full.baseline as f32);
                near(small.walk_speed, full.walk_speed);
                near(small.grip.unwrap().0, full.grip.unwrap().0);
                near(small.grip.unwrap().1, full.grip.unwrap().1);
                near(small.feather.as_ref().unwrap().width as f32, full.feather.as_ref().unwrap().width as f32);
            }
        }
    }

    #[test]
    fn missing_animation_falls_back_to_idle() {
        let c = green_lovebird(1.0);
        assert!(std::ptr::eq(c.animation("juggle"), c.animation("idle")));
    }

    #[test]
    fn built_in_character_is_listed_before_the_added_ones() {
        let found = list(&project_characters());
        assert_eq!(found[0].0, BUILT_IN_ID);
        for name in RELEASED {
            assert!(found[1..].iter().any(|(id, _)| id == name), "{name} is not listed");
        }
        assert!(found[1..].is_sorted_by_key(|(_, title)| title));
        assert_eq!(list(Path::new("no-such-folder")), found[..1]);
    }

    #[test]
    fn missing_folder_is_a_readable_error() {
        let error = Character::load(&Source::Folder("no-such-character".into()), 1.0, 100).err().unwrap();
        assert!(error.contains("character.toml"), "{error}");
    }

    #[test]
    fn resize_premultiplies_and_swaps_channels() {
        // Opaque red beside transparent green: the green must not bleed in.
        let image = resize(&[255, 0, 0, 255, 0, 255, 0, 0], 2, 1, 1, 1);
        assert_eq!(image.bgra, [0, 0, 128, 128]);
    }
}
