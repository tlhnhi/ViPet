package io.github.tlhnhi.vipet;

import android.content.Context;
import android.content.SharedPreferences;

/** What the user chose. Android keeps it until ViPet is uninstalled. */
final class Choices {
    /** How far above the bottom of the screen the bird walks at most, in points, and the steps of the slider. */
    static final int HIGHEST_GROUND = 240;
    static final int GROUND_STEP = 4;

    /** Of the bird, in percent. The same limits and steps as in core/src/settings.rs. */
    static final int SMALLEST = 50;
    static final int LARGEST = 100;
    static final int SIZE_STEP = 5;
    /** Smaller than on Windows: about as large as an app icon. */
    private static final int SIZE = 75;

    /** In percent. Louder than on Windows, because the speakers of phones are small. */
    private static final int VOLUME = 70;

    private final SharedPreferences saved;

    Choices(Context context) {
        saved = context.getSharedPreferences("choices", Context.MODE_PRIVATE);
    }

    boolean isMuted() {
        return saved.getBoolean("mute", false);
    }

    void setMuted(boolean muted) {
        saved.edit().putBoolean("mute", muted).apply();
    }

    int size() {
        return Math.max(SMALLEST, Math.min(LARGEST, saved.getInt("size", SIZE)));
    }

    void setSize(int percent) {
        saved.edit().putInt("size", percent).apply();
    }

    /** The size in words. The same as `size_label` in core/src/settings.rs. */
    static String sizeLabel(int percent) {
        return percent < 65 ? "Small" : percent < 90 ? "Medium" : "Big";
    }

    int volume() {
        return Math.max(0, Math.min(100, saved.getInt("volume", VOLUME)));
    }

    void setVolume(int percent) {
        saved.edit().putInt("volume", percent).apply();
    }

    /** In points above the bottom of the screen. (Before 2.2, "dock" was a height for the home screen only.) */
    int ground() {
        return Math.max(0, Math.min(HIGHEST_GROUND, saved.getInt("ground", 0)));
    }

    void setGround(int points) {
        saved.edit().putInt("ground", points).apply();
    }
}
