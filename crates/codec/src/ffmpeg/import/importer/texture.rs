#[cfg(windows)]
use rsmpeg::ffi;

use super::GpuImporter;
use crate::Backend;
#[cfg(windows)]
use crate::ffmpeg::filter::HwFilter;
use crate::ffmpeg::import::ImportMode;
#[cfg(windows)]
use crate::ffmpeg::import::{SourceKind, chain, d3d11};
use crate::gpu::GpuImage;

impl GpuImporter {
    #[cfg(windows)]
    pub(super) fn new_d3d11(
        backend: Backend,
        image: &GpuImage,
        size: (u32, u32),
        output: (u32, u32),
        mode: ImportMode,
    ) -> Result<Self, String> {
        let GpuImage::D3D11(texture) = image else {
            return Err("expected a D3D11 texture".to_owned());
        };
        let scale = (output != size).then_some(output);
        let mut chain = chain::filter_chain(backend, SourceKind::D3D11, mode, scale)
            .ok_or_else(|| format!("{backend} does not take D3D11 textures"))?;
        if chain.contains("scale_d3d11") && !crate::ffmpeg::filter::exists(c"scale_d3d11") {
            match mode {
                ImportMode::Zero => {
                    return Err(format!(
                        "this FFmpeg build lacks scale_d3d11: {backend} does not scale the D3D11 \
                         textures from {}×{} to {}×{} on the GPU; they are downloaded to the CPU \
                         and scaled there",
                        size.0, size.1, output.0, output.1
                    ));
                }
                ImportMode::Download => {
                    chain = chain::filter_chain(backend, SourceKind::D3D11, mode, None)
                        .ok_or_else(|| format!("{backend} does not take D3D11 textures"))?;
                }
            }
        }
        let d3d11 = d3d11::Device::new(&texture.device)?;
        let landing = d3d11.pool(size)?;
        let filter = if chain.is_empty() {
            None
        } else {
            Some(HwFilter::new(
                &landing,
                ffi::AV_PIX_FMT_D3D11,
                size,
                &chain,
            )?)
        };
        Ok(Self {
            source: SourceKind::D3D11,
            size,
            output,
            mode,
            landing,
            landing_format: ffi::AV_PIX_FMT_D3D11,
            filter,
            copies: 0,
            _devices: vec![d3d11.context().clone()],
            d3d11,
        })
    }

    #[cfg(not(windows))]
    pub(super) fn new_d3d11(
        backend: Backend,
        _image: &GpuImage,
        _size: (u32, u32),
        _output: (u32, u32),
        _mode: ImportMode,
    ) -> Result<Self, String> {
        Err(format!(
            "{backend}: D3D11 textures are imported only on Windows"
        ))
    }
}
