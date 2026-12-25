package io.github.tlhnhi.vipet;

import android.content.Context;
import android.content.SharedPreferences;

/** What the user chose. Android keeps it until ViPet is uninstalled. */
final class Choices {
    /** How high the Dock is, in points. Android does not tell, so the user can change it. */
    private static final int DOCK_HEIGHT = 64;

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

    int volume() {
        return Math.max(0, Math.min(100, saved.getInt("volume", VOLUME)));
    }

    void setVolume(int percent) {
        saved.edit().putInt("volume", percent).apply();
    }

    int dockHeight() {
        return saved.getInt("dock", DOCK_HEIGHT);
    }

    void setDockHeight(int points) {
        saved.edit().putInt("dock", points).apply();
    }
}
