package io.github.tlhnhi.vipet;

import android.annotation.SuppressLint;
import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.SeekBar;
import android.widget.TextView;

/** How the page looks. The colors are named by what they are for, and are the same as in the Windows settings. */
@SuppressLint("ViewConstructor")
final class Style {
    static final int SKY = 0xFFCDE9F5;
    static final int PAGE = 0xFFEAF3F8;
    static final int CARD = Color.WHITE;
    static final int INK = 0xFF2F2B34;
    static final int SOFT_INK = 0xFF5B6670;
    static final int ACCENT = 0xFF1C5170;
    static final int WARNING = 0xFFA33A2C;
    private static final int FILLED = 0xFF1F78AB;
    private static final int TRACK = 0xFF7D8C97;
    private static final int PRESSED = 0x332F2B34;

    /** The smallest height of what a finger must hit, in points. */
    private static final int TOUCH = 48;

    private final Context context;
    private final float density;

    Style(Context context) {
        this.context = context;
        density = context.getResources().getDisplayMetrics().density;
    }

    int px(float points) {
        return Math.round(points * density);
    }

    LinearLayout column(int gap) {
        LinearLayout column = new LinearLayout(context);
        column.setOrientation(LinearLayout.VERTICAL);
        space(column, gap);
        return column;
    }

    /** Keeps `gap` points between what is shown in it. */
    void space(LinearLayout group, int gap) {
        GradientDrawable nothing = new GradientDrawable();
        nothing.setSize(px(gap), px(gap));
        group.setDividerDrawable(nothing);
        group.setShowDividers(LinearLayout.SHOW_DIVIDER_MIDDLE);
    }

    LinearLayout card(LinearLayout page) {
        LinearLayout card = column(8);
        card.setBackground(round(CARD, 20));
        card.setPadding(px(20), px(18), px(20), px(18));
        page.addView(card);
        return card;
    }

    /** With no `group`, the caller adds it. */
    TextView text(LinearLayout group, String text, int size, int color) {
        TextView view = new TextView(context);
        view.setText(text);
        view.setTextSize(size);
        view.setTextColor(color);
        view.setLineSpacing(0, 1.1f);
        if (group != null) {
            group.addView(view);
        }
        return view;
    }

    TextView heading(LinearLayout group, String text, int size) {
        TextView view = text(group, text, size, INK);
        view.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        if (Build.VERSION.SDK_INT >= 28) {
            view.setAccessibilityHeading(true);
        }
        return view;
    }

    /** The name of a setting, and its value at the other end of the line. */
    TextView setting(LinearLayout card, String name) {
        LinearLayout line = new LinearLayout(context);
        line.addView(heading(null, name, 18), new LinearLayout.LayoutParams(0, -2, 1));
        TextView value = text(line, "", 16, ACCENT);
        value.setGravity(Gravity.END);
        card.addView(line);
        return value;
    }

    Button button(int back, int ink, View.OnClickListener action) {
        Button button = new Button(context);
        button.setAllCaps(false);
        button.setTextSize(16);
        button.setTextColor(ink);
        button.setBackground(new RippleDrawable(ColorStateList.valueOf(PRESSED), round(back, TOUCH / 2f), null));
        button.setStateListAnimator(null); // No shadow.
        button.setMinimumHeight(px(TOUCH));
        button.setMinHeight(px(TOUCH));
        button.setMinimumWidth(0);
        button.setMinWidth(0);
        button.setPadding(px(12), px(8), px(12), px(8));
        button.setOnClickListener(action);
        return button;
    }

    SeekBar slider(LinearLayout card, int max) {
        SeekBar slider = new SeekBar(context);
        slider.setMax(max);
        slider.setProgressTintList(ColorStateList.valueOf(FILLED));
        slider.setProgressBackgroundTintList(ColorStateList.valueOf(TRACK));
        GradientDrawable knob = new GradientDrawable();
        knob.setShape(GradientDrawable.OVAL);
        knob.setColor(ACCENT);
        knob.setStroke(px(3), CARD);
        knob.setSize(px(26), px(26));
        slider.setThumb(knob);
        slider.setSplitTrack(false);
        slider.setThumbOffset(px(13));
        slider.setPadding(px(13), 0, px(13), 0);
        slider.setMinimumHeight(px(TOUCH));
        card.addView(slider, new LinearLayout.LayoutParams(-1, px(TOUCH)));
        return slider;
    }

    /** Texts under a slider, from its left end to its right end. */
    void marks(LinearLayout card, String... names) {
        LinearLayout line = new LinearLayout(context);
        // The slider says the same to screen readers.
        line.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        for (int i = 0; i < names.length; i++) {
            TextView mark = text(null, names[i], 14, SOFT_INK);
            mark.setGravity(i == 0 ? Gravity.START : i == names.length - 1 ? Gravity.END : Gravity.CENTER);
            line.addView(mark, new LinearLayout.LayoutParams(0, -2, 1));
        }
        card.addView(line);
    }

    /** Tells screen readers what a slider is and where it stands, in words. */
    static void describe(SeekBar slider, String name, String value) {
        if (Build.VERSION.SDK_INT >= 30) {
            slider.setContentDescription(name);
            slider.setStateDescription(value); // Otherwise they say how far along it is, in percent.
        } else {
            slider.setContentDescription(name + ", " + value);
        }
    }

    private Drawable round(int color, float radius) {
        GradientDrawable shape = new GradientDrawable();
        // In this order: Android 7 looks for round corners only when it gets the color. Without them, the highlight
        // of a button would be a rectangle.
        shape.setCornerRadius(px(radius));
        shape.setColor(color);
        return shape;
    }
}
