use super::*;

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_touch<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    action_masked: jint,
    action_pointer_id: jint,
    ids: JIntArray<'caller>,
    xs: JFloatArray<'caller>,
    ys: JFloatArray<'caller>,
    event_time_ms: jlong,
) -> jlong {
    env.with_env(|env| -> Result<jlong, BridgeError> {
        let Some(guest) = crate::app()?.guest() else {
            return Ok(-1);
        };
        let count = ids.len(env)?;
        let mut id = vec![0; count];
        let mut x = vec![0.0; count];
        let mut y = vec![0.0; count];
        ids.get_region(env, 0, &mut id)?;
        xs.get_region(env, 0, &mut x)?;
        ys.get_region(env, 0, &mut y)?;
        let pointers: Vec<TouchPointer> = (0..count)
            .map(|i| TouchPointer {
                id: id[i],
                x: x[i],
                y: y[i],
            })
            .collect();
        let deadline = guest.touch(
            action_masked,
            action_pointer_id,
            &pointers,
            u64::try_from(event_time_ms).unwrap_or(0),
        );
        Ok(deadline_to_java(deadline))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_touchTick<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    time_ms: jlong,
) -> jlong {
    env.with_env(|_env| -> Result<jlong, BridgeError> {
        let Some(guest) = crate::app()?.guest() else {
            return Ok(-1);
        };
        Ok(deadline_to_java(
            guest.touch_tick(u64::try_from(time_ms).unwrap_or(0)),
        ))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_key<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    device_id: jint,
    key_code: jint,
    scan_code: jint,
    down: jboolean,
    from_pad: jboolean,
    event_time_ms: jlong,
) -> jboolean {
    env.with_env(|_env| -> Result<jboolean, BridgeError> {
        let Some(guest) = crate::app()?.guest() else {
            return Ok(false);
        };
        if from_pad && guest.pad_key(device_id, key_code, down, event_at(event_time_ms)) {
            return Ok(true);
        }
        Ok(guest.key(key_code, scan_code, down))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_text<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    text: JString<'caller>,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean, BridgeError> {
        let Some(guest) = crate::app()?.guest() else {
            return Ok(false);
        };
        Ok(guest.text(&text.try_to_string(env)?))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_mouseMove<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    dx: jfloat,
    dy: jfloat,
) {
    env.with_env(|_env| -> Result<(), BridgeError> {
        if let Some(guest) = crate::app()?.guest() {
            guest.mouse_move(dx, dy);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_mouseButton<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    button: jint,
    down: jboolean,
) -> jboolean {
    env.with_env(|_env| -> Result<jboolean, BridgeError> {
        let Some(guest) = crate::app()?.guest() else {
            return Ok(false);
        };
        Ok(guest.mouse_button(button, down))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_mouseWheel<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    horizontal: jfloat,
    vertical: jfloat,
) {
    env.with_env(|_env| -> Result<(), BridgeError> {
        if let Some(guest) = crate::app()?.guest() {
            guest.mouse_wheel(horizontal, vertical);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_mouseRelease<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_env| -> Result<(), BridgeError> {
        if let Some(guest) = crate::app()?.guest() {
            guest.mouse_release();
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
