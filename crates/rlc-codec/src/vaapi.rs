//! The only VAAPI unsafe operations: FFmpeg device setup, format callback and
//! hardware frame transfer. AVCodecContext owns the device reference after setup.
use super::{backend, ffmpeg};
use ffmpeg::ffi;
use rlc_core::{MediaError, Result};
use std::{ffi::CString, ptr};
unsafe extern "C" fn select_format(
    _context: *mut ffi::AVCodecContext,
    formats: *const ffi::AVPixelFormat,
) -> ffi::AVPixelFormat {
    // SAFETY: FFmpeg supplies a valid sentinel-terminated format list for this
    // callback. No pointers escape; prefer VAAPI only when offered by the codec.
    unsafe {
        let mut current = formats;
        let mut software = ffi::AVPixelFormat::AV_PIX_FMT_NONE;
        while *current != ffi::AVPixelFormat::AV_PIX_FMT_NONE {
            if *current == ffi::AVPixelFormat::AV_PIX_FMT_VAAPI {
                return *current;
            }
            let descriptor = ffi::av_pix_fmt_desc_get(*current);
            if software == ffi::AVPixelFormat::AV_PIX_FMT_NONE
                && !descriptor.is_null()
                && (*descriptor).flags & (ffi::AV_PIX_FMT_FLAG_HWACCEL as u64) == 0
            {
                software = *current;
            }
            current = current.add(1);
        }
        software
    }
}
pub fn open(parameters: ffmpeg::codec::Parameters) -> Result<ffmpeg::decoder::Video> {
    let codec = ffmpeg::decoder::find(parameters.id())
        .ok_or_else(|| MediaError::Backend("video decoder unavailable".into()))?;
    let mut context =
        ffmpeg::codec::context::Context::from_parameters(parameters).map_err(backend)?;
    let device = std::env::var("RLC_VAAPI_DEVICE")
        .ok()
        .map(CString::new)
        .transpose()
        .map_err(|_| MediaError::Invalid("VAAPI device contains NUL".into()))?;
    // SAFETY: codec/context handles remain live, each config pointer is borrowed
    // from the codec, and the newly created reference is transferred to context.
    unsafe {
        let mut supported = false;
        for index in 0..64 {
            let config = ffi::avcodec_get_hw_config(codec.as_ptr(), index);
            if config.is_null() {
                break;
            }
            if (*config).device_type == ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI
                && (*config).methods & ffi::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0
            {
                supported = true;
                break;
            }
        }
        if !supported {
            return Err(MediaError::Backend(
                "codec has no VAAPI device configuration".into(),
            ));
        }
        let mut reference = ptr::null_mut();
        let result = ffi::av_hwdevice_ctx_create(
            &mut reference,
            ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI,
            device.as_ref().map_or(ptr::null(), |d| d.as_ptr()),
            ptr::null_mut(),
            0,
        );
        if result < 0 {
            return Err(backend(ffmpeg::Error::from(result)));
        }
        (*context.as_mut_ptr()).hw_device_ctx = reference;
        (*context.as_mut_ptr()).get_format = Some(select_format);
    }
    context
        .decoder()
        .open_as_with(codec, super::video_options())
        .and_then(|decoder| decoder.video())
        .map_err(backend)
}
pub fn download(frame: &ffmpeg::frame::Video) -> Result<ffmpeg::frame::Video> {
    let mut software = ffmpeg::frame::Video::empty();
    // SAFETY: source is a live hardware AVFrame, destination is uniquely owned
    // and empty. FFmpeg allocates the destination buffers and keeps their refs.
    unsafe {
        let result = ffi::av_hwframe_transfer_data(software.as_mut_ptr(), frame.as_ptr(), 0);
        if result < 0 {
            return Err(backend(ffmpeg::Error::from(result)));
        }
        let result = ffi::av_frame_copy_props(software.as_mut_ptr(), frame.as_ptr());
        if result < 0 {
            return Err(backend(ffmpeg::Error::from(result)));
        }
    }
    tracing::debug!("downloaded a VAAPI-decoded frame");
    Ok(software)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_vaapi_negotiation_skips_other_hardware_device_types() {
        use ffi::AVPixelFormat::*;
        let fallback = [
            AV_PIX_FMT_CUDA,
            AV_PIX_FMT_VDPAU,
            AV_PIX_FMT_YUV420P,
            AV_PIX_FMT_NONE,
        ];
        let hardware = [AV_PIX_FMT_YUV420P, AV_PIX_FMT_VAAPI, AV_PIX_FMT_NONE];
        // SAFETY: these are valid sentinel-terminated FFmpeg format lists;
        // the callback does not dereference the unused context pointer.
        unsafe {
            assert_eq!(
                select_format(ptr::null_mut(), fallback.as_ptr()),
                AV_PIX_FMT_YUV420P
            );
            assert_eq!(
                select_format(ptr::null_mut(), hardware.as_ptr()),
                AV_PIX_FMT_VAAPI
            );
        }
    }
}
