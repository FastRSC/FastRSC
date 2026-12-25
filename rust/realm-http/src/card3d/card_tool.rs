//! `CardTool`: the realm cards by hand: a bench to profile, one card to look at, and the golden images
//! `CardGoldenTest` checks. ROOT is a realm's data root, CONF its conf there, CACHE the client's `Cache` folder
//! ([`Inputs`]), SCENE a [`CardScene`].
//!
//! ```text
//!   bench ROOT CONF CACHE SCENE [FRAMES [WxH]]
//!       FRAMES frames (default 48) of the scene at the card size (default 1200x630), the angles in turn as the website
//!       takes them, after a first round of them; prints the load's and each stage's time per frame, and the process's
//!       resident memory before the load, after it and at the end
//!   areas ROOT CONF CACHE SCENE [ROUNDS]
//!       a new crowd in each of PLACES in turn, ROUNDS times (default 3) after a first round: the scene's crowd moved
//!       there, its area loaded, its first frame drawn and encoded; prints each stage's time per place
//!   frame ROOT CONF CACHE SCENE ANGLE WxH OUT.png
//!       one card, and the 3D map's URL camera that shows the same view
//!   cards ROOT CONF CACHE SCENE OUT
//!       the scene's cards, each into OUT named as the golden images are
//! ```
//!
//! From a checkout: `cargo run -p fastrsc-realm-http --bin fastrsc-card-tool -- bench …`. The JVM's figures the Java tool
//! prints beside the times (bytes allocated, the heap after) have no counterpart here and are left out.

use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use fastrsc_client_render::defs::EntityHandler;
use fastrsc_client_render::image::IntImage;
use fastrsc_java::format::{self, Arg};

use super::card_angle::{self, ALL};
use super::card_camera::CardCamera;
use super::card_encoder;
use super::card_render::{CardRender, Inputs, Mob};
use super::card_scene::{Card, CardScene};

pub fn main(args: &[String]) -> Result<(), String> {
    let arg = |i: usize| args.get(i).cloned().ok_or_else(|| format!("java.lang.ArrayIndexOutOfBoundsException: {i}"));
    let input = Inputs::of(Some(Path::new(&arg(1)?)), Some(Path::new(&arg(2)?)), Some(Path::new(&arg(3)?)))
        .ok_or("ROOT, CONF and CACHE: a data root, a conf in it and a client cache")?;
    let scene = CardScene::read(Path::new(&arg(4)?))?;
    match arg(0)?.as_str() {
        "bench" => bench(
            &input,
            &scene,
            if args.len() > 5 { int(&args[5])? } else { 48 },
            if args.len() > 6 { args[6].as_str() } else { "1200x630" },
        ),
        "areas" => areas(&input, &scene, if args.len() > 5 { int(&args[5])? } else { 3 }),
        "frame" => frame(&input, &scene, &arg(5)?, &arg(6)?, Path::new(&arg(7)?)),
        "cards" => {
            let out = Path::new(&arg(5)?).to_path_buf();
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for (name, image) in cards(&input, Rc::new(input.defs()?), &scene)? {
                std::fs::write(out.join(name), card_encoder::png(&image)).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        other => Err(format!("bench, areas, frame or cards, not {other}")),
    }
}

fn int(s: &str) -> Result<i32, String> {
    fastrsc_java::number::parse_int(s, 10)
        .map_err(|_| format!("java.lang.NumberFormatException: For input string: \"{s}\""))
}

/// `scene`'s cards drawn with `defs`, by their golden images' names, in the scene's order.
pub fn cards(input: &Inputs, defs: Rc<EntityHandler>, scene: &CardScene) -> Result<Vec<(String, IntImage)>, String> {
    let mut renders: Vec<(String, CardRender)> = Vec::new();
    let mut out: Vec<(String, IntImage)> = Vec::new();
    for c in &scene.cards {
        let size = format!("{}x{}", c.w, c.h);
        let at = match renders.iter().position(|(s, _)| *s == size) {
            Some(at) => at,
            None => {
                renders.push((size, CardRender::new(input, Rc::clone(&defs), c.w, c.h)?));
                renders.len() - 1
            }
        };
        let r = &mut renders[at].1;
        let cam = scene.camera(r, &ALL, c.zoom);
        let angle = card_angle::named(&c.angle)?;
        let image = r.draw(&cam, angle, &scene.mobs, &scene.scenery, &scene.shots, &scene.bubbles, scene.frame_counter);
        let name = name(c);
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(held) => held.1 = image,
            None => out.push((name, image)),
        }
    }
    Ok(out)
}

/// A card's golden image's name.
pub fn name(c: &Card) -> String {
    let zoom = format::format("%.2f", &[Arg::Double(c.zoom)]).expect("a double's format");
    format!("{}-{}x{}-{zoom}.png", c.angle, c.w, c.h)
}

fn size(s: &str) -> Result<(i32, i32), String> {
    let mut parts = s.split('x');
    let w = int(parts.next().unwrap_or(""))?;
    let h = int(parts.next().unwrap_or(""))?;
    Ok((w, h))
}

/// The thread's CPU time, ns.
fn cpu() -> i64 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    t.tv_sec * 1_000_000_000 + t.tv_nsec
}

fn printf(f: &str, args: &[Arg<'_>]) {
    print!("{}", format::format(f, args).expect("the tool's formats"));
}

fn bench(input: &Inputs, scene: &CardScene, frames: i32, size_text: &str) -> Result<(), String> {
    let (w, h) = size(size_text)?;
    let rss_before = rss_kib();
    let mut c0 = cpu();
    let defs = Rc::new(input.defs()?);
    let defs_cpu = cpu() - c0;
    c0 = cpu();
    let mut r = CardRender::new(input, defs, w, h)?;
    let scene_cpu = cpu() - c0;
    let angles = &*ALL;
    c0 = cpu();
    let cam = scene.camera(&mut r, angles, 0.0);
    let window_cpu = cpu() - c0;
    // A first round of the angles, timed apart, as the Java tool's is.
    c0 = cpu();
    for a in angles {
        let im = r.draw(&cam, a, &scene.mobs, &scene.scenery, &scene.shots, &scene.bubbles, scene.frame_counter);
        card_encoder::jpeg(&im, 0.85);
    }
    let first_round_cpu = cpu() - c0;
    let rss_loaded = rss_kib();
    let (mut draw_ns, mut draw_cpu, mut jpeg_ns, mut jpeg_cpu, mut jpeg_bytes) = (0i64, 0i64, 0i64, 0i64, 0i64);
    for i in 0..frames {
        let a = &angles[i as usize % angles.len()];
        let cc = cpu();
        let d0 = Instant::now();
        let im = r.draw(&cam, a, &scene.mobs, &scene.scenery, &scene.shots, &scene.bubbles, scene.frame_counter);
        let e0 = Instant::now();
        let ec = cpu();
        let jpg = card_encoder::jpeg(&im, 0.85);
        jpeg_ns += e0.elapsed().as_nanos() as i64;
        jpeg_cpu += cpu() - ec;
        draw_ns += (e0 - d0).as_nanos() as i64;
        draw_cpu += ec - cc;
        jpeg_bytes += jpg.len() as i64;
    }
    let n = angles.len() as f64;
    let f = f64::from(frames);
    printf(
        "%dx%d, %d angles, zoom %.2f (%.1f px a tile), %d mobs%n",
        &[
            Arg::Int(w),
            Arg::Int(h),
            Arg::Int(angles.len() as i32),
            Arg::Double(cam.zoom),
            Arg::Double(f64::from(h) / cam.zoom),
            Arg::Int(scene.mobs.len() as i32),
        ],
    );
    printf(
        "load, CPU: definitions %.0f ms, land, scenery and models %.0f ms, the camera's sectors %.0f ms; the first round of angles %.0f ms a frame%n",
        &[
            Arg::Double(defs_cpu as f64 / 1e6),
            Arg::Double(scene_cpu as f64 / 1e6),
            Arg::Double(window_cpu as f64 / 1e6),
            Arg::Double(first_round_cpu as f64 / 1e6 / n),
        ],
    );
    printf(
        "per frame after it, CPU (wall): draw %.1f ms (%.1f), JPEG 0.85 %.1f ms (%.1f), %d KiB%n",
        &[
            Arg::Double(draw_cpu as f64 / 1e6 / f),
            Arg::Double(draw_ns as f64 / 1e6 / f),
            Arg::Double(jpeg_cpu as f64 / 1e6 / f),
            Arg::Double(jpeg_ns as f64 / 1e6 / f),
            Arg::Long((jpeg_bytes / i64::from(frames)) >> 10),
        ],
    );
    printf(
        "resident: %d KiB before the load, %d KiB after it and a round of angles, %d KiB at the end%n",
        &[Arg::Long(rss_before), Arg::Long(rss_loaded), Arg::Long(rss_kib())],
    );
    Ok(())
}

/// The process's resident memory (`VmRSS`), KiB; 0 where it cannot be read.
fn rss_kib() -> i64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0)
}

/// Places far enough apart that each is an area of its own, as the website's crowds move between them.
pub const PLACES: [[i32; 2]; 16] = [
    [120, 650],
    [130, 510],
    [300, 550],
    [220, 630],
    [80, 680],
    [215, 445],
    [440, 500],
    [550, 600],
    [590, 750],
    [370, 690],
    [500, 460],
    [220, 300],
    [660, 500],
    [280, 180],
    [170, 130],
    [460, 650],
];

fn areas(input: &Inputs, scene: &CardScene, rounds: i32) -> Result<(), String> {
    let at = scene.camera.ok_or("java.lang.NullPointerException: the scene's camera")?;
    let mut r = CardRender::new(input, Rc::new(input.defs()?), 1200, 630)?;
    for round in 0..=rounds {
        let (mut load, mut load_cpu, mut draw, mut jpeg) = (0i64, 0i64, 0i64, 0i64);
        for (k, place) in PLACES.iter().enumerate() {
            let dx = place[0] - at.x.floor() as i32;
            let dz = place[1] - at.z.floor() as i32;
            let mobs: Vec<Mob> = scene
                .mobs
                .iter()
                .map(|m| Mob::standing(m.kind, m.id, m.x + dx, m.z + dz, m.dir, m.look.clone()))
                .collect();
            let c0 = cpu();
            let t0 = Instant::now();
            let y = r.stand_at(0, place[0], place[1]);
            let t1 = Instant::now();
            let c1 = cpu();
            let cam = CardCamera::new(f64::from(place[0]) + 0.5, f64::from(place[1]) + 0.5, 0, y, at.zoom);
            let im = r.draw_still(&cam, &ALL[k % ALL.len()], &mobs, &[], 0);
            let t2 = Instant::now();
            card_encoder::jpeg(&im, 0.85);
            let t3 = Instant::now();
            load += (t1 - t0).as_nanos() as i64;
            load_cpu += c1 - c0;
            draw += (t2 - t1).as_nanos() as i64;
            jpeg += (t3 - t2).as_nanos() as i64;
        }
        let n = PLACES.len() as f64;
        let label = if round == 0 { "first round".to_string() } else { format!("round {round}") };
        printf(
            "%s: a new area, wall ms: load %.1f (CPU %.1f), first frame %.1f, JPEG %.1f, all %.1f%n",
            &[
                Arg::Str(&label),
                Arg::Double(load as f64 / 1e6 / n),
                Arg::Double(load_cpu as f64 / 1e6 / n),
                Arg::Double(draw as f64 / 1e6 / n),
                Arg::Double(jpeg as f64 / 1e6 / n),
                Arg::Double((load + draw + jpeg) as f64 / 1e6 / n),
            ],
        );
    }
    Ok(())
}

fn frame(input: &Inputs, scene: &CardScene, angle_id: &str, size_text: &str, out: &Path) -> Result<(), String> {
    let (w, h) = size(size_text)?;
    let angle = card_angle::named(angle_id)?;
    let mut r = CardRender::new(input, Rc::new(input.defs()?), w, h)?;
    let cam = scene.camera(&mut r, &ALL, 0.0);
    let im = r.draw(&cam, angle, &scene.mobs, &scene.scenery, &scene.shots, &scene.bubbles, scene.frame_counter);
    std::fs::write(out, card_encoder::png(&im)).map_err(|e| e.to_string())?;
    let v = cam.map_view(angle, h, h);
    printf(
        "x=%.1f&z=%.1f&zoom=%.2f&yaw=%.1f&pitch=%.1f%n",
        &[Arg::Double(v[0]), Arg::Double(v[1]), Arg::Double(v[2]), Arg::Double(angle.yaw), Arg::Double(angle.pitch)],
    );
    Ok(())
}
