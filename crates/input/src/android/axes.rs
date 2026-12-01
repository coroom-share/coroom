use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PadAxes {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rz: f32,
    pub ltrigger: f32,
    pub rtrigger: f32,
    pub brake: f32,
    pub gas: f32,
    pub hat_x: f32,
    pub hat_y: f32,
}

impl PadAxes {
    pub const AXES: [i32; 10] = [
        axis::AXIS_X,
        axis::AXIS_Y,
        axis::AXIS_Z,
        axis::AXIS_RZ,
        axis::AXIS_LTRIGGER,
        axis::AXIS_RTRIGGER,
        axis::AXIS_BRAKE,
        axis::AXIS_GAS,
        axis::AXIS_HAT_X,
        axis::AXIS_HAT_Y,
    ];

    pub fn set(&mut self, axis: i32, value: f32) {
        let slot = match axis {
            axis::AXIS_X => &mut self.x,
            axis::AXIS_Y => &mut self.y,
            axis::AXIS_Z => &mut self.z,
            axis::AXIS_RZ => &mut self.rz,
            axis::AXIS_LTRIGGER => &mut self.ltrigger,
            axis::AXIS_RTRIGGER => &mut self.rtrigger,
            axis::AXIS_BRAKE => &mut self.brake,
            axis::AXIS_GAS => &mut self.gas,
            axis::AXIS_HAT_X => &mut self.hat_x,
            axis::AXIS_HAT_Y => &mut self.hat_y,
            _ => return,
        };
        *slot = value;
    }

    pub fn from_values(values: &[f32]) -> Self {
        let mut axes = Self::default();
        for (axis, value) in Self::AXES.iter().zip(values) {
            axes.set(*axis, *value);
        }
        axes
    }
}
