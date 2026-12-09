use std::sync::Arc;

use tract_onnx::prelude::*;
use tract_onnx::tract_hir::internal::DimLike;

use super::stft::BINS;

pub(super) const STANDARD: &[u8] = include_bytes!("../../../models/fastenhancer_m.onnx");

pub(super) const ADVANCED: &[u8] = include_bytes!("../../../models/fastenhancer_l.onnx");

pub(super) struct Model {
    plan: Arc<TypedRunnableModel>,
    caches: Vec<Tensor>,
}

impl Model {
    pub(super) fn load(bytes: &[u8]) -> TractResult<Self> {
        let plan = tract_onnx::onnx()
            .model_for_read(&mut std::io::Cursor::new(bytes))?
            .into_optimized()?
            .into_runnable()?;
        let caches = (1..plan.model().inputs.len())
            .map(|index| {
                let fact = plan.model().input_fact(index)?;
                let shape = fact
                    .shape
                    .iter()
                    .map(|dim| Ok(dim.to_usize()?))
                    .collect::<TractResult<Vec<_>>>()?;
                Tensor::zero::<f32>(&shape)
            })
            .collect::<TractResult<Vec<_>>>()?;
        Ok(Self { plan, caches })
    }

    pub(super) fn run(&mut self, spectrum: &mut [f32]) -> TractResult<()> {
        let mut inputs: TVec<TValue> =
            tvec!(Tensor::from_shape(&[1, BINS, 1, 2], spectrum)?.into());
        inputs.extend(self.caches.iter().cloned().map(TValue::from));
        let mut outputs = self.plan.run(inputs)?;
        spectrum.copy_from_slice(outputs[0].try_as_plain_ram()?.as_slice::<f32>()?);
        for (cache, output) in self.caches.iter_mut().zip(outputs.drain(1..)) {
            *cache = output.into_tensor();
        }
        Ok(())
    }
}
