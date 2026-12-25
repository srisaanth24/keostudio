use keo_media::{decode::Source, ffmpeg, run};
use keo_motion_tracking::*;

fn clip(name: &str, filter: &str) -> Source {
    let p = std::env::temp_dir().join(format!("keo-track-{}-{name}.mp4", std::process::id()));
    run(ffmpeg().args(["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=3,gblur=sigma=14", "-f", "lavfi", "-i", "color=black:s=160x160:r=30,format=yuv420p,geq=lum='128+60*sin(X/7)*cos(Y/9)+55*sin((X-40)*(Y-90)/500)':cb=128:cr=128,format=rgba", "-filter_complex", filter, "-t", "2", "-c:v", "h264_videotoolbox", "-allow_sw", "1", "-b:v", "8M", "-y"]).arg(&p)).unwrap();
    Source { path: p.to_string_lossy().into(), fps: 30.0, duration: 2.0, width: 1280, height: 720, seq: None }
}
#[test]
fn point_follows_a_moving_object() {
    let s = clip("move", "[0][1]overlay=x='200+250*t':y='200+120*sin(3*t)'");
    let t = track(&s, 0, 60, Region { x: 280.0 / 1280.0, y: 280.0 / 720.0, w: 0.08, h: 0.14 }, Mode::Point, &|_| true).unwrap();
    assert_eq!(t.len(), 60);
    for (i, q) in t.iter().enumerate() {
        let k = i as f64 / 30.0;
        let (x, y) = (280.0 + 250.0 * k, 280.0 + 120.0 * (3.0 * k).sin());
        assert!((q.x * 1280.0 - x).abs() < 7.0 && (q.y * 720.0 - y).abs() < 7.0, "frame {i}: {:.1},{:.1} expected {x:.1},{y:.1}", q.x * 1280.0, q.y * 720.0);
    }
}
#[test]
fn planar_measures_scale_and_rotation() {
    let s = clip("spin", "[1]rotate=a='0.2*t':c=none:ow=300:oh=300,scale=w='trunc(300*(1+0.25*t)/2)*2':h='trunc(300*(1+0.25*t)/2)*2':eval=frame[o];[0][o]overlay=x='580-w/2':y='360-h/2");
    let t = track(&s, 0, 58, Region { x: 580.0 / 1280.0, y: 360.0 / 720.0, w: 130.0 / 1280.0, h: 130.0 / 720.0 }, Mode::Planar, &|_| true).unwrap();
    println!("{:?}", t[57]);
    assert!((t[57].rotation - 0.2f64.to_degrees() * 57.0 / 30.0).abs() < 4.0, "rotation {}", t[57].rotation);
    assert!((t[57].scale - (1.0 + 0.25 * 57.0 / 30.0)).abs() < 0.12, "scale {}", t[57].scale);
    assert!((t[57].x * 1280.0 - 580.0).abs() < 12.0 && (t[57].y * 720.0 - 360.0).abs() < 12.0);
}
/// A plain object over busy, moving surroundings must not hand the track to the background.
#[test]
fn plain_object_stays_tracked_over_a_moving_background() {
    let p = std::env::temp_dir().join(format!("keo-track-{}-plain.mp4", std::process::id()));
    run(ffmpeg().args(["-f", "lavfi", "-i", "mandelbrot=s=1280x720:r=30:end_scale=0.3", "-f", "lavfi", "-i", "color=c=orange:s=100x100:r=30", "-filter_complex", "[0][1]overlay=x='200+100*t':y='267+67*sin(t*2)'", "-t", "3", "-c:v", "mpeg4", "-q:v", "3", "-y"]).arg(&p)).unwrap();
    let s = Source { path: p.to_string_lossy().into(), fps: 30.0, duration: 3.0, width: 1280, height: 720, seq: None };
    for (mode, limit) in [(Mode::Object, 14.0), (Mode::Planar, 24.0)] {
        let t = track(&s, 0, 90, Region { x: 250.0 / 1280.0, y: 317.0 / 720.0, w: 140.0 / 1280.0, h: 140.0 / 720.0 }, mode, &|_| true).unwrap();
        for (i, q) in t.iter().enumerate() {
            let k = i as f64 / 30.0;
            let (x, y) = (250.0 + 100.0 * k, 317.0 + 67.0 * (2.0 * k).sin());
            assert!((q.x * 1280.0 - x).hypot(q.y * 720.0 - y) < limit && (q.scale - 1.0).abs() < 0.2, "{mode:?} frame {i}: {:.1},{:.1} scale {:.2}, expected {x:.1},{y:.1}", q.x * 1280.0, q.y * 720.0, q.scale);
        }
    }
}
#[test]
fn flat_areas_are_refused_and_vision_answers() {
    let s = clip("flat", "[1]nullsink;[0]drawbox=c=gray:t=fill");
    assert!(track(&s, 0, 10, Region { x: 0.5, y: 0.5, w: 0.1, h: 0.1 }, Mode::Point, &|_| true).is_err());
    if vision::available() {
        let img = vec![128u8; 640 * 360 * 4];
        assert!(vision::faces(&img, 640, 360).unwrap().is_empty());
        let m = vision::person_matte(&img, 640, 360, false).unwrap();
        assert_eq!(m.data.len(), (m.w * m.h) as usize);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn words_have_meaning_and_speech_stays_off_without_consent() {
    use keo_motion_tracking::language::*;
    let d = |a, b| distance(a, b).unwrap();
    assert!(d("mountain", "hill") < 1.0 && d("mountain", "car") > 1.1);
    assert!(distance("qzxv", "car").is_none());
    // A test program has no usage text, so speech must report itself unavailable instead of being stopped by macOS.
    assert_eq!(system_speech("en-US"), Speech::Unavailable);
    assert!(!allow_speech() && system_transcribe(std::path::Path::new("/none.wav"), "en-US", &|| true).is_err());
}
