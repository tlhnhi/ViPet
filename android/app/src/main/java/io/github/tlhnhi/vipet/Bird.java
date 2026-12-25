package io.github.tlhnhi.vipet;

import java.nio.ByteBuffer;

/** The Rust half, see android/native. All of it is for the main thread only. */
final class Bird {
    static {
        System.loadLibrary("vipet_android");
    }

    private Bird() {}

    static native void writePanicsTo(String file);

    /** `size` is in percent. `pictures` receives the width and the height of what `draw` writes. */
    static native long create(
            float density, int size, long seed, float left, float top, float right, float ground, int[] pictures);

    /** The same for a bird that is already there. */
    static native void setSize(long bird, int size, int[] pictures);

    static native void destroy(long bird);

    static native void setArea(long bird, float left, float top, float right, float ground);

    /** What `step` writes, and where. The rate is 0 without a sound; see `Java_..._step` in lib.rs. */
    static final int X = 0;
    static final int Y = 1;
    static final int SECONDS = 2;
    static final int NEW_PICTURE = 3;
    static final int SOUND_RATE = 4;
    static final int SOUND_CHANNELS = 5;
    static final int FEATHER_X = 6;
    static final int FEATHER_Y = 7;
    /** 0 without a feather. */
    static final int FEATHER_OPACITY = 8;
    static final int STEP_SIZE = 9;

    static native void step(long bird, float seconds, float[] out);

    static native void draw(long bird, ByteBuffer rgba);

    /** `size` receives the width and the height of what `drawFeather` writes, or 0 for a bird without feathers. */
    static native void featherSize(long bird, int[] size);

    static native void drawFeather(long bird, ByteBuffer rgba);

    static native void dropFeather(long bird);

    static native byte[] sound(long bird);

    /** In percent. */
    static native void setVolume(long bird, int percent);

    /** Makes a sound with the next step. */
    static native void chirp(long bird);

    static native void touch(long bird, int action, float x, float y);

    static native void setPaused(long bird, boolean paused);
}
