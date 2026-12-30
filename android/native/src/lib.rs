//! What `Bird.java` calls. Everything interesting is in `companion.rs`, which knows nothing about Java.

mod companion;

use companion::Companion;
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JClass, JFloatArray, JIntArray, JString};
use jni::sys::{jboolean, jbyteArray, jfloat, jint, jlong};
use std::ptr;

/// The bird behind the number that `create` returned.
///
/// # Safety
/// Java calls everything from its main thread, and nothing after `destroy`.
unsafe fn bird<'a>(handle: jlong) -> &'a mut Companion {
    // SAFETY: `create` made the pointer, and the caller promises that it still lives and that nothing else uses it.
    unsafe { &mut *(handle as *mut Companion) }
}

/// Writes the message of a panic to this file, because the app ends right after it.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_writePanicsTo(mut env: JNIEnv, _: JClass, file: JString) {
    if let Ok(file) = env.get_string(&file) {
        let file = String::from(file);
        std::panic::set_hook(Box::new(move |info| {
            let _ = std::fs::write(&file, info.to_string());
        }));
    }
}

fn write_picture_size(env: &JNIEnv, bird: &Companion, into: &JIntArray) {
    let (width, height) = bird.picture_size();
    let _ = env.set_int_array_region(into, 0, &[width as jint, height as jint]);
}

/// `size` is in percent. `pictures` receives the width and the height of the pictures.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_create(
    mut env: JNIEnv, _: JClass, density: jfloat, size: jint, seed: jlong,
    left: jfloat, top: jfloat, right: jfloat, ground: jfloat, pictures: JIntArray,
) -> jlong {
    match Companion::new(density, size, seed as u64, [left, top, right, ground]) {
        Ok(bird) => {
            write_picture_size(&env, &bird, &pictures);
            Box::into_raw(Box::new(bird)) as jlong
        }
        Err(problem) => {
            let _ = env.throw_new("java/lang/IllegalStateException", problem);
            0
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_destroy(_: JNIEnv, _: JClass, handle: jlong) {
    // SAFETY: made by `create`, and Java forgets the number now.
    drop(unsafe { Box::from_raw(handle as *mut Companion) });
}

/// Pictures have another size from now on, which `pictures` receives.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_setSize(
    mut env: JNIEnv, _: JClass, handle: jlong, size: jint, pictures: JIntArray,
) {
    // SAFETY: Java keeps the promises of `bird`.
    let bird = unsafe { bird(handle) };
    match bird.set_size(size) {
        Ok(()) => write_picture_size(&env, bird, &pictures),
        Err(problem) => {
            let _ = env.throw_new("java/lang/IllegalStateException", problem);
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_setArea(
    _: JNIEnv, _: JClass, handle: jlong, left: jfloat, top: jfloat, right: jfloat, ground: jfloat,
) {
    // SAFETY: Java keeps the promises of `bird`.
    unsafe { bird(handle) }.set_area([left, top, right, ground]);
}

/// `out` receives: x and y of the picture, seconds until the next step, whether the picture is
/// a new one, the sample rate and channels of a sound to play (0 for no sound), and x, y and opacity
/// of the feather (0 for no feather).
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_step(
    env: JNIEnv, _: JClass, handle: jlong, seconds: jfloat, out: JFloatArray,
) {
    // SAFETY: Java keeps the promises of `bird`.
    let step = unsafe { bird(handle) }.step(seconds);
    let (rate, channels) = step.sound.unwrap_or((0, 0));
    let new = if step.new_picture { 1.0 } else { 0.0 };
    let (x, y, opacity) = step.feather.unwrap_or_default();
    let all = [step.x, step.y, step.next, new, rate as f32, channels as f32, x, y, opacity];
    let _ = env.set_float_array_region(&out, 0, &all);
}

/// Copies the current picture into a direct buffer, as premultiplied RGBA.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_draw(env: JNIEnv, _: JClass, handle: jlong, buffer: JByteBuffer) {
    if let (Ok(start), Ok(size)) = (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) {
        // SAFETY: Java keeps the buffer until this returns, and nothing else uses it meanwhile.
        unsafe { bird(handle).draw(std::slice::from_raw_parts_mut(start, size)) };
    }
}

/// `size` receives the width and the height of the picture of a feather.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_featherSize(env: JNIEnv, _: JClass, handle: jlong, size: JIntArray) {
    // SAFETY: Java keeps the promises of `bird`.
    let (width, height) = unsafe { bird(handle) }.feather_size();
    let _ = env.set_int_array_region(&size, 0, &[width as jint, height as jint]);
}

/// Like `draw`, for the feather.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_drawFeather(env: JNIEnv, _: JClass, handle: jlong, buffer: JByteBuffer) {
    if let (Ok(start), Ok(size)) = (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) {
        // SAFETY: Java keeps the buffer until this returns, and nothing else uses it meanwhile.
        unsafe { bird(handle).draw_feather(std::slice::from_raw_parts_mut(start, size)) };
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_dropFeather(_: JNIEnv, _: JClass, handle: jlong) {
    // SAFETY: Java keeps the promises of `bird`.
    unsafe { bird(handle) }.drop_feather();
}

/// In percent.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_setVolume(_: JNIEnv, _: JClass, handle: jlong, volume: jint) {
    // SAFETY: Java keeps the promises of `bird`.
    unsafe { bird(handle) }.set_volume(volume);
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_chirp(_: JNIEnv, _: JClass, handle: jlong) {
    // SAFETY: Java keeps the promises of `bird`.
    unsafe { bird(handle) }.chirp();
}

/// The 16-bit samples of the sound that the last step asked for.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_sound(env: JNIEnv, _: JClass, handle: jlong) -> jbyteArray {
    // SAFETY: Java keeps the promises of `bird`.
    let samples = unsafe { bird(handle) }.take_sound();
    env.byte_array_from_slice(&samples).map_or(ptr::null_mut(), |array| array.into_raw())
}

/// `action` is one of `MotionEvent.ACTION_DOWN`, `ACTION_UP`, `ACTION_MOVE` and `ACTION_CANCEL`.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_touch(
    _: JNIEnv, _: JClass, handle: jlong, action: jint, x: jfloat, y: jfloat,
) {
    // SAFETY: Java keeps the promises of `bird`.
    let bird = unsafe { bird(handle) };
    match action {
        0 => bird.finger_down(x, y),
        1 => bird.finger_up(true),
        2 => bird.finger_moved(x, y),
        3 => bird.finger_up(false),
        _ => {}
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_tlhnhi_vipet_Bird_setPaused(_: JNIEnv, _: JClass, handle: jlong, paused: jboolean) {
    // SAFETY: Java keeps the promises of `bird`.
    unsafe { bird(handle) }.set_paused(paused != 0);
}
