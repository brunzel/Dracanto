//! One decoded video frame: native YUV planes, ready for GPU upload.

/// YUV->RGB matrix of a video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorMatrix {
    /// SD video.
    Bt601,
    /// HD video.
    #[default]
    Bt709,
    /// UHD video (non-constant luminance).
    Bt2020,
}

impl ColorMatrix {
    /// Usual matrix for files that do not state one: HD sizes use BT.709,
    /// smaller ones BT.601 (the convention of common players).
    pub fn guess(width: u32, height: u32) -> Self {
        if width >= 1280 || height > 576 {
            ColorMatrix::Bt709
        } else {
            ColorMatrix::Bt601
        }
    }

    /// Luma weights of red and blue.
    fn weights(self) -> (f32, f32) {
        match self {
            ColorMatrix::Bt601 => (0.299, 0.114),
            ColorMatrix::Bt709 => (0.2126, 0.0722),
            ColorMatrix::Bt2020 => (0.2627, 0.0593),
        }
    }
}

/// How many chroma samples a frame has, and where they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chroma {
    /// One sample for four pixels (4:2:0), the format of videos.
    #[default]
    Quarter,
    /// One sample for two pixels beside each other (4:2:2), in planes.
    Half,
    /// 4:2:2 as `Y U Y V` in the only plane, as cameras deliver it. Rows are
    /// `row_bytes` apart, a multiple of four.
    Packed { row_bytes: u32 },
}

/// Decoded video frame.
///
/// Two representations:
/// - **CPU planes**: `planes` holds tightly packed data (no stride) —
///   NV12: `[Y, interleaved UV]` (`nv12 = true`), YUV420P: `[Y, Cb, Cr]`.
///   Cameras also use the other layouts of [`Chroma`].
/// - **Zero-copy (macOS, VideoToolbox)**: `cv_pixel_buffer` holds a
///   retained CVPixelBuffer pointer; `planes` is empty. The buffer is
///   released when the frame is dropped.
#[derive(Debug)]
pub struct VideoFrame {
    /// Presentation timestamp in milliseconds.
    pub ts_ms: f64,
    pub width: u32,
    pub height: u32,
    pub nv12: bool,
    pub chroma: Chroma,
    pub planes: Vec<Vec<u8>>,
    /// Retained CVPixelBuffer (macOS VideoToolbox zero-copy path), 0 = none.
    pub cv_pixel_buffer: usize,
    pub matrix: ColorMatrix,
    /// Samples use 0-255 instead of the usual limited range (Y 16-235).
    pub full_range: bool,
    /// Width of one pixel relative to its height (1.0 = square pixels).
    pub pixel_aspect: f32,
    /// Drawn with left and right swapped.
    pub mirrored: bool,
}

impl Default for VideoFrame {
    fn default() -> Self {
        VideoFrame {
            ts_ms: 0.0,
            width: 0,
            height: 0,
            nv12: false,
            chroma: Chroma::default(),
            planes: Vec::new(),
            cv_pixel_buffer: 0,
            matrix: ColorMatrix::default(),
            full_range: false,
            pixel_aspect: 1.0,
            mirrored: false,
        }
    }
}

/// Size of a 4:2:0 chroma plane along one axis. Odd luma sizes round up, as
/// FFmpeg and swscale do; rounding down loses the last row and column.
pub fn chroma_size(luma: u32) -> u32 {
    luma.div_ceil(2)
}

#[cfg(target_os = "macos")]
mod cv {
    use std::ffi::c_void;

    #[link(name = "CoreVideo", kind = "framework")]
    extern "C" {
        pub fn CVPixelBufferRetain(buffer: *mut c_void) -> *mut c_void;
        pub fn CVPixelBufferRelease(buffer: *mut c_void);
        fn CVPixelBufferGetPixelFormatType(buffer: *mut c_void) -> u32;
        fn CVPixelBufferGetPlaneCount(buffer: *mut c_void) -> usize;
        fn CVPixelBufferGetWidthOfPlane(buffer: *mut c_void, plane: usize) -> usize;
        fn CVPixelBufferGetHeightOfPlane(buffer: *mut c_void, plane: usize) -> usize;
        fn CVPixelBufferGetBytesPerRowOfPlane(buffer: *mut c_void, plane: usize) -> usize;
        fn CVPixelBufferGetBaseAddressOfPlane(buffer: *mut c_void, plane: usize) -> *const u8;
        fn CVPixelBufferLockBaseAddress(buffer: *mut c_void, flags: u64) -> i32;
        fn CVPixelBufferUnlockBaseAddress(buffer: *mut c_void, flags: u64) -> i32;
    }

    const READ_ONLY: u64 = 1;

    /// 8-bit NV12 in exactly the given size: what the renderer can import.
    /// Other formats (10 bit) and cropped pictures take the copying path.
    ///
    /// # Safety
    /// `buffer` must be null or a valid CVPixelBuffer.
    pub unsafe fn is_importable(buffer: *mut c_void, width: u32, height: u32) -> bool {
        let size = |plane| {
            (
                CVPixelBufferGetWidthOfPlane(buffer, plane),
                CVPixelBufferGetHeightOfPlane(buffer, plane),
            )
        };
        let chroma = |luma| super::chroma_size(luma) as usize;
        !buffer.is_null()
            && [*b"420v", *b"420f"]
                .map(u32::from_be_bytes)
                .contains(&CVPixelBufferGetPixelFormatType(buffer))
            && CVPixelBufferGetPlaneCount(buffer) == 2
            && size(0) == (width as usize, height as usize)
            && size(1) == (chroma(width), chroma(height))
    }

    /// Tightly packed copy of `plane` with `rows` rows of `row_bytes`.
    ///
    /// # Safety
    /// `buffer` must be a valid CVPixelBuffer with a plane of that size.
    pub unsafe fn copy_plane(
        buffer: *mut c_void,
        plane: usize,
        row_bytes: usize,
        rows: usize,
    ) -> Option<Vec<u8>> {
        if CVPixelBufferLockBaseAddress(buffer, READ_ONLY) != 0 {
            return None;
        }
        let base = CVPixelBufferGetBaseAddressOfPlane(buffer, plane);
        let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane);
        let copy = (!base.is_null() && stride >= row_bytes).then(|| {
            let mut out = Vec::with_capacity(row_bytes * rows);
            for row in 0..rows {
                out.extend_from_slice(std::slice::from_raw_parts(
                    base.add(row * stride),
                    row_bytes,
                ));
            }
            out
        });
        CVPixelBufferUnlockBaseAddress(buffer, READ_ONLY);
        copy
    }
}

impl VideoFrame {
    pub fn luma_row_bytes(&self) -> usize {
        self.width as usize
    }

    pub fn chroma_row_bytes(&self) -> usize {
        if self.nv12 {
            chroma_size(self.width) as usize * 2 // U,V interleaved
        } else {
            chroma_size(self.width) as usize
        }
    }

    pub fn chroma_height(&self) -> usize {
        match self.chroma {
            Chroma::Quarter => chroma_size(self.height) as usize,
            Chroma::Half | Chroma::Packed { .. } => self.height as usize,
        }
    }

    /// Size in square pixels, i.e. the shape the picture is meant to have.
    pub fn display_size(&self) -> (f32, f32) {
        (self.width as f32 * self.pixel_aspect, self.height as f32)
    }

    /// Conversion factors for the shader, for samples normalized to 0-1:
    /// `[[y offset, y scale, r per v, g per u], [g per v, b per u, 0, 0]]`.
    pub fn color_factors(&self) -> [[f32; 4]; 2] {
        let (kr, kb) = self.matrix.weights();
        let kg = 1.0 - kr - kb;
        let (offset, y, c) = if self.full_range {
            (0.0, 1.0, 1.0)
        } else {
            (16.0 / 255.0, 255.0 / 219.0, 255.0 / 224.0)
        };
        let (r_v, b_u) = (2.0 * (1.0 - kr), 2.0 * (1.0 - kb));
        [
            [offset, y, r_v * c, -b_u * kb / kg * c],
            [-r_v * kr / kg * c, b_u * c, 0.0, 0.0],
        ]
    }

    /// Byte footprint (used by the sliding-window budget). Zero-copy frames
    /// hold an NV12 picture in memory shared with the GPU and count the same.
    pub fn byte_size(&self) -> usize {
        if self.is_zero_copy() {
            self.luma_row_bytes() * self.height as usize
                + self.chroma_row_bytes() * self.chroma_height()
        } else {
            self.planes.iter().map(|p| p.len()).sum()
        }
    }

    /// Zero-copy frame around a decoder's CVPixelBuffer, which it retains.
    /// `None` when the renderer could not import this buffer.
    ///
    /// # Safety
    /// `buffer` must be null or a valid CVPixelBuffer.
    #[cfg(target_os = "macos")]
    pub unsafe fn from_pixel_buffer(
        buffer: *mut std::ffi::c_void,
        width: u32,
        height: u32,
    ) -> Option<Self> {
        if !cv::is_importable(buffer, width, height) {
            return None;
        }
        cv::CVPixelBufferRetain(buffer);
        Some(VideoFrame {
            width,
            height,
            nv12: true,
            planes: Vec::new(),
            cv_pixel_buffer: buffer as usize,
            ..Default::default()
        })
    }

    /// The same picture with CPU planes, for renderers that cannot import it.
    #[cfg(target_os = "macos")]
    pub fn to_cpu_planes(&self) -> Option<Self> {
        if !self.is_zero_copy() {
            return Some(self.clone());
        }
        let buffer = self.cv_pixel_buffer as *mut std::ffi::c_void;
        // SAFETY: the frame retains the buffer, and `from_pixel_buffer`
        // checked its format and plane sizes.
        let planes = unsafe {
            vec![
                cv::copy_plane(buffer, 0, self.luma_row_bytes(), self.height as usize)?,
                cv::copy_plane(buffer, 1, self.chroma_row_bytes(), self.chroma_height())?,
            ]
        };
        Some(VideoFrame {
            ts_ms: self.ts_ms,
            width: self.width,
            height: self.height,
            nv12: true,
            chroma: self.chroma,
            planes,
            cv_pixel_buffer: 0,
            matrix: self.matrix,
            full_range: self.full_range,
            pixel_aspect: self.pixel_aspect,
            mirrored: self.mirrored,
        })
    }

    pub fn is_zero_copy(&self) -> bool {
        self.cv_pixel_buffer != 0
    }
}

impl Drop for VideoFrame {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        if self.cv_pixel_buffer != 0 {
            unsafe { cv::CVPixelBufferRelease(self.cv_pixel_buffer as *mut std::ffi::c_void) };
        }
    }
}

impl Clone for VideoFrame {
    fn clone(&self) -> Self {
        #[cfg(target_os = "macos")]
        if self.cv_pixel_buffer != 0 {
            unsafe { cv::CVPixelBufferRetain(self.cv_pixel_buffer as *mut std::ffi::c_void) };
        }
        VideoFrame {
            ts_ms: self.ts_ms,
            width: self.width,
            height: self.height,
            nv12: self.nv12,
            chroma: self.chroma,
            planes: self.planes.clone(),
            cv_pixel_buffer: self.cv_pixel_buffer,
            matrix: self.matrix,
            full_range: self.full_range,
            pixel_aspect: self.pixel_aspect,
            mirrored: self.mirrored,
        }
    }
}
