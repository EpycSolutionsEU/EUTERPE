//! JNI entry points for the Android companion app.
//!
//! Android cannot import a plain C ABI the way iOS can, so this module adds a
//! very thin JNI layer on top of [`crate::ffi`]. Every function here simply
//! forwards to the shared implementation, so the Android and iOS apps exercise
//! exactly the same code path.
//!
//! The symbols match the Kotlin object `com.epycsolutions.euterpe.core.Native`
//! in `apps/mobile/android`; the library is built as a `cdylib` and shipped as
//! `libeuterpe_core.so` inside the APK.

use jni::objects::{JObject, JString};
use jni::sys::{jint, jstring};
use jni::JNIEnv;

use crate::ffi;

/// Build a Java string, or return `null` when there is nothing to report.
fn to_jstring(env: &mut JNIEnv, value: Option<String>) -> jstring {
    match value {
        Some(text) => match env.new_string(text) {
            Ok(text) => text.into_raw(),
            Err(_) => std::ptr::null_mut(),
        },
        None => std::ptr::null_mut(),
    }
}

/// Read a Java string into a Rust `String`; `Err` maps to the `-2` code used by
/// [`ffi::apply_command`] for malformed input.
fn read_jstring(env: &mut JNIEnv, value: &JString) -> Result<String, i32> {
    env.get_string(value)
        .map(String::from)
        .map_err(|_| -2)
}

/// `Native.version()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_version<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, Some(crate::host::APP_VERSION.to_string()))
}

/// `Native.platform()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_platform<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, Some(crate::host::platform_name().to_string()))
}

/// `Native.identityJson()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_identityJson<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, ffi::identity_json())
}

/// `Native.capabilitiesJson()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_capabilitiesJson<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, ffi::capabilities_json())
}

/// `Native.snapshotJson()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_snapshotJson<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, ffi::snapshot_json())
}

/// `Native.channelsJson()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_channelsJson<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, ffi::channels_json())
}

/// `Native.applyCommand(channel, command)`; see [`ffi::apply_command`] for the
/// non-zero return codes.
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_applyCommand<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    channel: JString<'local>,
    command: JString<'local>,
) -> jint {
    let channel = match read_jstring(&mut env, &channel) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let command = match read_jstring(&mut env, &command) {
        Ok(value) => value,
        Err(code) => return code,
    };
    ffi::apply_command(&channel, &command)
}

/// `Native.setDataDir(path)` — must run before any other call.
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_setDataDir<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    path: JString<'local>,
) -> jint {
    match read_jstring(&mut env, &path) {
        Ok(path) => ffi::set_data_dir(&path),
        Err(code) => code,
    }
}

/// `Native.discoverJson(timeoutMs)`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_discoverJson<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    timeout_ms: jint,
) -> jstring {
    let timeout = u64::try_from(timeout_ms).unwrap_or(1500);
    to_jstring(&mut env, ffi::discover_json(timeout))
}

/// `Native.connect(address, pin)` — `pin` may be null when a token is stored.
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_connect<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    address: JString<'local>,
    pin: JString<'local>,
) -> jint {
    let address = match read_jstring(&mut env, &address) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let pin = if pin.is_null() {
        None
    } else {
        read_jstring(&mut env, &pin).ok()
    };
    ffi::connect(&address, pin.as_deref())
}

/// `Native.disconnect()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_disconnect<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jint {
    ffi::disconnect()
}

/// `Native.peerJson()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_peerJson<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, ffi::peer_json())
}

/// `Native.remoteSnapshotJson()`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_remoteSnapshotJson<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    to_jstring(&mut env, ffi::remote_snapshot_json())
}

/// `Native.remoteCommand(channel, command)`
#[no_mangle]
pub extern "system" fn Java_com_epycsolutions_euterpe_core_Native_remoteCommand<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    channel: JString<'local>,
    command: JString<'local>,
) -> jint {
    let channel = match read_jstring(&mut env, &channel) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let command = match read_jstring(&mut env, &command) {
        Ok(value) => value,
        Err(code) => return code,
    };
    ffi::remote_command(&channel, &command)
}
