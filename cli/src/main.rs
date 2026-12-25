use lrec_core::{audio, audio::Mixer, screen::Screen, Lecture};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

const FPS: u32 = 5;
const HELP: &str = "\
lrec - open and convert .lrec lecture recordings

  lrec info FILE...                 show what is inside
  lrec convert [-o DIR] FILE...     make FILE.mp4 (needs ffmpeg), chat as subtitles
  lrec wav FILE OUT.wav             sound only
  lrec frame FILE SECONDS OUT.ppm   one picture
  lrec bench FILE...                measure jumping around";

type Res<T> = Result<T, String>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or(&[]);
    let result = match args.first().map(String::as_str) {
        Some("info") => each(rest, info),
        Some("bench") => each(rest, bench),
        Some("convert") => match rest {
            [o, dir, files @ ..] if o == "-o" => each(files, |f| convert(f, Some(Path::new(dir)))),
            files => each(files, |f| convert(f, None)),
        },
        Some("wav") if rest.len() == 2 => wav(Path::new(&rest[0]), Path::new(&rest[1])),
        Some("frame") if rest.len() == 3 => frame(rest),
        _ => Err(HELP.into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

/// Run on every file; one bad file does not stop the others.
fn each(files: &[String], run: impl Fn(&Path) -> Res<()>) -> Res<()> {
    if files.is_empty() {
        return Err(HELP.into());
    }
    let mut failed = 0;
    for f in files {
        if let Err(e) = run(Path::new(f)) {
            eprintln!("{f}: {e}");
            failed += 1;
        }
    }
    if failed > 0 {
        return Err(format!("{failed} of {} file(s) failed", files.len()));
    }
    Ok(())
}

fn load(path: &Path) -> Res<Lecture> {
    Lecture::parse(std::fs::read(path).map_err(|e| e.to_string())?)
}

fn clock(ms: u32) -> String {
    let s = ms / 1000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn info(path: &Path) -> Res<()> {
    let l = load(path)?;
    println!(
        "{}\n  {}  {}x{}  {} screen updates, {} sound packets, {} speakers, {} chat messages, {} slide changes{}",
        path.display(),
        clock(l.duration),
        l.width,
        l.height,
        l.screen.len(),
        l.audio.len(),
        l.speakers.len(),
        l.chat.len(),
        l.slides().len(),
        if l.damaged { "  [file is incomplete]" } else { "" }
    );
    Ok(())
}

fn bench(path: &Path) -> Res<()> {
    let l = load(path)?;
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let mut s = Screen::new(&l);
    let t = Instant::now();
    s.seek(&l, l.duration);
    let replay = ms(t);
    let (mut worst, mut sum, mut n) = (0f64, 0f64, 0);
    for i in (0..40).rev() {
        let t = Instant::now();
        s.seek(&l, (l.duration as u64 * i / 40) as u32);
        let d = ms(t);
        worst = worst.max(d);
        sum += d;
        n += 1;
    }
    let t = Instant::now();
    let mut m = Mixer::new(&l);
    while m.step(&l, 4096) {}
    println!(
        "{}: whole replay {replay:.0} ms, jump back avg {:.0} ms worst {worst:.0} ms, all sound {:.0} ms",
        path.display(),
        sum / n as f64,
        ms(t)
    );
    Ok(())
}

fn frame(a: &[String]) -> Res<()> {
    let l = load(Path::new(&a[0]))?;
    let secs: f64 = a[1].parse().map_err(|_| "SECONDS must be a number")?;
    let mut s = Screen::new(&l);
    s.seek(&l, (secs * 1000.0) as u32);
    let mut out = format!("P6 {} {} 255\n", s.width, s.height).into_bytes();
    out.extend(s.rgba.iter().flat_map(|p| p.to_le_bytes().into_iter().take(3)));
    std::fs::write(&a[2], out).map_err(|e| e.to_string())
}

fn wav(path: &Path, out: &Path) -> Res<()> {
    let l = load(path)?;
    let mut m = Mixer::new(&l);
    while m.step(&l, 4096) {}
    let mut bytes = audio::wav_header(m.samples.len()).to_vec();
    bytes.extend(m.samples.iter().flat_map(|s| s.to_le_bytes()));
    std::fs::write(out, bytes).map_err(|e| format!("{}: {e}", out.display()))
}

fn stamp(ms: u32) -> String {
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// Each message stays for 7 s; messages close together are shown together.
fn subtitles(l: &Lecture) -> String {
    const STAY: u32 = 7000;
    let mut cuts: Vec<u32> = l.chat.iter().flat_map(|c| [c.time, c.time + STAY]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = String::new();
    let mut n = 0;
    for w in cuts.windows(2) {
        let lines: Vec<String> = l
            .chat
            .iter()
            .filter(|c| c.time <= w[0] && w[0] < c.time + STAY)
            .map(|c| format!("{}: {}", c.name, c.text.trim().replace(['\r', '\n'], " ")))
            .collect();
        if !lines.is_empty() {
            n += 1;
            let last = &lines[lines.len().saturating_sub(3)..];
            out += &format!("{n}\n{} --> {}\n{}\n\n", stamp(w[0]), stamp(w[1]), last.join("\n"));
        }
    }
    out
}

fn convert(path: &Path, dir: Option<&Path>) -> Res<()> {
    let l = load(path)?;
    if l.width == 0 || l.height == 0 {
        return Err("no screen in this recording; use `lrec wav` for the sound".into());
    }
    let dir = dir.or(path.parent()).unwrap_or(Path::new(""));
    std::fs::create_dir_all(if dir.as_os_str().is_empty() { Path::new(".") } else { dir })
        .map_err(|e| e.to_string())?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let out = dir.join(format!("{stem}.mp4"));
    if out.exists() {
        return Err(format!("{} already exists", out.display()));
    }
    let tmp = |ext: &str| -> PathBuf { dir.join(format!(".{stem}.{}.{ext}", std::process::id())) };
    let (wav_file, srt_file, part) = (tmp("wav"), tmp("srt"), tmp("mp4"));
    let done = (|| {
        wav(path, &wav_file)?;
        let has_chat = !l.chat.is_empty();
        if has_chat {
            std::fs::write(&srt_file, subtitles(&l)).map_err(|e| e.to_string())?;
        }
        encode(&l, &wav_file, has_chat.then_some(srt_file.as_path()), &part)?;
        std::fs::rename(&part, &out).map_err(|e| e.to_string())
    })();
    for f in [&wav_file, &srt_file, &part] {
        let _ = std::fs::remove_file(f);
    }
    if done.is_ok() {
        eprintln!("\r{}: done            ", out.display());
    }
    done
}

fn encode(l: &Lecture, wav: &Path, srt: Option<&Path>, out: &Path) -> Res<()> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb0"])
        .args(["-s", &format!("{}x{}", l.width, l.height), "-r", &FPS.to_string(), "-i", "pipe:0"])
        .arg("-i")
        .arg(wav);
    if let Some(s) = srt {
        cmd.arg("-i").arg(s);
    }
    cmd.args(["-map", "0:v", "-map", "1:a"]);
    if srt.is_some() {
        cmd.args(["-map", "2:s", "-c:s", "mov_text", "-metadata:s:s:0", "title=Chat"]);
    }
    let mut child = cmd
        .args(["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2,format=yuv420p", "-c:v", "libx264"])
        .args(["-preset", "veryfast", "-crf", "24", "-tune", "stillimage", "-g", "50"])
        .args(["-c:a", "aac", "-b:a", "48k", "-ar", "24000", "-movflags", "+faststart"])
        .arg(out)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start ffmpeg ({e}); please install it"))?;
    let mut pipe = child.stdin.take().ok_or("no pipe to ffmpeg")?;
    let mut screen = Screen::new(l);
    let mut bytes = vec![0u8; l.width * l.height * 4];
    let frames = l.duration * FPS / 1000 + 1;
    for f in 0..frames {
        if screen.seek(l, f * 1000 / FPS) || f == 0 {
            for (b, p) in bytes.chunks_exact_mut(4).zip(&screen.rgba) {
                b.copy_from_slice(&p.to_le_bytes());
            }
        }
        if pipe.write_all(&bytes).is_err() {
            break; // ffmpeg stopped; its own message and exit status say why
        }
        if f % 500 == 0 {
            eprint!("\r{} %  ", f * 100 / frames);
        }
    }
    drop(pipe);
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err("ffmpeg failed".into()) }
}
