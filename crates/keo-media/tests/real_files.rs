//! Runs against video files generated on the spot with the bundled FFmpeg.
use keo_media::{analysis, decode::*, ffmpeg, probe, run, thumbs};
use std::path::PathBuf;

fn dir() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-media-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); std::env::set_var("KEO_DATA_DIR", d.join("data")); d }
/// Each frame's index is encoded as brightness bars so any off-by-one is caught.
fn counted(name: &str, fps: &str, n: u32) -> String {
    let p = dir().join(name);
    let e = "lum='if(eq(mod(floor(N/pow(2,floor(X/32))),2),1),235,16)':cb=128:cr=128";
    run(ffmpeg().args(["-f", "lavfi", "-i", &format!("color=s=320x64:r={fps},format=yuv420p,geq={e}"), "-frames:v", &n.to_string(), "-c:v", "h264_videotoolbox", "-allow_sw", "1", "-b:v", "4M", "-g", "48", "-y"]).arg(&p)).unwrap();
    p.to_string_lossy().into_owned()
}
fn read(f: &Frame) -> i64 { (0..10).map(|b| { let x = b * f.w as usize / 10 + f.w as usize / 20; if f.data[(f.h as usize / 2 * f.w as usize + x) * 4] > 127 { 1 << b } else { 0 } }).sum() }
fn source(p: &str) -> Source { let j = probe::probe(p).unwrap(); Source { path: p.into(), fps: j["fps"].as_f64().unwrap(), duration: j["duration"].as_f64().unwrap(), width: j["width"].as_u64().unwrap() as u32, height: j["height"].as_u64().unwrap() as u32, seq: None } }

#[test]
fn every_seek_lands_on_the_exact_frame() {
    for (name, fps) in [("c30.mp4", "30"), ("c23.mov", "24000/1001"), ("c60.mp4", "60000/1001")] {
        let s = source(&counted(name, fps, 200));
        let mut p = FramePool::new(64, 3);
        for i in [0, 1, 2, 47, 48, 49, 120, 7, 199, 198, 197, 100, 101, 141, 60] { assert_eq!(read(&p.get("a", &s, i, 320, 64).unwrap()), i, "{name} frame {i}"); }
        assert_eq!(read(&p.get("a", &s, 5000, 320, 64).unwrap()), 199, "{name} past the end");
        assert_eq!(read(&p.get("b", &s, 205, 320, 64).unwrap()), 199, "{name} just past the end");
    }
}
#[test]
fn finds_cuts_thumbs_and_proxies() {
    let d = dir();
    let p = d.join("cuts.mp4");
    run(ffmpeg().args(["-f", "lavfi", "-i", "color=red:s=320x180:r=30:d=2", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=3", "-f", "lavfi", "-i", "color=navy:s=320x180:r=30:d=1.5", "-filter_complex", "[0][1][2]concat=n=3", "-c:v", "h264_videotoolbox", "-allow_sw", "1", "-b:v", "3M", "-y"]).arg(&p)).unwrap();
    let s = source(&p.to_string_lossy());
    let a = analysis::analyze(&s, &|_| true).unwrap();
    let starts: Vec<f64> = a.shots.iter().map(|x| (x.start * 10.0).round() / 10.0).collect();
    assert_eq!(starts, [0.0, 2.0, 5.0]);
    assert!(a.shots[1].motion > a.shots[0].motion);
    assert!(thumbs::thumb(&s, 1.0).unwrap().exists());
    assert_eq!(thumbs::strip(&s).unwrap().count, 7);
    let px = thumbs::proxy(&s, &Default::default(), &|_| true).unwrap();
    assert!(probe::probe(&px.to_string_lossy()).unwrap()["codec"] == "mjpeg");
    assert!(probe::probe("/no/such/file.mp4").is_err());
}

#[test]
fn numbered_pictures_play_as_a_video() {
    // A percent sign in a folder name must not be read as a counter.
    let d = dir().join("100% shots");
    std::fs::create_dir_all(&d).unwrap();
    let e = "lum='if(eq(mod(floor(N/pow(2,floor(X/32))),2),1),235,16)':cb=128:cr=128";
    run(ffmpeg().args(["-f", "lavfi", "-i", &format!("color=s=320x64:r=25,format=yuv420p,geq={e}"), "-frames:v", "20", "-start_number", "95", "-y"]).arg(d.join("f_%04d.png").to_string_lossy().replace("100% ", "100%% "))).unwrap();
    std::fs::copy(d.join("f_0095.png"), d.join("holiday_01.png")).unwrap();
    let files: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path().to_string_lossy().into_owned()).collect();
    let (q, rest) = probe::sequences(&files);
    assert_eq!((q.len(), q[0].first, q[0].count, rest.len()), (1, 95, 20, 1));
    assert!(PathBuf::from(q[0].file(19)).exists() && q[0].file(0) == q[0].path);
    let s = Source { path: q[0].path.clone(), fps: 25.0, duration: 0.8, width: 320, height: 64, seq: Some((q[0].pattern.clone(), 95, 20)) };
    let mut p = FramePool::new(16, 2);
    for i in [0, 1, 19, 7, 12] { assert_eq!(read(&p.get("a", &s, i, 320, 64).unwrap()), i, "picture {i}"); }
    let px = thumbs::proxy(&s, &thumbs::ProxyOptions { side: 540, codec: "h264".into(), folder: None }, &|_| true).unwrap();
    assert!(thumbs::is_proxy_name(&px) && !thumbs::is_proxy_name(std::path::Path::new("/x/holiday.mov")));
    assert_eq!(probe::probe(&px.to_string_lossy()).unwrap()["codec"], "h264");
}
#[test]
fn details_copies_and_picture_measurements() {
    use keo_media::identity::*;
    let d = dir();
    let make = |n: &str, a: &[&str]| { let p = d.join(n); run(ffmpeg().args(a).arg("-y").arg(&p)).unwrap(); p.to_string_lossy().into_owned() };
    let a = make("still.png", &["-f", "lavfi", "-i", "mandelbrot=s=1280x720", "-frames:v", "1"]);
    let small = make("small.jpg", &["-i", &a, "-vf", "scale=640:360", "-q:v", "6"]);
    let blur = make("blur.png", &["-i", &a, "-vf", "gblur=sigma=9"]);
    let other = make("other.png", &["-f", "lavfi", "-i", "testsrc=s=1280x720", "-frames:v", "1"]);
    let copy = d.join("copy.png"); std::fs::copy(&a, &copy).unwrap();
    let sum = |p: &str| checksum(p, &|_| true).unwrap();
    assert!(sum(&a) == sum(&copy.to_string_lossy()) && sum(&a) != sum(&small));
    let still = |p: &str| Source { fps: 0.0, ..source(p) };
    let l = |p: &str| looks(&still(p)).unwrap();
    assert!(alike(&l(&a), &l(&small)) > 0.9, "{}", alike(&l(&a), &l(&small)));
    assert!(alike(&l(&a), &l(&other)) < 0.6, "{}", alike(&l(&a), &l(&other)));
    let (sharp, soft) = (focus(&still(&a), 0.0).unwrap(), focus(&still(&blur), 0.0).unwrap());
    assert!(sharp > soft * 2.0, "{sharp} {soft}");
    // Shake: the same picture, moved evenly and moved at random.
    let pan = make("pan.mp4", &["-loop", "1", "-i", &a, "-t", "3", "-r", "30", "-vf", "crop=960:540:x='20+n*2':y=60", "-c:v", "h264_videotoolbox", "-allow_sw", "1", "-b:v", "6M"]);
    let shaky = make("shaky.mp4", &["-loop", "1", "-i", &a, "-t", "3", "-r", "30", "-vf", "crop=960:540:x='100+24*random(1)':y='60+24*random(2)'", "-c:v", "h264_videotoolbox", "-allow_sw", "1", "-b:v", "6M"]);
    let shot = |p: &str| analysis::analyze(&source(p), &|_| true).unwrap().shots.remove(0);
    let (x, y) = (shot(&pan), shot(&shaky));
    assert!(x.shake < 0.25 && y.shake > 0.6 && x.travel > 0.03, "pan {} {}, shaky {}", x.shake, x.travel, y.shake);
    let j = probe::details(&pan).unwrap();
    assert!(j["video"]["variable"] == false && j["video"]["depth"] == 8.0 && j["bitrate"].as_f64().unwrap() > 1000.0, "{j}");
    let vfr = make("vfr.mp4", &["-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=4", "-vf", "select='not(mod(n,3))+lt(random(1),0.4)'", "-fps_mode", "vfr", "-c:v", "h264_videotoolbox", "-allow_sw", "1"]);
    assert_eq!(probe::details(&vfr).unwrap()["video"]["variable"], true);
}
