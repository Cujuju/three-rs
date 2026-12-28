//! The crate's video decoding against other decoders', over
//! `examples/textures/sintel.mp4` and `pano.webm`: every frame of the streams
//! against ffmpeg's checksums, and the RGBA of the frames
//! `webgpu_materials_video` and `webgpu_video_panorama` are graded on against
//! the texels Chrome uploads for them. `tools/video_reference.mjs` writes the
//! fixtures.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use three_rs::addons::demuxer_mp4::MP4Demuxer;
use three_rs::media::h264::Decoder;
use three_rs::media::{vp8, webm};
use three_rs::media::{EncodedVideoChunk, Video, VideoDecoder, VideoDecoderConfig};
use three_rs::testing::{pin_time, three_js_dir};

fn sintel() -> PathBuf {
    three_js_dir().join("examples/textures/sintel.mp4")
}

fn pano() -> PathBuf {
    three_js_dir().join("examples/textures/pano.webm")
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

/// The checksums `ffmpeg` gives a stream's frames.
fn checksums(name: &str) -> Vec<u32> {
    std::fs::read_to_string(fixture(name))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| u32::from_str_radix(line.rsplit("0x").next().unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn every_frame_is_the_one_ffmpeg_decodes() {
    let expected = checksums("sintel.framecrc");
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

/// A high-definition stream, which takes the other matrix, whose pixels are not
/// square: 1920 of them are shown 2160 wide.
#[test]
fn the_panorama_has_chromes_colours_and_shape() {
    pin_time(Some(0.0));
    let mut video = Video::load(pano()).unwrap();
    assert_eq!((video.video_width(), video.video_height()), (2160, 1080));
    assert_eq!(video.duration(), 7.6);
    let frame = video.current_frame().unwrap();
    assert_eq!(frame.timestamp(), 40_000.0);
    assert_eq!(
        (frame.display_width(), frame.display_height()),
        (2160, 1080)
    );
    let rgba = frame.to_rgba();

    let chrome = three_rs::TextureLoader::new()
        .load(fixture("pano_0s.png"))
        .unwrap();
    assert_eq!(chrome.size(), (2160, 64));
    let mut off = [0usize; 256];
    let rows = &rgba[500 * 2160 * 4..][..64 * 2160 * 4];
    for (&a, &b) in rows.iter().zip(chrome.borrow().data.as_ref().unwrap()) {
        off[a.abs_diff(b) as usize] += 1;
    }
    println!("channels off by 0, 1, 2: {:?}", &off[..3]);
    // More round the other way than in `sintel`: these are interpolated twice.
    assert_eq!(off[2..].iter().sum::<usize>(), 0);
    assert!(off[1] * 20 < rows.len(), "{} are off by one", off[1]);
}

/// A frame that is only there to be predicted from leaves the one before it on
/// show, and `VideoDecoder` gives nothing out for it.
#[test]
fn a_hidden_vp8_frame_is_not_shown() {
    let path = fixture("vp8_profile0.webm");
    let file = std::fs::read(&path).unwrap();
    let frames = webm::frames(&file).unwrap();
    let mut decoder = VideoDecoder::new();
    let config = VideoDecoderConfig {
        codec: "vp8".into(),
        coded_width: 182,
        coded_height: 134,
        description: Vec::new(),
    };
    decoder.configure(&config).unwrap();
    for (data, key) in &frames {
        decoder.decode(EncodedVideoChunk {
            key: *key,
            timestamp: 0.0,
            duration: 0.0,
            data: data.to_vec(),
        });
    }
    let mut last = None;
    let mut count = 0;
    while let Some(frame) = decoder.next_frame() {
        last = Some(frame.unwrap());
        count += 1;
    }
    assert_eq!(count, checksums("vp8_profile0.framecrc").len());

    pin_time(Some(0.0));
    let mut video = Video::load(path).unwrap();
    video.set_current_time(video.duration());
    let shown = video.current_frame().unwrap();
    assert_eq!(shown.to_rgba(), last.unwrap().to_rgba());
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

/// The panorama's 189 frames, or in a debug build, which takes a second over
/// each, the first few from both key frames.
#[test]
fn every_vp8_frame_is_the_one_ffmpeg_decodes() {
    let expected = checksums("pano.framecrc");
    let file = std::fs::read(pano()).unwrap();
    let frames = webm::frames(&file).unwrap();
    assert_eq!((expected.len(), frames.len()), (189, 189));

    let keys: Vec<usize> = (0..frames.len()).filter(|&i| frames[i].1).collect();
    assert_eq!(keys.len(), 2);
    std::thread::scope(|scope| {
        for (run, &start) in keys.iter().enumerate() {
            let mut end = keys.get(run + 1).copied().unwrap_or(frames.len());
            if cfg!(debug_assertions) {
                end = start + 8;
            }
            let (frames, expected) = (&frames, &expected);
            scope.spawn(move || {
                let mut decoder = vp8::Decoder::new();
                for i in start..end {
                    let image = decoder
                        .decode(frames[i].0)
                        .unwrap_or_else(|error| panic!("frame {i}: {error}"))
                        .unwrap_or_else(|| panic!("frame {i} is hidden"));
                    assert_eq!((image.width, image.height), (1920, 1080));
                    let actual = framecrc([&image.y, &image.u, &image.v]);
                    assert_eq!(actual, expected[i], "frame {i}");
                }
            });
        }
    });
}

/// What the panorama has none of: the other three bitstream versions, with
/// their bilinear and whole-pixel prediction and simple loop filter, hidden
/// reference frames, several token partitions, and a size that is not a whole
/// number of macroblocks. libvpx made these streams and their checksums.
#[test]
fn every_vp8_profile_decodes_as_libvpx_does() {
    for profile in 0..4 {
        let expected = checksums(&format!("vp8_profile{profile}.framecrc"));
        let file = std::fs::read(fixture(&format!("vp8_profile{profile}.webm"))).unwrap();
        let frames = webm::frames(&file).unwrap();
        let mut decoder = vp8::Decoder::new();
        let mut shown = Vec::new();
        for (i, (data, _)) in frames.iter().enumerate() {
            let version = data[0] >> 1 & 7;
            assert_eq!(version, profile, "profile {profile} frame {i}");
            let image = decoder.decode(data).unwrap();
            shown.extend(image.map(|image| framecrc([&image.y, &image.u, &image.v])));
        }
        println!("profile {profile}: {} hidden", frames.len() - shown.len());
        assert!(frames.len() > shown.len(), "profile {profile}");
        assert_eq!(shown.len(), expected.len(), "profile {profile}");
        for (i, (actual, expected)) in shown.iter().zip(&expected).enumerate() {
            assert_eq!(actual, expected, "profile {profile} frame {i}");
        }
    }
}

/// Nor for VP8, or for the WebM around it.
#[test]
fn damaged_webm_does_not_panic() {
    let mut random = three_rs::testing::DeterministicRandom::new();
    let mut pick = |len: usize| (random.next() * len as f64) as usize;
    for round in 0..80 {
        let mut file = std::fs::read(fixture(&format!("vp8_profile{}.webm", round % 4))).unwrap();
        // Half the rounds damage the headers.
        let span = if round % 8 < 4 { 600 } else { file.len() };
        for _ in 0..1 + round / 4 {
            let at = pick(span);
            file[at] = pick(256) as u8;
        }
        if round % 3 == 0 {
            file.truncate(pick(file.len()));
        }
        let Ok(frames) = webm::frames(&file) else {
            continue;
        };
        let mut decoder = vp8::Decoder::new();
        for (data, _) in frames {
            // A damaged size would only make this slow.
            if data.len() > 10 && data[0] & 1 == 0 && (data[7] > 1 || data[9] > 1) {
                continue;
            }
            let _ = decoder.decode(data);
        }
    }
}
