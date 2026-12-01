use coroom_transport::proto::audio::MAX_REDUNDANT;

pub(crate) const ONE_COPY_FROM: f64 = 0.005;
pub(crate) const TWO_COPIES_FROM: f64 = 0.10;
pub(crate) const UNMEASURED_COPIES: usize = 1;
pub(crate) const MAX_REDUNDANT_BYTES: usize = 900;

pub(crate) fn copies_for_loss(loss: Option<f64>) -> usize {
    match loss {
        None => UNMEASURED_COPIES,
        Some(loss) if loss >= TWO_COPIES_FROM => MAX_REDUNDANT,
        Some(loss) if loss >= ONE_COPY_FROM => 1,
        Some(_) => 0,
    }
}

#[derive(Debug, Default)]
pub(crate) struct History {
    packets: Vec<Vec<u8>>,
}

impl History {
    pub(crate) fn blocks(&self, copies: usize, primary: usize) -> Vec<&[u8]> {
        let mut budget = MAX_REDUNDANT_BYTES.saturating_sub(primary);
        self.packets
            .iter()
            .rev()
            .take(copies.min(MAX_REDUNDANT))
            .map(Vec::as_slice)
            .take_while(|block| {
                let cost = block.len() + 2;
                let fits = cost <= budget;
                budget = budget.saturating_sub(cost);
                fits
            })
            .collect()
    }

    pub(crate) fn push(&mut self, packet: &[u8]) {
        let mut slot = if self.packets.len() >= MAX_REDUNDANT {
            self.packets.remove(0)
        } else {
            Vec::new()
        };
        slot.clear();
        slot.extend_from_slice(packet);
        self.packets.push(slot);
    }

    pub(crate) fn clear(&mut self) {
        self.packets.clear();
    }
}
