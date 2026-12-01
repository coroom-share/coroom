use super::*;

pub struct ShotRenderer {
    pub(crate) renderer: Renderer,
    pub(crate) _gpu: GpuContext,
}

impl ShotRenderer {
    pub fn new() -> Result<Self, String> {
        let instance = create_instance(None);
        let gpu = GpuContext::new(&instance, None)
            .map_err(|err| format!("no graphics adapter: {err}"))?;
        let engine = Engine::new(
            &gpu.adapter,
            gpu.device.clone(),
            gpu.queue.clone(),
            wgpu::TextureFormat::Rgba8Unorm,
            None,
            Shell::headless(),
        );
        let renderer = Renderer::new(engine, Font::DEFAULT, Pixels(14.0));
        Ok(Self {
            renderer,
            _gpu: gpu,
        })
    }

    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    pub fn render(&mut self, app: &App, scale: f32) -> (u32, u32, Vec<u8>) {
        self.render_scrolled(app, scale, 0.0)
    }

    pub fn render_scrolled(&mut self, app: &App, scale: f32, scroll: f32) -> (u32, u32, Vec<u8>) {
        let width = (app.window.width * scale).round() as u32;
        let height = (app.window.height * scale).round() as u32;
        let viewport = Viewport::with_physical_size(Size::new(width, height), scale);
        let theme = app.theme;
        let mut cache = user_interface::Cache::new();
        for pass in 0..2 {
            let mut interface = UserInterface::build(
                app.view(),
                viewport.logical_size(),
                cache,
                &mut self.renderer,
            );
            let mut messages: Vec<Message> = Vec::new();
            let mut clipboard = iced_core::clipboard::Null;
            let _ = interface.update(
                &[UiEvent::Window(window::Event::RedrawRequested(app.now))],
                mouse::Cursor::Unavailable,
                &mut self.renderer,
                &mut clipboard,
                &mut messages,
            );
            interface.draw(
                &mut self.renderer,
                &theme,
                &renderer::Style {
                    text_color: theme.text_color(),
                },
                mouse::Cursor::Unavailable,
            );
            if pass == 0 && scroll > 0.0 {
                interface.operate(&self.renderer, &mut ScrollPage(scroll, false));
            }
            cache = interface.into_cache();
        }
        let pixels = self.renderer.screenshot(&viewport, theme.background());
        (width, height, pixels)
    }

    pub fn interact<M>(
        &mut self,
        element: coroom_ui::Element<'_, M>,
        size: (u32, u32),
        theme: &coroom_ui::Theme,
        events: &[(UiEvent, iced_core::Point)],
    ) -> (Vec<M>, (u32, u32, Vec<u8>)) {
        let logical = Size::new(size.0 as f32, size.1 as f32);
        let mut interface = UserInterface::build(
            element,
            logical,
            user_interface::Cache::new(),
            &mut self.renderer,
        );
        let mut messages = Vec::new();
        let mut clipboard = iced_core::clipboard::Null;
        let mut cursor = mouse::Cursor::Unavailable;
        for (event, point) in events {
            cursor = mouse::Cursor::Available(*point);
            let _ = interface.update(
                std::slice::from_ref(event),
                cursor,
                &mut self.renderer,
                &mut clipboard,
                &mut messages,
            );
        }
        interface.draw(
            &mut self.renderer,
            theme,
            &renderer::Style {
                text_color: theme.text_color(),
            },
            cursor,
        );
        let viewport = Viewport::with_physical_size(Size::new(size.0, size.1), 1.0);
        let pixels = self.renderer.screenshot(&viewport, theme.background());
        (messages, (size.0, size.1, pixels))
    }

    pub fn draw<'a, M: 'a>(
        &mut self,
        build: impl Fn() -> coroom_ui::Element<'a, M>,
        size: (u32, u32),
        theme: &coroom_ui::Theme,
        scale: f32,
    ) -> (u32, u32, Vec<u8>) {
        let width = (size.0 as f32 * scale).round() as u32;
        let height = (size.1 as f32 * scale).round() as u32;
        let viewport = Viewport::with_physical_size(Size::new(width, height), scale);
        let mut cache = user_interface::Cache::new();
        for _ in 0..2 {
            let mut interface =
                UserInterface::build(build(), viewport.logical_size(), cache, &mut self.renderer);
            let mut messages: Vec<M> = Vec::new();
            let mut clipboard = iced_core::clipboard::Null;
            let _ = interface.update(
                &[UiEvent::Window(window::Event::RedrawRequested(
                    Instant::now(),
                ))],
                mouse::Cursor::Unavailable,
                &mut self.renderer,
                &mut clipboard,
                &mut messages,
            );
            interface.draw(
                &mut self.renderer,
                theme,
                &renderer::Style {
                    text_color: theme.text_color(),
                },
                mouse::Cursor::Unavailable,
            );
            cache = interface.into_cache();
        }
        let pixels = self.renderer.screenshot(&viewport, theme.background());
        (width, height, pixels)
    }

    pub fn focus_order(&mut self, app: &App, presses: usize, backwards: bool) -> FocusOrder {
        let size = Size::new(SIZE.0 as f32, SIZE.1 as f32);
        let mut interface = UserInterface::build(
            app.view(),
            size,
            user_interface::Cache::new(),
            &mut self.renderer,
        );
        let mut recorder = FocusRecorder::default();
        interface.operate(&self.renderer, &mut recorder);
        let ids = recorder.stops.iter().map(|(id, _)| id.clone()).collect();
        let mut visited = Vec::new();
        for _ in 0..presses {
            crate::ui::focus::move_focus(&mut interface, &self.renderer, backwards);
            let mut recorder = FocusRecorder::default();
            interface.operate(&self.renderer, &mut recorder);
            visited.push(recorder.stops.iter().position(|(_, focused)| *focused));
        }
        FocusOrder { ids, visited }
    }
}
