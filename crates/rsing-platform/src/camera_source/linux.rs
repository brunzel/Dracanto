//! Cameras of Linux: Video4Linux, without a further library.

use std::io;
use std::path::Path;
use std::time::Duration;

use v4l::buffer::Type;
use v4l::frameinterval::FrameIntervalEnum;
use v4l::framesize::FrameSizeEnum;
use v4l::io::traits::{CaptureStream, Stream as _};
use v4l::prelude::MmapStream;
use v4l::video::capture::Parameters;
use v4l::video::Capture;
use v4l::{Format, FourCC, Fraction};

use super::buffers::{Buffers, Reader};
use super::{refused, TRIES, WAIT};
use crate::camera::{CameraState, Layout, Opening, RawFrame};
use crate::camera_format::{ranked, rate, Offer, USUAL_RATE};

const CODES: [(&[u8; 4], Layout); 3] = [
    (b"YUYV", Layout::Yuyv),
    (b"NV12", Layout::Nv12),
    (b"MJPG", Layout::Jpeg),
];

/// The system asks nobody: the rights of the device file decide.
pub(super) fn permission(_opening: &Opening) -> Result<(), CameraState> {
    Ok(())
}

pub(super) fn find() -> Result<Vec<super::Device>, String> {
    Ok(find_in(Path::new("/sys/class/video4linux")))
}

/// Every camera has a folder `videoN` for its pictures and further ones for its
/// metadata; the first has the index 0.
fn find_in(folder: &Path) -> Vec<super::Device> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<(u32, String)> = entries
        .filter_map(|entry| {
            let node = entry.file_name().into_string().ok()?;
            let number = node.strip_prefix("video")?.parse().ok()?;
            let read = |file| std::fs::read_to_string(entry.path().join(file)).ok();
            let index = read("index");
            if index.is_some_and(|index| index.trim() != "0") {
                return None;
            }
            Some((number, read("name").unwrap_or(node)))
        })
        .collect();
    found.sort();
    let device = |(number, name): (u32, String)| super::Device {
        name: name.trim().into(),
        id: number.to_string(),
    };
    found.into_iter().map(device).collect()
}

pub(super) struct Device {
    reader: Reader<Stream>,
    format: Format,
    layout: Layout,
}

pub(super) fn open(id: &str, size: (u32, u32)) -> Result<Device, CameraState> {
    let number = id.parse().map_err(|_| CameraState::Missing)?;
    let device = v4l::Device::new(number).map_err(refused)?;
    let set = ranked(offers(&device, size), size)
        .into_iter()
        .take(TRIES)
        .find_map(|(offer, (code, interval))| {
            let wanted = Format::new(offer.width, offer.height, code);
            let format = device.set_format(&wanted).ok()?;
            if let Some(interval) = interval {
                // Not every driver has a rate to set.
                let _ = device.set_params(&Parameters::new(interval));
            }
            known(format)
        });
    // Without a list the format stays that the driver has.
    let (format, layout) = match set {
        Some(set) => set,
        None => known(device.format().map_err(refused)?)
            .ok_or_else(|| refused("the camera has no usable format"))?,
    };
    let reader = Reader::new(Stream::start(&device).map_err(refused)?);
    Ok(Device {
        reader,
        format,
        layout,
    })
}

fn known(format: Format) -> Option<(Format, Layout)> {
    let (_, layout) = CODES
        .into_iter()
        .find(|(code, _)| format.fourcc == FourCC::new(code))?;
    Some((format, layout))
}

/// Everything that the camera says it can do, with the code of the format and the
/// time between two pictures.
fn offers(device: &v4l::Device, wanted: (u32, u32)) -> Vec<(Offer, (FourCC, Option<Fraction>))> {
    let mut offers = Vec::new();
    for (code, layout) in CODES {
        let code = FourCC::new(code);
        for size in device.enum_framesizes(code).unwrap_or_default() {
            let (width, height) = match size.size {
                FrameSizeEnum::Discrete(size) => (size.width, size.height),
                FrameSizeEnum::Stepwise(all) => (
                    nearest(wanted.0, (all.min_width, all.max_width), all.step_width),
                    nearest(wanted.1, (all.min_height, all.max_height), all.step_height),
                ),
            };
            let mut push = |interval: Option<Fraction>| {
                // A rate is the interval upside down.
                let rate = interval.map_or(USUAL_RATE, |i| rate(i.denominator, i.numerator));
                let offer = Offer {
                    width,
                    height,
                    layout,
                    rate,
                };
                offers.push((offer, (code, interval)));
            };
            let intervals = device.enum_frameintervals(code, width, height);
            let intervals = intervals.unwrap_or_default();
            if intervals.is_empty() {
                push(None);
            }
            for interval in intervals {
                push(Some(match interval.interval {
                    FrameIntervalEnum::Discrete(interval) => interval,
                    FrameIntervalEnum::Stepwise(all) => usual_interval(all.min, all.max),
                }));
            }
        }
    }
    offers
}

/// The value next to `wanted` that is a whole number of steps above the least.
fn nearest(wanted: u32, (min, max): (u32, u32), step: u32) -> u32 {
    let wanted = wanted.clamp(min, max.max(min));
    wanted - (wanted - min) % step.max(1)
}

/// 1/30 second, or the nearest that the camera can do.
fn usual_interval(min: Fraction, max: Fraction) -> Fraction {
    let rate = |interval: Fraction| rate(interval.denominator, interval.numerator);
    if USUAL_RATE > rate(min) {
        min
    } else if USUAL_RATE < rate(max) {
        max
    } else {
        Fraction::new(1, 30)
    }
}

/// The running stream. Dropping it stops the camera.
struct Stream(MmapStream<'static>);

impl Stream {
    fn start(device: &v4l::Device) -> io::Result<Self> {
        let mut stream = MmapStream::new(device, Type::VideoCapture)?;
        // Taking a buffer also waits; `ready` was asked before.
        stream.set_timeout(WAIT);
        CaptureStream::queue(&mut stream, 0)?;
        // How many buffers there are is known only to the driver.
        let mut next = 1;
        while next < 32 && CaptureStream::queue(&mut stream, next).is_ok() {
            next += 1;
        }
        stream.start()?;
        Ok(Self(stream))
    }
}

impl Buffers for Stream {
    fn ready(&mut self, wait: Duration) -> io::Result<bool> {
        const PICTURE: i16 = 1; // POLLIN
        Ok(self.0.handle().poll(PICTURE, wait.as_millis() as i32)? > 0)
    }

    fn take(&mut self) -> io::Result<()> {
        CaptureStream::dequeue(&mut self.0).map(|_| ())
    }

    fn exchange(&mut self) -> io::Result<Vec<u8>> {
        let (data, _) = CaptureStream::next(&mut self.0)?;
        Ok(data.to_vec())
    }
}

impl Device {
    pub(super) fn next(&mut self) -> Result<Option<RawFrame>, CameraState> {
        let data = self.reader.next(WAIT).map_err(|error| {
            refused(error);
            CameraState::Lost
        })?;
        // A torn picture is skipped; the next one follows at once.
        let (width, height) = (self.format.width, self.format.height);
        Ok(data.and_then(|data| RawFrame::new(width, height, self.layout, data)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_nodes_and_other_files_are_no_cameras() {
        let root = std::env::temp_dir().join(format!("rsing-v4l-{}", std::process::id()));
        for (node, index, name) in [
            ("video10", Some("0\n"), Some("Stage\n")),
            ("video2", Some("0\n"), Some("Desk\n")),
            ("video3", Some("1\n"), Some("Desk\n")),
            ("video4", None, None),
            ("v4l-subdev0", Some("0\n"), Some("Sensor\n")),
            ("video-dec", Some("0\n"), Some("Decoder\n")),
        ] {
            let folder = root.join(node);
            std::fs::create_dir_all(&folder).unwrap();
            for (file, content) in [("index", index), ("name", name)] {
                if let Some(content) = content {
                    std::fs::write(folder.join(file), content).unwrap();
                }
            }
        }
        let found: Vec<_> = find_in(&root)
            .into_iter()
            .map(|device| (device.id, device.name))
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        let expected = [("2", "Desk"), ("4", "video4"), ("10", "Stage")];
        assert_eq!(found, expected.map(|(id, name)| (id.into(), name.into())));
        assert!(find_in(&root).is_empty());
    }

    #[test]
    fn ranges_of_sizes_and_rates_give_the_nearest_value() {
        assert_eq!(nearest(1280, (160, 1920), 16), 1280);
        assert_eq!(nearest(1280, (160, 1000), 16), 992);
        assert_eq!(nearest(100, (160, 1000), 16), 160);
        assert_eq!(nearest(1280, (160, 1920), 0), 1280);
        let usual = |min: (u32, u32), max: (u32, u32)| {
            let found = usual_interval(Fraction::new(min.0, min.1), Fraction::new(max.0, max.1));
            (found.numerator, found.denominator)
        };
        assert_eq!(usual((1, 60), (1, 1)), (1, 30));
        assert_eq!(usual((1, 15), (1, 1)), (1, 15));
        assert_eq!(usual((1, 120), (1, 60)), (1, 60));
        assert_eq!(usual((1001, 30_000), (1, 1)), (1001, 30_000));
    }

    #[test]
    fn only_known_formats_are_used() {
        let format = |code| Format::new(640, 480, FourCC::new(code));
        assert_eq!(known(format(b"MJPG")).unwrap().1, Layout::Jpeg);
        assert!(known(format(b"H264")).is_none());
    }
}
