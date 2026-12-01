use rsmpeg::error::RsmpegError;

use super::super::import::{GpuImporter, ImportMode, Prepared};
use super::super::{backend_error, log_warning};
use super::submit::no_session;
use super::{FfmpegEncoder, Submitted, picture_type};
use crate::gpu::GpuImage;
use crate::{CodecError, EncoderConfig, RawFrame};

impl FfmpegEncoder {
    pub(super) fn encode_gpu(
        &mut self,
        frame: &RawFrame,
        image: &GpuImage,
        config: EncoderConfig,
    ) -> Result<Option<Submitted>, CodecError> {
        let size = (frame.width, frame.height);
        let output = (config.width, config.height);
        if self
            .importer
            .as_ref()
            .is_none_or(|importer| !importer.matches(image, size, output))
        {
            self.importer = None;
            self.importer = Some(self.build_importer(image, size, output)?);
        }
        match self.importer.as_ref().and_then(GpuImporter::encoder_frames) {
            Some(frames) => {
                let key = super::super::vulkan::buffer_key(frames.as_ptr());
                if self
                    .session
                    .as_ref()
                    .is_none_or(|s| s.imported != Some(key))
                    && let Err(err) = self.reopen_as(config, Some(frames))
                {
                    self.note(format!(
                        "{} does not open with the imported images ({err}); downloading them to \
                         the CPU",
                        self.backend
                    ));
                    self.zero_copy_failed = true;
                    self.importer = None;
                    self.importer = Some(self.build_importer(image, size, output)?);
                    self.ensure_cpu_session(config)?;
                }
            }
            None => self.ensure_cpu_session(config)?,
        }
        let pts = self.next_pts;
        self.next_pts += 1;
        let keyframe = std::mem::take(&mut self.keyframe_requested);
        let Some(importer) = self.importer.as_mut() else {
            return Err(CodecError::Backend("no importer".into()));
        };
        let prepared = importer
            .prepare(image, frame.frame_id, pts)
            .map_err(|err| {
                CodecError::GpuImport(format!(
                    "could not import the {} image into {}: {err}",
                    image.kind(),
                    self.backend
                ))
            })?;
        let mut copies = importer.copies();
        let mut sent = false;
        for item in prepared {
            match item {
                Prepared::Hw(mut hw) => {
                    hw.set_pict_type(picture_type(keyframe));
                    let Some(session) = self.session.as_mut() else {
                        return Err(no_session());
                    };
                    match session.ctx.send_frame(Some(&hw)) {
                        Ok(()) | Err(RsmpegError::SendFrameAgainError) => {}
                        Err(err) => return Err(backend_error("send the frame", &err)),
                    }
                    #[cfg(windows)]
                    {
                        self.last_hw =
                            matches!(image, GpuImage::D3D11(_)).then(|| (hw, frame.frame_id));
                    }
                    #[cfg(not(windows))]
                    {
                        drop(hw);
                        self.last_hw = None;
                    }
                }
                Prepared::Cpu(raw) => {
                    self.last_hw = None;
                    copies += self.send_cpu(&raw, pts, keyframe)?;
                }
            }
            sent = true;
        }
        self.copies = copies;
        if !sent {
            return Ok(None);
        }
        #[cfg(unix)]
        let held = matches!(image, GpuImage::DmaBuf(_)).then(|| image.clone());
        #[cfg(not(unix))]
        let held = None;
        Ok(Some(Submitted {
            pts,
            frame_id: frame.frame_id,
            image: held,
            fps: config.fps,
        }))
    }

    fn build_importer(
        &mut self,
        image: &GpuImage,
        size: (u32, u32),
        output: (u32, u32),
    ) -> Result<GpuImporter, CodecError> {
        let device = self.device.as_ref();
        if !self.zero_copy_failed {
            match GpuImporter::new(self.backend, device, image, size, output, ImportMode::Zero) {
                Ok(importer) => return Ok(importer),
                Err(err) => {
                    self.note(err);
                    self.zero_copy_failed = true;
                }
            }
        }
        let device = self.device.as_ref();
        GpuImporter::new(
            self.backend,
            device,
            image,
            size,
            output,
            ImportMode::Download,
        )
        .map_err(|err| {
            CodecError::GpuImport(format!(
                "{} cannot read {} capture images: {err}",
                self.backend,
                image.kind()
            ))
        })
    }

    fn note(&mut self, note: impl Into<String>) {
        let note = note.into();
        log_warning(&note);
        self.gpu_note = Some(note);
    }
}
