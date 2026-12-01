use super::*;

#[derive(Default)]
struct Bounds(Vec<(Id, Rectangle)>);

impl Operation for Bounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(id) = id {
            self.0.push((id.clone(), bounds));
        }
    }
}

fn piece<'a>(id: &'static str, content: impl Into<Element<'a, ()>>) -> Element<'a, ()> {
    container(content).id(Id::new(id)).into()
}

fn layout(renderer: &mut Renderer, element: Element<'_, ()>, width: f32) -> Vec<(Id, Rectangle)> {
    let mut interface =
        UserInterface::build(element, Size::new(width, 200.0), Cache::new(), renderer);
    let mut bounds = Bounds::default();
    interface.operate(renderer, &mut bounds);
    bounds.0
}

fn member_row<'a>(middle: Element<'a, ()>) -> Element<'a, ()> {
    row![
        piece("nombre", ui::strong("Ana")),
        piece("ranura", middle),
        piece("mas", ui::normal("Más", Some(()))),
        ui::fill(),
        piece("final", ui::caption("fin")),
    ]
    .spacing(8)
    .into()
}

fn same_rows(renderer: &mut Renderer, what: &str, variants: Vec<Element<'_, ()>>) {
    let mut first: Option<Vec<(Id, Rectangle)>> = None;
    for (index, variant) in variants.into_iter().enumerate() {
        let bounds = layout(renderer, member_row(variant), 640.0);
        assert_eq!(bounds.len(), 4, "{what}: las cuatro piezas");
        match &first {
            None => {
                let slot = bounds[1].1;
                assert!(
                    slot.width > 0.0 && slot.height > 0.0,
                    "{what}: la ranura ocupa su sitio ({slot:?})"
                );
                first = Some(bounds);
            }
            Some(first) => assert_eq!(&bounds, first, "{what}: la variante {index} mueve la fila"),
        }
    }
}

#[test]
fn rows_keep_their_rectangles_with_and_without_each_slot() {
    let _serial = serial();
    let Some(mut shots) = shots() else {
        return;
    };
    let renderer = shots.renderer();

    let speaking = || ui::status_badge(Tone::Success, "Hablando");
    same_rows(
        renderer,
        "Hablando",
        vec![
            ui::reserve([speaking()], Some(speaking())).into(),
            ui::reserve([speaking()], None).into(),
        ],
    );

    let quality = |tone, label: &str| ui::status_badge(tone, label.to_owned());
    let samples = || {
        [
            quality(Tone::Success, "Excelente · 888 ms"),
            quality(Tone::Success, "Buena · 888 ms"),
            quality(Tone::Warning, "Aceptable · 888 ms"),
            quality(Tone::Error, "Mala · 888 ms"),
        ]
    };
    same_rows(
        renderer,
        "calidad",
        vec![
            ui::reserve(samples(), None).into(),
            ui::reserve(samples(), Some(quality(Tone::Success, "Excelente · 4 ms"))).into(),
            ui::reserve(samples(), Some(quality(Tone::Warning, "Aceptable · 98 ms"))).into(),
            ui::reserve(samples(), Some(quality(Tone::Error, "Mala · 140 ms"))).into(),
        ],
    );

    let button = || ui::icon_button(coroom_ui::icon::Icon::Mic, "Silenciar", Some(()));
    same_rows(
        renderer,
        "botón con permiso",
        vec![
            ui::reserved(36.0, 36.0, Some(button())),
            ui::reserved(36.0, 36.0, None),
        ],
    );

    for (what, widest, values) in [
        (
            "latencia",
            &["888 ms"][..],
            &["4 ms", "48 ms", "131 ms", "—"][..],
        ),
        (
            "bitrate",
            &["888 kbit/s", "88,8 Mbit/s", "888 Mbit/s"][..],
            &["850 kbit/s", "8,4 Mbit/s", "120 Mbit/s"][..],
        ),
        ("cuenta atrás", &["8:88"][..], &["1:00", "0:42", "0:07"][..]),
    ] {
        same_rows(
            renderer,
            what,
            values
                .iter()
                .map(|value| ui::figure(ui::secondary, *value, widest))
                .collect(),
        );
    }

    let narrow = |label: &str| -> Element<'_, ()> {
        container(row![
            piece(
                "insignia",
                ui::status_badge(Tone::Neutral, label.to_owned())
            ),
            piece("etiqueta", coroom_ui::tag::later(label.to_owned())),
        ])
        .width(Length::Fixed(120.0))
        .into()
    };
    let short = layout(renderer, narrow("Corto"), 640.0);
    let long = layout(
        renderer,
        narrow("Un texto bastante más largo de lo que cabe en la píldora"),
        640.0,
    );
    assert_eq!(short.len(), 2);
    for ((_, short), (_, long)) in short.iter().zip(&long) {
        assert_eq!(short.height, long.height, "en una línea");
        assert!(long.x + long.width <= 120.5, "no se sale: {long:?}");
    }
}
