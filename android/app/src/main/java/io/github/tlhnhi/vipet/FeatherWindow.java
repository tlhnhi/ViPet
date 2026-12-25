package io.github.tlhnhi.vipet;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.hardware.input.InputManager;
import android.os.Build;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.ImageView;
import java.nio.ByteBuffer;

/** A small window for the feather that is falling. It is always there, and cannot be seen without a feather. */
final class FeatherWindow {
    private final WindowManager windows;
    private final ImageView view;
    private final WindowManager.LayoutParams place;
    /** Android 12 blocks touches that go through a window that is less transparent than this. */
    private final float mostOpacity;

    /** Add it before the bird, so that it is behind the bird. */
    @SuppressLint("RtlHardcoded")
    FeatherWindow(Context context, WindowManager windows, int type) {
        this.windows = windows;
        mostOpacity = Build.VERSION.SDK_INT >= 31
                ? context.getSystemService(InputManager.class).getMaximumObscuringOpacityForTouch() : 1;
        view = new ImageView(context);
        view.setScaleType(ImageView.ScaleType.FIT_XY);
        place = new WindowManager.LayoutParams(
                1, 1, type,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT);
        place.gravity = Gravity.LEFT | Gravity.TOP;
        place.alpha = 0;
        place.setTitle("ViPet feather");
        if (Build.VERSION.SDK_INT >= 30) {
            place.setFitInsetsTypes(0);
            place.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        } else if (Build.VERSION.SDK_INT >= 28) {
            place.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
        windows.addView(view, place);
    }

    /** Takes the picture of a bird that is new or has a new size. `zoom` is screen pixels for each of its pixels. */
    void readPicture(long bird, float zoom) {
        int[] size = new int[2];
        Bird.featherSize(bird, size);
        if (size[0] == 0) {
            return; // This character has no feathers.
        }
        ByteBuffer pixels = ByteBuffer.allocateDirect(size[0] * size[1] * 4);
        Bird.drawFeather(bird, pixels);
        pixels.rewind();
        Bitmap picture = Bitmap.createBitmap(size[0], size[1], Bitmap.Config.ARGB_8888);
        picture.copyPixelsFromBuffer(pixels);
        view.setImageBitmap(picture);
        place.width = Math.round(size[0] * zoom);
        place.height = Math.round(size[1] * zoom);
        windows.updateViewLayout(view, place);
    }

    /** `opacity` is from 0 to 1, and 0 hides it. */
    void show(int x, int y, float opacity) {
        float alpha = opacity * mostOpacity;
        if (alpha == place.alpha && (alpha == 0 || x == place.x && y == place.y)) {
            return;
        }
        if (alpha > 0) {
            place.x = x;
            place.y = y;
        }
        place.alpha = alpha;
        windows.updateViewLayout(view, place);
    }

    void remove() {
        windows.removeViewImmediate(view);
    }
}
