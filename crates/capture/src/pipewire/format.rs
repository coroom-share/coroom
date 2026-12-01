use pipewire::spa;
use spa::param::format::{FormatProperties, MediaSubtype, MediaType};
use spa::param::video::VideoFormat;
use spa::pod::{CanonicalFixedSizedPod, ChoiceValue, Object, Property, PropertyFlags, Value};
use spa::utils::{Choice, ChoiceEnum, ChoiceFlags, Fraction, Id, Rectangle};

#[derive(Debug, Clone, Copy)]
pub(super) enum ModifierOffer<'a> {
    None,
    Choice(&'a [u64]),
    Fixed(u64),
}

fn range<T: CanonicalFixedSizedPod>(default: T, min: T, max: T) -> Choice<T> {
    Choice(
        ChoiceFlags::empty(),
        ChoiceEnum::Range { default, min, max },
    )
}

fn fraction(num: u32) -> Fraction {
    Fraction { num, denom: 1 }
}

fn modifier_property(modifiers: ModifierOffer<'_>) -> Option<Property> {
    let key = FormatProperties::VideoModifier.as_raw();
    match modifiers {
        ModifierOffer::Choice(modifiers) if !modifiers.is_empty() => {
            let values: Vec<i64> = modifiers.iter().map(|&m| m as i64).collect();
            Some(Property {
                key,
                flags: PropertyFlags::from_bits_retain(
                    PropertyFlags::MANDATORY.bits() | spa::sys::SPA_POD_PROP_FLAG_DONT_FIXATE,
                ),
                value: Value::Choice(ChoiceValue::Long(Choice(
                    ChoiceFlags::empty(),
                    ChoiceEnum::Enum {
                        default: values[0],
                        alternatives: values,
                    },
                ))),
            })
        }
        ModifierOffer::Fixed(modifier) => Some(Property {
            key,
            flags: PropertyFlags::MANDATORY,
            value: Value::Long(modifier as i64),
        }),
        ModifierOffer::None | ModifierOffer::Choice(_) => None,
    }
}

pub(super) fn video_format(
    formats: &[VideoFormat],
    modifiers: ModifierOffer<'_>,
    fps: u32,
) -> Object {
    let fps = fps.clamp(1, 1000);
    let ids: Vec<Id> = formats.iter().map(|f| Id(f.as_raw())).collect();
    let mut properties = vec![
        Property::new(
            FormatProperties::MediaType.as_raw(),
            Value::Id(Id(MediaType::Video.as_raw())),
        ),
        Property::new(
            FormatProperties::MediaSubtype.as_raw(),
            Value::Id(Id(MediaSubtype::Raw.as_raw())),
        ),
        Property::new(
            FormatProperties::VideoFormat.as_raw(),
            Value::Choice(ChoiceValue::Id(Choice(
                ChoiceFlags::empty(),
                ChoiceEnum::Enum {
                    default: ids
                        .first()
                        .copied()
                        .unwrap_or(Id(VideoFormat::BGRx.as_raw())),
                    alternatives: ids.clone(),
                },
            ))),
        ),
    ];
    properties.extend(modifier_property(modifiers));
    let size = |width, height| Rectangle { width, height };
    properties.extend([
        Property::new(
            FormatProperties::VideoSize.as_raw(),
            Value::Choice(ChoiceValue::Rectangle(range(
                size(1920, 1080),
                size(1, 1),
                size(8192, 8192),
            ))),
        ),
        Property::new(
            FormatProperties::VideoFramerate.as_raw(),
            Value::Choice(ChoiceValue::Fraction(range(
                fraction(fps),
                fraction(0),
                fraction(1000),
            ))),
        ),
        Property::new(
            FormatProperties::VideoMaxFramerate.as_raw(),
            Value::Choice(ChoiceValue::Fraction(range(
                fraction(delivery_cap(fps)),
                fraction(1),
                fraction(1000),
            ))),
        ),
    ]);
    Object {
        type_: spa::sys::SPA_TYPE_OBJECT_Format,
        id: spa::sys::SPA_PARAM_EnumFormat,
        properties,
    }
}

pub(super) fn delivery_cap(fps: u32) -> u32 {
    fps.saturating_mul(4).clamp(240, 1000)
}
