//! The crate's video decoding against other decoders', over
//! `examples/textures/sintel.mp4`: every frame of the stream against ffmpeg's
//! checksums, and the RGBA of the frame `webgpu_materials_video` is graded on
//! against the texels Chrome uploads for it. `tools/video_reference.mjs` writes
//! both fixtures.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use three_rs::addons::demuxer_mp4::MP4Demuxer;
use three_rs::media::h264::Decoder;
use three_rs::media::{EncodedVideoChunk, Video, VideoDecoder, VideoDecoderConfig};
use three_rs::testing::{pin_time, three_js_dir};

fn sintel() -> PathBuf {
    three_js_dir().join("examples/textures/sintel.mp4")
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/video")
        .join(name)
}

fn demux() -> (VideoDecoderConfig, Vec<EncodedVideoChunk>) {
    let mut config = None;
    let mut chunks = Vec::new();
    let mut statuses = Vec::new();
    MP4Demuxer::new(
        sintel(),
        |c| config = Some(c),
        |chunk| chunks.push(chunk),
        |kind, status| statuses.push(format!("{kind} {status}")),
    )
    .unwrap();
    assert_eq!(statuses.last().unwrap(), "fetch Done");
    (config.unwrap(), chunks)
}

/// The checksum of ffmpeg's `framecrc` muxer: Adler-32, started from 0.
fn framecrc(planes: [&[u8]; 3]) -> u32 {
    let (mut a, mut b) = (0u32, 0u32);
    for &byte in planes.into_iter().flatten() {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

#[test]
fn every_frame_is_the_one_ffmpeg_decodes() {
    let expected: Vec<u32> = std::fs::read_to_string(fixture("sintel.framecrc"))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| u32::from_str_radix(line.rsplit("0x").next().unwrap(), 16).unwrap())
        .collect();
    let (config, chunks) = demux();
    assert_eq!(config.codec, "avc1.42c014");
    assert_eq!((config.coded_width, config.coded_height), (480, 204));
    assert_eq!((expected.len(), chunks.len()), (1252, 1252));

    // A decoder can start at any sync sample, so four threads each take every
    // fourth run from one: a debug build is slow at this.
    let syncs: Vec<usize> = (0..chunks.len()).filter(|&i| chunks[i].key).collect();
    assert_eq!(syncs.len(), 56);
    std::thread::scope(|scope| {
        for thread in 0..4 {
            let (config, chunks, expected, syncs) = (&config, &chunks, &expected, &syncs);
            scope.spawn(move || {
                for run in (thread..syncs.len()).step_by(4) {
                    let end = syncs.get(run + 1).copied().unwrap_or(chunks.len());
                    let mut decoder = Decoder::new(&config.description).unwrap();
                    for i in syncs[run]..end {
                        let image = decoder
                            .decode(&chunks[i].data)
                            .unwrap_or_else(|error| panic!("frame {i}: {error}"));
                        assert_eq!((image.width, image.height), (480, 204));
                        let actual = framecrc([&image.y, &image.u, &image.v]);
                        assert_eq!(actual, expected[i], "frame {i}");
                    }
                }
            });
        }
    });
}

/// The conversion to RGBA is Chrome's own, in floating point on its GPU, so a
/// few channels round the other way.
#[test]
fn the_graded_frame_has_chromes_colours() {
    pin_time(Some(0.0));
    let mut video = Video::load(sintel()).unwrap();
    video.play();
    video.set_current_time(3.0);
    let frame = video.current_frame().unwrap();
    assert_eq!(frame.timestamp(), 3_000_000.0);
    let rgba = frame.to_rgba();

    let chrome = three_rs::TextureLoader::new()
        .load(fixture("sintel_3s.png"))
        .unwrap();
    assert_eq!(
        chrome.size(),
        (frame.display_width(), frame.display_height())
    );
    let off = rgba
        .iter()
        .zip(chrome.borrow().data.as_ref().unwrap())
        .map(|(&a, &b)| a.abs_diff(b))
        .fold([0usize; 256], |mut counts, off| {
            counts[off as usize] += 1;
            counts
        });
    println!("channels off by 0, 1, 2: {:?}", &off[..3]);
    assert_eq!(off[2..].iter().sum::<usize>(), 0);
    assert!(
        off[1] * 1000 < rgba.len(),
        "{} channels are off by one",
        off[1]
    );
}

#[test]
fn a_video_plays_seeks_and_loops_by_the_clock() {
    pin_time(Some(0.0));
    let mut video = Video::load(sintel()).unwrap();
    let timestamp_at = |video: &mut Video, ms: f64| {
        pin_time(Some(ms));
        (video.current_frame().unwrap().timestamp() * 24.0 / 1e6).round()
    };
    // Paused until told otherwise.
    assert!(video.paused());
    assert_eq!(timestamp_at(&mut video, 500.0), 0.0);
    video.play();
    assert_eq!(timestamp_at(&mut video, 1000.0), 12.0);
    assert_eq!(timestamp_at(&mut video, 1040.0), 12.0);
    assert_eq!(timestamp_at(&mut video, 1500.0), 24.0);
    // Backwards, then forwards from there.
    video.set_current_time(0.25);
    assert_eq!(timestamp_at(&mut video, 1500.0), 6.0);
    assert_eq!(timestamp_at(&mut video, 1750.0), 12.0);
    video.pause();
    assert_eq!(timestamp_at(&mut video, 9000.0), 12.0);

    // The end: the last frame, or round again.
    let duration = video.duration();
    video.set_current_time(duration - 0.5);
    video.play();
    assert_eq!(timestamp_at(&mut video, 10_000.0), 1251.0);
    assert_eq!(video.current_time(), duration);
    video.looping = true;
    assert_eq!(timestamp_at(&mut video, 9_750.0), 6.0);
}

#[test]
fn a_seek_lands_on_the_frame_playing_through_gives() {
    pin_time(Some(0.0));
    let mut through = Video::load(sintel()).unwrap();
    for frame in 0..=30 {
        through.set_current_time(f64::from(frame) / 24.0 + 0.001);
        through.current_frame().unwrap();
    }
    let mut seek = Video::load(sintel()).unwrap();
    seek.set_current_time(30.0 / 24.0 + 0.001);
    assert_eq!(
        through.current_frame().unwrap().to_rgba(),
        seek.current_frame().unwrap().to_rgba()
    );
}

#[test]
fn a_video_decoder_gives_the_chunks_back_in_order() {
    let decoder = Rc::new(RefCell::new(VideoDecoder::new()));
    let (config, chunks) = demux();
    decoder.borrow_mut().configure(&config).unwrap();
    for chunk in chunks.into_iter().take(3) {
        decoder.borrow_mut().decode(chunk);
    }
    let mut decoder = decoder.borrow_mut();
    assert_eq!(decoder.decode_queue_size(), 3);
    for i in 0..3 {
        let frame = decoder.next_frame().unwrap().unwrap();
        assert_eq!((frame.timestamp() * 24.0 / 1e6).round(), f64::from(i));
    }
    assert!(decoder.next_frame().is_none());

    let vp9 = VideoDecoderConfig {
        codec: "vp09.00.10.08".into(),
        ..config
    };
    assert!(decoder.configure(&vp9).is_err());
}

/// Damaged input is an error or a wrong picture, never a panic.
#[test]
fn damaged_samples_do_not_panic() {
    let (config, chunks) = demux();
    let mut random = three_rs::testing::DeterministicRandom::new();
    for round in 0..60 {
        let mut decoder = Decoder::new(&config.description).unwrap();
        for chunk in chunks[70..].iter().take(3) {
            let mut data = chunk.data.clone();
            for _ in 0..1 + round / 6 {
                // Past the length and the NAL header.
                let at = 5 + (random.next() * (data.len() - 5) as f64) as usize;
                data[at] = (random.next() * 256.0) as u8;
            }
            let _ = decoder.decode(&data);
            let half = data.len() / 2;
            assert!(decoder.decode(&data[..half]).is_err());
        }
    }
    for len in 0..config.description.len() {
        assert!(Decoder::new(&config.description[..len]).is_err());
    }
}
