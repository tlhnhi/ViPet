package io.github.tlhnhi.vipet;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Insets;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.graphics.Rect;
import android.os.Build;
import android.view.Display;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.WindowMetrics;

/** Knows which part of the screen the bird lives in: above the bars, the keyboard, and the Dock of the home screen. */
final class ScreenArea {
    private final Context context;
    private final WindowManager windows;
    private final Display display;
    private final Choices choices;
    private final KeyboardHeight keyboard;
    private final HomeWatcher homeWatcher;
    /** Invisible, as high as the screen and one pixel wide: it learns where the bars and the keyboard are. */
    private View feeler;
    private boolean home;
    /** The user is choosing the height of the Dock, so the bird shows it. */
    private boolean showsDock;

    ScreenArea(Context context, WindowManager windows, Display display, Choices choices) {
        this.context = context;
        this.windows = windows;
        this.display = display;
        this.choices = choices;
        keyboard = new KeyboardHeight(context);
        homeWatcher = new HomeWatcher(context);
    }

    /** Calls `changed` when the bars or the keyboard may have moved. `context` and `type` are for windows. */
    @SuppressLint("RtlHardcoded")
    void addFeeler(Context context, int type, Runnable changed) {
        WindowManager.LayoutParams thin = new WindowManager.LayoutParams(
                1, WindowManager.LayoutParams.MATCH_PARENT, type,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
                PixelFormat.TRANSLUCENT);
        thin.gravity = Gravity.LEFT | Gravity.TOP;
        thin.alpha = 0; // Android 12 blocks touches that go through a window that can be seen.
        thin.setTitle("ViPet feeler");
        if (Build.VERSION.SDK_INT >= 30) {
            // Android tells only the windows behind the keyboard where it is. This puts the feeler there.
            thin.flags |= WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM;
            thin.setFitInsetsTypes(0);
            thin.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        }
        View added = new View(context);
        try {
            windows.addView(added, thin);
        } catch (WindowManager.BadTokenException | SecurityException e) {
            Report.log(this.context, "no feeler: " + e.getMessage());
            return;
        }
        feeler = added;
        feeler.setOnApplyWindowInsetsListener((view, insets) -> {
            view.post(changed);
            return insets;
        });
        feeler.getViewTreeObserver().addOnGlobalLayoutListener(changed::run);
    }

    void removeFeeler() {
        if (feeler != null) {
            windows.removeViewImmediate(feeler);
            feeler = null;
        }
    }

    void lookForHome() {
        home = homeWatcher.isHome();
    }

    void showDock(boolean shows) {
        showsDock = shows;
    }

    /** The bottom is the ground that the bird walks on. `bird` is its view, or null before there is one. */
    Rect read(View bird) {
        return Build.VERSION.SDK_INT >= 30 ? readInsets() : readFrame(feeler != null ? feeler : bird);
    }

    /** For Android 11 and later. */
    @SuppressLint("NewApi")
    private Rect readInsets() {
        WindowMetrics metrics = windows.getMaximumWindowMetrics();
        Rect area = new Rect(metrics.getBounds());
        Insets bars = metrics.getWindowInsets().getInsetsIgnoringVisibility(
                WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
        area.left += bars.left;
        area.top += bars.top;
        area.right -= bars.right;
        area.bottom -= bars.bottom;
        int keyboardTop = area.bottom;
        WindowInsets now = feeler == null ? null : feeler.getRootWindowInsets();
        if (now != null && now.isVisible(WindowInsets.Type.ime())) {
            keyboardTop = metrics.getBounds().bottom - now.getInsets(WindowInsets.Type.ime()).bottom;
        }
        return withGround(area, keyboardTop);
    }

    /** For older versions. `source` is a view in a window, which knows what the bars leave free. */
    private Rect readFrame(View source) {
        Point size = new Point();
        display.getSize(size);
        Rect area = new Rect(0, 0, size.x, size.y);
        if (source != null && source.isAttachedToWindow()) {
            Rect visible = new Rect();
            source.getWindowVisibleDisplayFrame(visible);
            Point whole = new Point();
            display.getRealSize(whole);
            // Some versions answer with a huge area for windows like this one.
            if (visible.width() > 0 && visible.height() > 0 && visible.right <= whole.x && visible.bottom <= whole.y) {
                area = visible;
            }
        }
        return withGround(area, area.bottom - keyboard.now());
    }

    /** Raises the bottom of the area to the top of the keyboard or the Dock, whichever is higher. */
    private Rect withGround(Rect area, int keyboardTop) {
        int ground = Math.min(area.bottom, keyboardTop);
        boolean upright = area.height() > area.width();
        if ((home || showsDock) && upright) {
            float density = context.getResources().getDisplayMetrics().density;
            ground = Math.min(ground, area.bottom - Math.round(choices.dockHeight() * density));
        }
        area.bottom = ground;
        return area;
    }
}
