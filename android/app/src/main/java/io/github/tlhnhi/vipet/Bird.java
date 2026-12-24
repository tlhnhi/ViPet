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

    static native void step(long bird, float seconds, float[] out);

    static native void draw(long bird, ByteBuffer rgba);

    static native byte[] sound(long bird);

    static native void touch(long bird, int action, float x, float y);

    static native void setPaused(long bird, boolean paused);
}
