#![allow(unsafe_code)]

use std::time::Duration;

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteArray, JClass, JFloatArray, JIntArray, JObject, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};

use coroom_session::input::gamepad::PadKey;
use coroom_session::input::touch::TouchPointer;

#[derive(Debug)]
struct BridgeError(String);

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BridgeError {}

impl From<jni::errors::Error> for BridgeError {
    fn from(err: jni::errors::Error) -> Self {
        BridgeError(format!("JNI: {err}"))
    }
}

impl From<String> for BridgeError {
    fn from(err: String) -> Self {
        BridgeError(err)
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_init<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    files_dir: JString<'caller>,
    secret: JByteArray<'caller>,
    device: JString<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let files_dir = files_dir.try_to_string(env)?;
        let secret = zeroize_bytes(env.convert_byte_array(&secret)?);
        let device = device.try_to_string(env)?;
        match crate::init(&files_dir, &secret, &device) {
            Ok(()) => Ok(JObject::null()),
            Err(err) => Ok(env.new_string(err)?.into()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_call<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    method: JString<'caller>,
    args: JString<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let method = method.try_to_string(env)?;
        let args = args.try_to_string(env)?;
        let answer = match crate::app() {
            Ok(app) => app.call(&method, &args),
            Err(err) => serde_json::json!({ "error": err }).to_string(),
        };
        Ok(env.new_string(answer)?.into())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_nextEvent<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    timeout_ms: jlong,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject<'caller>, BridgeError> {
        let app = crate::app()?;
        let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
        match app.next_event(timeout) {
            Some(event) => Ok(env.new_string(event)?.into()),
            None => Ok(JObject::null()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_coroom_android_Native_setSurface<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    surface: JObject<'caller>,
    width: jint,
    height: jint,
) {
    env.with_env(|env| -> Result<(), BridgeError> {
        let app = crate::app()?;
        let size = (
            u32::try_from(width).unwrap_or(0),
            u32::try_from(height).unwrap_or(0),
        );
        crate::surface::set(env, &surface, app.devices())?;
        *app.devices()
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = size;
        if let Some(guest) = app.guest() {
            guest.set_view(size.0, size.1);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

fn deadline_to_java(deadline: Option<u64>) -> jlong {
    deadline.map_or(-1, |ms| i64::try_from(ms).unwrap_or(i64::MAX))
}

fn event_at(event_time_ms: jlong) -> std::time::Instant {
    match crate::surface::uptime_ms() {
        Some(now) => coroom_session::input::android::event_instant(
            u64::try_from(event_time_ms).unwrap_or(0),
            now,
        ),
        None => std::time::Instant::now(),
    }
}

fn zeroize_bytes(bytes: Vec<u8>) -> coroom_session::account::Zeroizing<Vec<u8>> {
    coroom_session::account::Zeroizing::new(bytes)
}

mod images;
mod input;
mod pads;
