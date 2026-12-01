//! Isolated libass FFI. Declarations follow the public libass C ABI in ass/ass.h:
//! <https://github.com/libass/libass/blob/master/libass/ass.h>
//! Handles are uniquely owned and destroyed renderer -> track -> library.
use crate::{invalid, SubtitleSource};
use rlc_core::Result;
use std::{
    ffi::{c_char, c_int, c_void, CString},
    marker::PhantomData,
    ptr::{self, NonNull},
    rc::Rc,
};
#[repr(C)]
struct AssImage {
    w: c_int,
    h: c_int,
    stride: c_int,
    bitmap: *mut u8,
    color: u32,
    dst_x: c_int,
    dst_y: c_int,
    next: *mut AssImage,
    kind: c_int,
}
#[link(name = "ass")]
extern "C" {
    fn ass_library_version() -> c_int;
    fn ass_library_init() -> *mut c_void;
    fn ass_library_done(library: *mut c_void);
    fn ass_renderer_init(library: *mut c_void) -> *mut c_void;
    fn ass_renderer_done(renderer: *mut c_void);
    fn ass_new_track(library: *mut c_void) -> *mut c_void;
    fn ass_free_track(track: *mut c_void);
    fn ass_read_memory(
        library: *mut c_void,
        data: *mut c_char,
        len: usize,
        codepage: *mut c_char,
    ) -> *mut c_void;
    fn ass_process_codec_private(track: *mut c_void, data: *mut c_char, len: c_int);
    fn ass_process_chunk(
        track: *mut c_void,
        data: *const c_char,
        len: c_int,
        start: i64,
        duration: i64,
    );
    fn ass_add_font(library: *mut c_void, name: *const c_char, data: *const c_char, len: c_int);
    fn ass_set_cache_limits(renderer: *mut c_void, glyph_max: c_int, bitmap_max_mb: c_int);
    fn ass_set_frame_size(renderer: *mut c_void, width: c_int, height: c_int);
    fn ass_set_storage_size(renderer: *mut c_void, width: c_int, height: c_int);
    fn ass_set_fonts(
        renderer: *mut c_void,
        font: *const c_char,
        family: *const c_char,
        provider: c_int,
        config: *const c_char,
        update: c_int,
    );
    fn ass_render_frame(
        renderer: *mut c_void,
        track: *mut c_void,
        now: i64,
        changed: *mut c_int,
    ) -> *mut AssImage;
}
pub struct Bitmap {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}
pub enum RenderUpdate {
    Unchanged,
    Clear,
    Bitmap(Bitmap),
}
pub struct AssRenderer {
    library: NonNull<c_void>,
    renderer: NonNull<c_void>,
    track: Option<NonNull<c_void>>,
    dimensions: (u32, u32),
    _thread_local: PhantomData<Rc<()>>,
}
impl AssRenderer {
    pub fn new(source: SubtitleSource) -> Result<Self> {
        // SAFETY: constructors take no borrowed storage. Every successful handle
        // is owned here; error paths release it and Drop runs in dependency order.
        unsafe {
            // 0.17.5 fixes GHSA-5gf7-wjfm-vmvm and GHSA-pjjp-65r7-ppgm.
            if ass_library_version() < 0x01705000 {
                return Err(invalid(
                    "libass >= 0.17.5 is required for subtitle security fixes",
                ));
            }
            source.validate()?;
            let library = NonNull::new(ass_library_init())
                .ok_or_else(|| invalid("libass initialization failed"))?;
            let Some(renderer) = NonNull::new(ass_renderer_init(library.as_ptr())) else {
                ass_library_done(library.as_ptr());
                return Err(invalid("libass renderer initialization failed"));
            };
            ass_set_cache_limits(renderer.as_ptr(), 2048, 32);
            let mut owner = Self {
                library,
                renderer,
                track: None,
                dimensions: (0, 0),
                _thread_local: PhantomData,
            };
            let track = match source {
                SubtitleSource::Document(mut data) => ass_read_memory(
                    library.as_ptr(),
                    data.as_mut_ptr().cast(),
                    data.len(),
                    ptr::null_mut(),
                ),
                SubtitleSource::Chunks {
                    mut header,
                    events,
                    fonts,
                } => {
                    let track = ass_new_track(library.as_ptr());
                    if track.is_null() {
                        return Err(invalid("libass track initialization failed"));
                    }
                    owner.track = NonNull::new(track);
                    ass_process_codec_private(
                        track,
                        header.as_mut_ptr().cast(),
                        i32::try_from(header.len()).map_err(|_| invalid("ASS header too large"))?,
                    );
                    for event in events {
                        ass_process_chunk(
                            track,
                            event.data.as_ptr().cast(),
                            i32::try_from(event.data.len())
                                .map_err(|_| invalid("ASS event too large"))?,
                            event.start_ms,
                            event.duration_ms,
                        );
                    }
                    for (name, data) in fonts {
                        let name =
                            CString::new(name).map_err(|_| invalid("font name contains NUL"))?;
                        ass_add_font(
                            library.as_ptr(),
                            name.as_ptr(),
                            data.as_ptr().cast(),
                            i32::try_from(data.len()).map_err(|_| invalid("font too large"))?,
                        );
                    }
                    track
                }
            };
            owner.track =
                Some(NonNull::new(track).ok_or_else(|| invalid("invalid ASS/SSA document"))?);
            let family = CString::new("DejaVu Sans").expect("literal has no NUL");
            // libass copies input buffers during the above calls. Auto font provider
            // is the stable enum value 1 in the public ABI; no borrowed strings escape.
            ass_set_fonts(
                renderer.as_ptr(),
                ptr::null(),
                family.as_ptr(),
                1,
                ptr::null(),
                1,
            );
            Ok(owner)
        }
    }
    pub fn render(&mut self, position_us: i64, width: u32, height: u32) -> Result<RenderUpdate> {
        if width == 0 || height == 0 || width > 8192 || height > 8192 {
            return Err(invalid("invalid subtitle viewport"));
        }
        let resized = self.dimensions != (width, height);
        self.dimensions = (width, height);
        // SAFETY: all handles remain live and unique to this event-loop thread.
        // libass image storage is read only until the next render call; we copy
        // visible pixels here, row by row, without reading unallocated row padding.
        unsafe {
            ass_set_frame_size(self.renderer.as_ptr(), width as i32, height as i32);
            ass_set_storage_size(self.renderer.as_ptr(), width as i32, height as i32);
            let mut changed = 0;
            let mut image = ass_render_frame(
                self.renderer.as_ptr(),
                self.track.expect("initialized track").as_ptr(),
                position_us / 1000,
                &mut changed,
            );
            if changed == 0 && !resized {
                return Ok(RenderUpdate::Unchanged);
            }
            if image.is_null() {
                return Ok(RenderUpdate::Clear);
            }
            let mut layers = Vec::new();
            let (mut left, mut top, mut right, mut bottom) = (width as i32, height as i32, 0, 0);
            let mut nodes = 0;
            while !image.is_null() {
                nodes += 1;
                if nodes > 4096 {
                    return Err(invalid("too many subtitle raster layers"));
                }
                let node = &*image;
                if node.w > 0 && node.h > 0 {
                    if node.bitmap.is_null()
                        || node.stride < node.w
                        || node.w > 16384
                        || node.h > 16384
                    {
                        return Err(invalid("invalid libass image"));
                    }
                    left = left.min(node.dst_x.max(0));
                    top = top.min(node.dst_y.max(0));
                    right = right.max(node.dst_x.saturating_add(node.w).min(width as i32));
                    bottom = bottom.max(node.dst_y.saturating_add(node.h).min(height as i32));
                    layers.push(image);
                }
                image = node.next;
            }
            if right <= left || bottom <= top {
                return Ok(RenderUpdate::Clear);
            }
            let (w, h) = ((right - left) as usize, (bottom - top) as usize);
            if w * h > 17_000_000 {
                return Err(invalid("subtitle raster exceeds memory budget"));
            }
            let mut rgba = vec![0u8; w * h * 4];
            for layer in layers {
                let node = &*layer;
                let rgb = [
                    (node.color >> 24) & 255,
                    (node.color >> 16) & 255,
                    (node.color >> 8) & 255,
                ];
                let opacity = 255 - (node.color & 255);
                for row in 0..node.h {
                    let y = i64::from(node.dst_y) + i64::from(row);
                    if y < i64::from(top) || y >= i64::from(bottom) {
                        continue;
                    }
                    let source = std::slice::from_raw_parts(
                        node.bitmap.add(row as usize * node.stride as usize),
                        node.w as usize,
                    );
                    for (col, &mask) in source.iter().enumerate() {
                        let x = i64::from(node.dst_x) + col as i64;
                        if x < i64::from(left) || x >= i64::from(right) {
                            continue;
                        }
                        let alpha = u32::from(mask) * opacity / 255;
                        let dst = &mut rgba[((y - i64::from(top)) as usize * w
                            + (x - i64::from(left)) as usize)
                            * 4..][..4];
                        for c in 0..3 {
                            dst[c] = (rgb[c] * alpha / 255
                                + u32::from(dst[c]) * (255 - alpha) / 255)
                                .min(255) as u8;
                        }
                        dst[3] = (alpha + u32::from(dst[3]) * (255 - alpha) / 255).min(255) as u8;
                    }
                }
            }
            Ok(RenderUpdate::Bitmap(Bitmap {
                x: left,
                y: top,
                width: w,
                height: h,
                rgba,
            }))
        }
    }
}
impl Drop for AssRenderer {
    fn drop(&mut self) {
        // SAFETY: uniquely owned handles; dependent renderer and track are released
        // before their library. Option handles partial initialization on error.
        unsafe {
            ass_renderer_done(self.renderer.as_ptr());
            if let Some(track) = self.track.take() {
                ass_free_track(track.as_ptr());
            }
            ass_library_done(self.library.as_ptr());
        }
    }
}

#[cfg(test)]
mod abi_tests {
    use super::*;
    #[test]
    fn native_library_meets_security_floor() {
        // SAFETY: the version query takes no arguments and returns a value.
        assert!(unsafe { ass_library_version() } >= 0x01705000);
    }
    #[test]
    fn image_layout_matches_native_header() {
        use std::mem::{align_of, offset_of, size_of};
        use std::process::Command;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/abi")
            .join(std::process::id().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("ass_layout.c");
        let binary = dir.join(format!("ass_layout{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(
            &source,
            r#"
#include <stddef.h>
#include <stdio.h>
#include <ass/ass.h>
#if LIBASS_VERSION < 0x01705000
#error libass_0_17_5_or_newer_required
#endif
int main(void) {
  printf("%zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu\n",
    sizeof(ASS_Image), _Alignof(ASS_Image), offsetof(ASS_Image, w),
    offsetof(ASS_Image, h), offsetof(ASS_Image, stride), offsetof(ASS_Image, bitmap),
    offsetof(ASS_Image, color), offsetof(ASS_Image, dst_x), offsetof(ASS_Image, dst_y),
    offsetof(ASS_Image, next), offsetof(ASS_Image, type));
  return 0;
}
"#,
        )
        .unwrap();
        let compiler = std::env::var_os("CC")
            .unwrap_or_else(|| if cfg!(windows) { "gcc" } else { "cc" }.into());
        let mut cc = Command::new(compiler);
        if let Some(include) = std::env::var_os("RLC_ASS_INCLUDE") {
            cc.arg("-I").arg(include);
        }
        assert!(cc
            .arg("-std=c11")
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .status()
            .unwrap()
            .success());
        let output = Command::new(&binary).output().unwrap();
        assert!(output.status.success());
        let native: Vec<usize> = std::str::from_utf8(&output.stdout)
            .unwrap()
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(
            native,
            [
                size_of::<AssImage>(),
                align_of::<AssImage>(),
                offset_of!(AssImage, w),
                offset_of!(AssImage, h),
                offset_of!(AssImage, stride),
                offset_of!(AssImage, bitmap),
                offset_of!(AssImage, color),
                offset_of!(AssImage, dst_x),
                offset_of!(AssImage, dst_y),
                offset_of!(AssImage, next),
                offset_of!(AssImage, kind)
            ]
        );
    }
}
