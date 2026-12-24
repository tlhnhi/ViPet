package io.github.tlhnhi.vipet;

import java.nio.ByteBuffer;

/** The Rust half, see android/native. All of it is for the main thread only. */
final class Bird {
    static {
        System.loadLibrary("vipet_android");
    }

    private Bird() {}

    static native void writePanicsTo(String file);

    static native long create(
            float density, long seed, float left, float top, float right, float ground, int[] size);

    static native void destroy(long bird);

    static native void setArea(long bird, float left, float top, float right, float ground);

    /** What `step` writes, and where. The rate is 0 without a sound; see `Java_..._step` in lib.rs. */
    static final int X = 0;
    static final int Y = 1;
    static final int SECONDS = 2;
    static final int NEW_PICTURE = 3;
    static final int SOUND_RATE = 4;
    static final int SOUND_CHANNELS = 5;
    static final int STEP_SIZE = 6;

    static native void step(long bird, float seconds, float[] out);

    static native void draw(long bird, ByteBuffer rgba);

    static native byte[] sound(long bird);

    static native void touch(long bird, int action, float x, float y);

    static native void setPaused(long bird, boolean paused);
}
