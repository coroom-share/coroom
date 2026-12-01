use ash::vk;
use coroom_render::PresentMode;
use coroom_render::wgpu::{QueueFamilyInfo, choose_present_mode, plan_queue_families};

fn family(index: u32, flags: vk::QueueFlags, video_caps: u32) -> QueueFamilyInfo {
    QueueFamilyInfo {
        index,
        flags: flags.as_raw(),
        count: 1,
        video_caps,
    }
}

#[test]
fn queue_plans_never_hand_over_the_wgpu_queue() {
    let gfx = vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER;
    let compute = vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER;
    let decode = vk::QueueFlags::VIDEO_DECODE_KHR;
    let nvidia = [
        family(0, gfx, 0),
        family(1, vk::QueueFlags::TRANSFER, 0),
        family(2, compute, 0),
        family(3, decode | vk::QueueFlags::TRANSFER, 0b111),
    ];
    let plan = plan_queue_families(&nvidia, 0).expect("NVIDIA");
    let order: Vec<u32> = plan.iter().map(|f| f.index).collect();
    assert_eq!(order, vec![3, 2, 1, 0], "decode first, graphics last");
    assert!(plan.iter().all(|f| f.count == 1));
    let amd = [
        family(0, gfx, 0),
        family(1, compute, 0),
        family(2, decode, 0b1),
    ];
    let plan = plan_queue_families(&amd, 0).expect("AMD");
    assert_eq!(
        plan.iter().map(|f| f.index).collect::<Vec<_>>(),
        vec![2, 1, 0]
    );
    let lonely = [family(0, gfx, 0), family(1, decode, 0b1)];
    assert_eq!(plan_queue_families(&lonely, 0), None);
    assert_eq!(plan_queue_families(&[family(0, gfx, 0)], 0), None);
    let empty = [
        family(0, gfx, 0),
        family(1, compute, 0),
        family(2, decode, 0),
    ];
    assert_eq!(plan_queue_families(&empty, 0), None);
}

#[test]
fn present_mode_prefers_lowest_latency() {
    use wgpu::PresentMode as M;
    assert_eq!(
        choose_present_mode(&[M::Fifo, M::Mailbox, M::Immediate]),
        PresentMode::Immediate
    );
    assert_eq!(
        choose_present_mode(&[M::Fifo, M::Mailbox]),
        PresentMode::Mailbox
    );
    assert_eq!(choose_present_mode(&[M::Fifo]), PresentMode::Fifo);
    assert_eq!(choose_present_mode(&[]), PresentMode::Fifo);
}
