use super::*;

#[derive(Default)]
pub(super) struct Probe {
    pub(super) to: Option<f32>,
    pub(super) offset: Option<f32>,
    pub(super) focused: usize,
}

impl Operation for Probe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if self.offset.is_some() {
            return;
        }
        self.offset = Some(translation.y);
        if let Some(y) = self.to {
            state.scroll_to(operation::scrollable::AbsoluteOffset {
                x: None,
                y: Some(y),
            });
        }
    }

    fn focusable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.focused += 1;
        }
    }
}

pub(super) fn frame(
    renderer: &mut Renderer,
    app: &App,
    cache: Cache,
    operation: &mut dyn Operation,
) -> Cache {
    let mut interface = UserInterface::build(app.view(), VIEWPORT, cache, renderer);
    interface.operate(renderer, operation);
    interface.into_cache()
}

pub(super) fn probe(renderer: &mut Renderer, app: &App, cache: Cache) -> (Probe, Cache) {
    let mut probe = Probe::default();
    let cache = frame(renderer, app, cache, &mut probe);
    (probe, cache)
}

pub(super) fn state(app: &mut App) -> &mut guest::State {
    app.guest.as_mut().expect("en una sala")
}

pub(super) fn stats(app: &mut App) -> &mut guest::Stats {
    state(app).stats.as_mut().expect("con estadísticas")
}

pub(super) fn speaking(app: &mut App, who: &[&str]) {
    let audio = stats(app)
        .summary
        .audio
        .get_or_insert_with(|| AudioSummary {
            tracks: Vec::new(),
            av: None,
            speaking: Vec::new(),
            status: String::new(),
        });
    audio.speaking = who.iter().map(|name| (*name).to_owned()).collect();
}
