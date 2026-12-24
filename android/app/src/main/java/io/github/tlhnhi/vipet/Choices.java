package io.github.tlhnhi.vipet;

import android.content.Context;
import android.content.SharedPreferences;

/** What the user chose. Android keeps it until ViPet is uninstalled. */
final class Choices {
    /** How high the Dock is, in points. Android does not tell, so the user can change it. */
    private static final int DOCK_HEIGHT = 64;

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

    int dockHeight() {
        return saved.getInt("dock", DOCK_HEIGHT);
    }

    void setDockHeight(int points) {
        saved.edit().putInt("dock", points).apply();
    }
}
