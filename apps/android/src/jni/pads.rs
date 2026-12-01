use super::*;

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_padMotion<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    device_id: jint,
    axes: JFloatArray<'caller>,
    event_time_ms: jlong,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean, BridgeError> {
        let Some(guest) = crate::app()?.guest() else {
            return Ok(false);
        };
        let count = axes.len(env)?;
        let mut values = vec![0.0; count];
        axes.get_region(env, 0, &mut values)?;
        Ok(guest.pad_motion(device_id, &values, event_at(event_time_ms)))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_padAdded<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    device_id: jint,
    vendor_id: jint,
    product_id: jint,
    name: JString<'caller>,
    _descriptor: JString<'caller>,
) {
    env.with_env(|env| -> Result<(), BridgeError> {
        let key = PadKey {
            vendor: u16::try_from(vendor_id).unwrap_or(0),
            product: u16::try_from(product_id).unwrap_or(0),
            name: name.try_to_string(env)?,
        };
        crate::app()?.pad_added(device_id, key);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_padRemoved<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    device_id: jint,
) {
    env.with_env(|_env| -> Result<(), BridgeError> {
        crate::app()?.pad_removed(device_id);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_cursor<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let Some((seq, x, y, visible, shape)) = crate::app()?.guest().and_then(|g| g.cursor())
        else {
            return Ok(JObject::null());
        };
        let values = [
            i64::try_from(seq).unwrap_or(i64::MAX),
            x.round() as i64,
            y.round() as i64,
            i64::from(visible),
            i64::try_from(shape).unwrap_or(i64::MAX),
        ];
        let array = env.new_long_array(values.len())?;
        array.set_region(env, 0, &values)?;
        Ok(array.into())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_cursorShape<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    shape_id: jlong,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let shape = crate::app()?
            .guest()
            .and_then(|guest| guest.cursor_shape(u64::try_from(shape_id).unwrap_or(0)));
        let Some((width, height, scale, hot_x, hot_y, pixels)) = shape else {
            return Ok(JObject::null());
        };
        let mut values = Vec::with_capacity(5 + pixels.len());
        values.extend([
            i32::try_from(width).unwrap_or(0),
            i32::try_from(height).unwrap_or(0),
            i32::try_from(hot_x).unwrap_or(0),
            i32::try_from(hot_y).unwrap_or(0),
            (scale * 1000.0).round() as i32,
        ]);
        values.extend(pixels);
        let array = env.new_int_array(values.len())?;
        array.set_region(env, 0, &values)?;
        Ok(array.into())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
