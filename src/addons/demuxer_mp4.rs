//! Port of `three.js/examples/jsm/libs/demuxer_mp4.js`: the first video track
//! of an MP4 file, as the objects a [`VideoDecoder`] takes.
//!
//! Upstream reads the box structure with `mp4box`, streaming; the port has its
//! own reader and the whole file at hand, so everything is called back before
//! [`MP4Demuxer::new`] returns.
//!
//! [`VideoDecoder`]: crate::media::VideoDecoder

use std::path::Path;

use crate::media::{mp4, EncodedVideoChunk, VideoDecoderConfig};
use crate::Error;

/// `MP4Demuxer`.
pub struct MP4Demuxer;

impl MP4Demuxer {
    /// `new MP4Demuxer( uri, { onConfig, onChunk, setStatus } )`: `on_config`
    /// once, then `on_chunk` for every sample in decoding order, with
    /// `set_status( kind, status )` along the way and `( "fetch", "Done" )`
    /// last.
    #[allow(clippy::new_ret_no_self)] // upstream's constructor is the whole API
    pub fn new(
        uri: impl AsRef<Path>,
        mut on_config: impl FnMut(VideoDecoderConfig),
        mut on_chunk: impl FnMut(EncodedVideoChunk),
        mut set_status: impl FnMut(&str, &str),
    ) -> Result<(), Error> {
        let uri = uri.as_ref();
        let file = crate::io::read(uri)?;
        let megabytes = file.len() as f64 / (1024.0 * 1024.0);
        set_status("fetch", &format!("{megabytes:.1} MiB"));

        let track = mp4::parse(&file).map_err(|reason| Error::image(uri, reason))?;
        set_status("demux", "Ready");
        on_config(VideoDecoderConfig {
            codec: track.codec,
            coded_height: track.height,
            coded_width: track.width,
            description: track.description,
        });

        let microseconds = |ticks: f64| 1e6 * ticks / f64::from(track.timescale);
        for sample in track.samples {
            on_chunk(EncodedVideoChunk {
                key: sample.is_sync,
                timestamp: microseconds(sample.cts as f64),
                duration: microseconds(f64::from(sample.duration)),
                data: file[sample.range].to_vec(),
            });
        }
        set_status("fetch", "Done");
        Ok(())
    }
}
