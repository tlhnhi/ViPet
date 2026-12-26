package io.github.tlhnhi.vipet;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.DashPathEffect;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.drawable.BitmapDrawable;
import android.view.View;

/** A small phone that shows how high the bird walks. */
@SuppressLint("ViewConstructor")
final class GroundPicture extends View {
    private static final int WIDTH = 112;
    private static final int HEIGHT = 184;
    /** The highest ground is at 40% of the picture, about where it is on a phone. */
    private static final float SCALE = 0.3f;
    private static final int[] APPS = {0xFF1F78AB, 0xFFFA968A, 0xFFF4C542, 0xFFFFFFFF};

    private final Style style;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final RectF place = new RectF();
    private final Path path = new Path();
    private final Bitmap bird;
    private int ground;
    private int size;

    GroundPicture(Context context, Style style) {
        super(context);
        this.style = style;
        bird = ((BitmapDrawable) context.getDrawable(R.drawable.bird)).getBitmap();
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    /** `ground` is in points, and `size` in percent. */
    void show(int ground, int size) {
        this.ground = ground;
        this.size = size;
        invalidate();
    }

    @Override
    protected void onMeasure(int width, int height) {
        setMeasuredDimension(style.px(WIDTH), style.px(HEIGHT));
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float point = getWidth() / (float) WIDTH;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(Style.SKY);
        place.set(2 * point, 2 * point, getWidth() - 2 * point, getHeight() - 2 * point);
        canvas.drawRoundRect(place, 16 * point, 16 * point, paint);
        for (int i = 0; i < APPS.length; i++) {
            paint.setColor(APPS[i]);
            float left = (12 + i * 24) * point;
            place.set(left, getHeight() - 30 * point, left + 17 * point, getHeight() - 13 * point);
            canvas.drawRoundRect(place, 5 * point, 5 * point, paint);
        }
        float feet = getHeight() - (5 + ground * SCALE) * point;
        paint.setStyle(Paint.Style.STROKE);
        paint.setColor(Style.ACCENT);
        paint.setStrokeWidth(2 * point);
        paint.setPathEffect(new DashPathEffect(new float[] {5 * point, 4 * point}, 0));
        canvas.save();
        // At the bottom, the line must not leave the round corners of the phone.
        place.set(2 * point, 2 * point, getWidth() - 2 * point, getHeight() - 2 * point);
        path.rewind();
        path.addRoundRect(place, 16 * point, 16 * point, Path.Direction.CW);
        canvas.clipPath(path);
        // Before Android 9, `drawLine` ignores the dashes.
        path.rewind();
        path.moveTo(4 * point, feet);
        path.lineTo(getWidth() - 4 * point, feet);
        canvas.drawPath(path, paint);
        canvas.restore();
        paint.setPathEffect(null);
        float side = 58 * point * size / 75;
        float left = (getWidth() - side) / 2;
        float top = feet - side * BuildConfig.BASELINE / bird.getHeight();
        place.set(left, top, left + side * bird.getWidth() / bird.getHeight(), top + side);
        canvas.drawBitmap(bird, null, place, paint);
        paint.setColor(Style.INK);
        paint.setStrokeWidth(4 * point);
        place.set(2 * point, 2 * point, getWidth() - 2 * point, getHeight() - 2 * point);
        canvas.drawRoundRect(place, 16 * point, 16 * point, paint);
    }
}
