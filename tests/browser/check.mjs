// Checks lrec-player.html with real lectures. See docs/DEVELOPMENT.md.
//   [BROWSER=/path/to/browser] node check.mjs FOLDER
import { chromium } from "playwright";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "../..");
const lrec = path.join(root, "target/release/lrec");
const folder = process.argv[2];
if (!folder) { console.error("usage: node check.mjs FOLDER"); process.exit(2); }
const files = fs.readdirSync(folder, { recursive:true }).filter(f => /\.lrec$/i.test(f)).sort().map(f => path.join(folder, f));
if (!files.length) { console.error("no .lrec files in " + folder); process.exit(2); }

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "lrec-check-"));
const sha = data => createHash("sha256").update(data).digest("hex");
let failed = 0;
const check = (name, ok, more = "") => { if (!ok) failed++; console.log(ok ? "ok  " : "FAIL", name, more); };

const browser = await chromium.launch({ executablePath:process.env.BROWSER });
try {
  const page = await browser.newPage();
  page.on("pageerror", e => check("no script errors", false, e.message));
  await page.goto("file://" + path.join(root, "lrec-player.html"));
  const open = async file => {
    await page.evaluate(() => { ready = false; });
    await page.setInputFiles("#file", file);
    await page.waitForFunction(() => ready, null, { timeout:120000 });
  };

  // The browser build has 32-bit numbers, so compare it with the native one.
  const lengths = [];
  for (const file of files) {
    await open(file);
    const seen = await page.evaluate(async () => {
      const hex = async data => [...new Uint8Array(await crypto.subtle.digest("SHA-256", data))]
        .map(v => v.toString(16).padStart(2, "0")).join("");
      const at = Math.floor(lec.duration * 0.9);
      jump(at);
      const rgb = ctx.getImageData(0, 0, view.width, view.height).data.filter((_, i) => i % 4 !== 3);
      return { sound:await hex(await lec.wav.arrayBuffer()), picture:await hex(rgb), at, length:lec.duration };
    });
    lengths.push(seen.length);
    const wav = path.join(tmp, "a.wav"), ppm = path.join(tmp, "a.ppm");
    execFileSync(lrec, ["wav", file, wav]);
    execFileSync(lrec, ["frame", file, String(seen.at / 1000), ppm]);
    const image = fs.readFileSync(ppm);
    check("same sound and picture as lrec", seen.sound === sha(fs.readFileSync(wav))
      && seen.picture === sha(image.subarray(image.indexOf("255\n") + 4)), path.basename(file));
  }

  const shortest = files[lengths.indexOf(Math.min(...lengths))], longest = files[lengths.indexOf(Math.max(...lengths))];
  await open(longest);
  const jumps = await page.evaluate(() => {
    const picture = () => ctx.getImageData(0, 0, view.width, view.height).data.join();
    const times = [], same = [];
    for (let i = 0; i < 100; i++) {
      const t = performance.now();
      jump(Math.random() * lec.duration);
      times.push(performance.now() - t);
    }
    for (const part of [0.2, 0.5, 0.8]) {
      const to = lec.duration * part;
      jump(to);
      const direct = picture();
      jump(0);
      for (let t = 0; t < to; t += 5000) jump(t);
      jump(to);
      same.push(picture() === direct);
    }
    return { same:same.every(Boolean), worst:Math.round(Math.max(...times)) };
  });
  check("jumping shows the same picture as playing", jumps.same);
  check("jumping is quick", jumps.worst < 500, "worst of 100: " + jumps.worst + " ms");

  await open(shortest);
  const done = page.waitForEvent("download", { timeout:600000 });
  await page.click("#save");
  await page.click("#mp4");
  const mp4 = path.join(tmp, "a.mp4");
  await (await done).saveAs(mp4);
  const probe = JSON.parse(execFileSync("ffprobe", ["-v", "error", "-count_packets", "-show_streams", "-of", "json", mp4]));
  const sound = probe.streams.find(s => s.codec_type === "audio"), video = probe.streams.find(s => s.codec_type === "video");
  const seconds = sound.nb_read_packets * (sound.codec_name === "aac" ? 1024 : 960) / 48000;
  check("MP4 sound has the full length", Math.abs(seconds - Math.min(...lengths) / 1000 - 1) < 1,
    [video.codec_name, sound.codec_name, Math.round(seconds) + " s"].join(", "));
  const decode = file => {
    const run = spawnSync("ffmpeg", ["-v", "error", "-i", file, "-map", "0:v", "-map", "0:a", "-fps_mode", "passthrough",
      "-f", "framemd5", "-y", path.join(tmp, "md5")]);
    return run.stderr.toString() + (run.status ? "exit " + run.status : "");
  };
  const errors = decode(mp4);
  check("MP4 can be decoded", !errors, errors.slice(0, 300));
  // Make sure that the check above can fail at all.
  const broken = fs.readFileSync(mp4);
  broken.fill(0x55, broken.length >> 1, (broken.length >> 1) + 50000);
  fs.writeFileSync(mp4, broken);
  check("a broken MP4 is noticed", decode(mp4) !== "");

  const cut = path.join(tmp, "cut.lrec"), bad = path.join(tmp, "bad.lrec");
  const whole = fs.readFileSync(longest);
  fs.writeFileSync(cut, whole.subarray(0, whole.length >> 1));
  fs.writeFileSync(bad, "hello");
  await open(cut);
  check("a cut file plays as far as possible", await page.evaluate(() => lec.damaged && lec.duration > 0));
  await page.setInputFiles("#file", bad);
  await page.waitForSelector("#toast:not([hidden])");
  check("a wrong file is refused", await page.isVisible("#welcome"));
} finally {
  await browser.close();
  fs.rmSync(tmp, { recursive:true, force:true });
}
console.log(failed ? failed + " failed" : "all good");
process.exit(failed ? 1 : 0);
