package io.github.tlhnhi.vipet;

import android.annotation.SuppressLint;
import android.content.Context;
import android.os.Build;
import android.view.inputmethod.InputMethodManager;
import java.lang.reflect.Method;

/** How high the keyboard is, for versions before Android 11, which have no official way to ask. */
final class KeyboardHeight {
    private final InputMethodManager keyboards;
    private Method height;

    @SuppressLint("PrivateApi")
    KeyboardHeight(Context context) {
        keyboards = (InputMethodManager) context.getSystemService(Context.INPUT_METHOD_SERVICE);
        if (Build.VERSION.SDK_INT < 30) {
            try {
                height = InputMethodManager.class.getMethod("getInputMethodWindowVisibleHeight");
            } catch (NoSuchMethodException e) {
                Report.log(context, "this phone does not tell where the keyboard is");
            }
        }
    }

    /** In pixels above the navigation bar, or 0 without a keyboard. */
    int now() {
        if (height == null) {
            return 0;
        }
        try {
            return Math.max(0, (Integer) height.invoke(keyboards));
        } catch (ReflectiveOperationException | RuntimeException e) {
            height = null; // It will not work the next time either.
            return 0;
        }
    }
}
