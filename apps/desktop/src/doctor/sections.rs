use super::*;

pub(crate) fn router_report() -> Vec<String> {
    let gateway = match default_route() {
        Ok(route) => format!(
            "gateway: {} (adapter MTU: {})",
            route.gateway,
            route
                .mtu
                .map_or_else(|| "unknown".to_owned(), |mtu| mtu.to_string())
        ),
        Err(err) => return vec![format!("gateway: not found ({err})")],
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => return vec![gateway, format!("test not done: {err}")],
    };
    let inspection = runtime.block_on(Mapper::new().inspect());
    vec![gateway, inspection.to_string()]
}

pub(crate) fn zero_copy_report(caps: &Capabilities) -> Vec<String> {
    if zero_copy_disabled() {
        return vec![
            "disabled with COROOM_ZERO_COPY=0: everything goes through CPU memory".to_owned(),
        ];
    }
    let mut lines = Vec::new();
    let capture = if compiled_backends().contains(&capture::Backend::PipeWire) {
        "capture: PipeWire DMA-BUF with explicit modifiers if the encoder imports it (otherwise shared memory)"
    } else if compiled_backends().contains(&capture::Backend::Wgc) {
        "capture: WGC D3D11 textures if the encoder takes them (otherwise staging)"
    } else {
        "capture: only the synthetic one, in CPU memory"
    };
    lines.push(capture.to_owned());
    let mut backends: Vec<Backend> = caps
        .encoders
        .iter()
        .map(|(_, backend)| *backend)
        .filter(|backend| backend.is_hardware())
        .collect();
    backends.sort();
    backends.dedup();
    if backends.is_empty() {
        lines.push(
            "encoders: no GPU ones (software only): capture will go through CPU memory".to_owned(),
        );
    }
    for backend in backends {
        let input = match gpu_input_for(backend) {
            GpuInput::None => "no import: copy to the CPU and upload to the GPU".to_owned(),
            GpuInput::D3D11 => "imports D3D11 textures (copy on the GPU, not the CPU)".to_owned(),
            GpuInput::DmaBuf { modifiers } => {
                format!("imports DMA-BUF ({} modifiers)", modifiers.len())
            }
        };
        lines.push(format!("encoder {backend}: {input}"));
    }
    lines.push(format!("presentation: {}", probe_zero_copy()));
    lines
}
