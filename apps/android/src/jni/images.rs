use jni::objects::JByteBuffer;

use super::*;

fn direct<'buffer>(
    env: &jni::Env<'_>,
    buffer: &'buffer mut JByteBuffer<'_>,
) -> Result<&'buffer mut [u8], BridgeError> {
    let address = env.get_direct_buffer_address(buffer)?;
    let capacity = env.get_direct_buffer_capacity(buffer)?;
    Ok(unsafe { std::slice::from_raw_parts_mut(address, capacity) })
}

fn unsigned(value: jint) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

fn handle(value: jlong) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_addImage<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    key: jlong,
    source: JByteArray<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let source = env.convert_byte_array(&source)?;
        let answer = crate::app()?.add_image(handle(key), &source);
        Ok(env.new_string(answer)?.into())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_addPixels<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    key: jlong,
    mut pixels: JByteBuffer<'caller>,
    width: jint,
    height: jint,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let rgba = direct(env, &mut pixels)?;
        let size = (unsigned(width), unsigned(height));
        let answer = crate::app()?.add_pixels(handle(key), size.0, size.1, rgba);
        Ok(env.new_string(answer)?.into())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_openImage<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: JString<'caller>,
    max_side: jint,
    moving: jboolean,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let id = id.try_to_string(env)?;
        let Some(opened) = crate::app()?.open_image(&id, unsigned(max_side).max(1), moving) else {
            return Ok(JObject::null());
        };
        let values = [
            i64::try_from(opened.handle).unwrap_or(i64::MAX),
            i64::from(opened.width),
            i64::from(opened.height),
        ];
        let array = env.new_long_array(values.len())?;
        array.set_region(env, 0, &values)?;
        Ok(array.into())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_nextFrame<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    image: jlong,
    mut pixels: JByteBuffer<'caller>,
) -> jlong {
    env.with_env(|env| -> Result<jlong, BridgeError> {
        let target = direct(env, &mut pixels)?;
        let delay = crate::app()?.next_frame(handle(image), target);
        Ok(delay.map_or(-1, |delay| {
            i64::try_from(delay.as_millis()).unwrap_or(i64::MAX)
        }))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_closeImage<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    image: jlong,
) {
    env.with_env(|_env| -> Result<(), BridgeError> {
        crate::app()?.close_image(handle(image));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_imageBytes<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: JString<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let id = id.try_to_string(env)?;
        match crate::app()?.image_bytes(&id) {
            Some(bytes) => Ok(env.byte_array_from_slice(&bytes)?.into()),
            None => Ok(JObject::null()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
