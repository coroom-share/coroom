use super::*;

pub(super) fn monitor_region<'r>(
    regions: &'r [reis::event::Region],
    area: &PointerArea,
) -> Option<(&'r reis::event::Region, bool)> {
    let PointerArea::Monitor { x, y, mapping_id } = area else {
        return regions.first().map(|region| (region, false));
    };
    if let Some(id) = mapping_id.as_deref()
        && let Some(region) = regions
            .iter()
            .find(|region| region.mapping_id.as_deref() == Some(id))
    {
        return Some((region, true));
    }
    let by_position = regions.iter().find(|region| {
        i64::from(region.x) == i64::from(*x) && i64::from(region.y) == i64::from(*y)
    });
    match by_position {
        Some(region) => Some((region, mapping_id.is_none())),
        None => regions.first().map(|region| (region, false)),
    }
}

pub(super) fn relative_step(
    last: &mut Option<(f64, f64)>,
    point: (f64, f64),
) -> Option<(i32, i32)> {
    let (lx, ly) = (*last)?;
    let delta = ((point.0 - lx).round() as i32, (point.1 - ly).round() as i32);
    if delta == (0, 0) {
        return None;
    }
    *last = Some((lx + f64::from(delta.0), ly + f64::from(delta.1)));
    Some(delta)
}

pub(super) const WINDOW_RESYNC: Duration = Duration::from_millis(150);

#[derive(Debug, Default)]
pub(super) struct WindowPointer {
    pub(super) at: Option<(f64, f64)>,
    pub(super) moved_at: Option<Instant>,
}

impl WindowPointer {
    pub(super) fn motion(
        &mut self,
        target: (u16, u16),
        size: (u32, u32),
        host: Option<(u16, u16)>,
        now: Instant,
    ) -> Option<(i32, i32)> {
        let to = |value: u16, side: u32| f64::from(value) / f64::from(u16::MAX) * f64::from(side);
        let target = (to(target.0, size.0), to(target.1, size.1));
        let idle = self
            .moved_at
            .is_none_or(|at| now.saturating_duration_since(at) >= WINDOW_RESYNC);
        if idle && let Some((hx, hy)) = host {
            self.at = Some((to(hx, size.0), to(hy, size.1)));
        }
        let Some((ax, ay)) = self.at else {
            self.at = Some(target);
            return None;
        };
        let delta = (
            (target.0 - ax).round() as i32,
            (target.1 - ay).round() as i32,
        );
        if delta == (0, 0) {
            return None;
        }
        self.at = Some((ax + f64::from(delta.0), ay + f64::from(delta.1)));
        self.moved_at = Some(now);
        Some(delta)
    }
}
