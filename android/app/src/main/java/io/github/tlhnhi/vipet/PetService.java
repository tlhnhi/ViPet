package io.github.tlhnhi.vipet;

import android.annotation.SuppressLint;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.hardware.display.DisplayManager;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.provider.Settings;
import android.view.Display;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import java.nio.ByteBuffer;

/** Keeps the bird on the screen, in one small window over the other apps. */
public final class PetService extends Service {
    static final String PAUSE = "pause";
    static final String MUTE = "mute";
    static final String QUIT = "quit";

    /** Milliseconds between looks for the home screen, and for the keyboard on older versions. */
    private static final int LOOK_FOR_HOME = 1000;

    /**
     * Milliseconds between looks whether the screen is on again. They do not wake the phone: this time only
     * passes while its processor runs anyway.
     */
    private static final int LOOK_FOR_LIGHT = 3000;

    /** Milliseconds with the screen off after which the bird goes to its nest, and the app ends. */
    private static final int WAITS_FOR_YOU = 60_000;

    /** Milliseconds that the slider must rest first, because loading the pictures again takes a moment. */
    private static final int BEFORE_NEW_SIZE = 80;

    /** The one that is running, or null. For the main thread only. */
    static PetService running;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable nextStep = this::step;
    private final Runnable nextLook = this::lookForHome;
    private final Runnable nextLight = this::lookForLight;
    private final Runnable missedMessage = () -> Report.log(this, "woke up without a message from Android");
    private final Runnable newSize = this::resize;
    private final float[] result = new float[Bird.STEP_SIZE];
    private Choices choices;
    private Speaker speaker;
    private PowerManager power;
    private WindowManager windows;
    private WindowManager.LayoutParams place;
    /** Screen pixels for each pixel of the pictures. */
    private float zoom;
    private BirdView view;
    private FeatherWindow feather;
    private ScreenArea screen;
    private Rect lastArea = new Rect();
    private Bitmap picture;
    private ByteBuffer pixels;
    private long bird;
    private long lastStep;
    private boolean paused;
    private boolean asleep;
    /** When the screen went off. This clock also runs while the phone sleeps or freezes the app. */
    private long darkSince;

    static boolean isAllowed(Context context) {
        return Build.VERSION.SDK_INT < 23 || Settings.canDrawOverlays(context);
    }

    static void send(Context context, String action) {
        Intent intent = new Intent(context, PetService.class).setAction(action);
        if (Build.VERSION.SDK_INT >= 26 && running == null) {
            context.startForegroundService(intent);
        } else {
            context.startService(intent);
        }
    }

    boolean isPaused() {
        return paused;
    }

    boolean isMuted() {
        return choices.isMuted();
    }

    String describeSound() {
        return speaker.describe();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public void onCreate() {
        super.onCreate();
        running = this;
        Report.catchCrashes(this);
        choices = new Choices(this);
        speaker = new Speaker(this, choices);
        IntentFilter onAndOff = new IntentFilter(Intent.ACTION_SCREEN_OFF);
        onAndOff.addAction(Intent.ACTION_SCREEN_ON);
        registerReceiver(screenChanged, onAndOff);
        power = (PowerManager) getSystemService(POWER_SERVICE);
        asleep = !power.isInteractive();
        if (asleep) {
            darkSince = SystemClock.elapsedRealtime();
            handler.postDelayed(nextLight, LOOK_FOR_LIGHT);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        // Android ends the app if this does not happen right after every start.
        showNotification();
        PetNotification.hideNest(this);
        String action = intent == null ? null : intent.getAction();
        if (QUIT.equals(action) || !isAllowed(this)) {
            Report.log(this, QUIT.equals(action) ? "quit" : "stopped: not allowed over other apps");
            stopForeground(true);
            stopSelf();
            return START_NOT_STICKY;
        }
        if (view == null) {
            Report.log(this, intent == null ? "started again by Android" : "started");
            if (!showBird()) {
                stopForeground(true);
                stopSelf();
                return START_NOT_STICKY;
            }
        }
        if (PAUSE.equals(action)) {
            paused = !paused;
            Bird.setPaused(bird, paused);
            speaker.stop();
            stepNow();
        } else if (MUTE.equals(action)) {
            choices.setMuted(!isMuted());
            speaker.stop();
        }
        showNotification();
        MainActivity.refresh();
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        handler.removeCallbacksAndMessages(null);
        unregisterReceiver(screenChanged);
        speaker.stop();
        if (view != null) {
            windows.removeViewImmediate(view);
            view = null;
        }
        if (feather != null) {
            feather.remove();
            feather = null;
        }
        if (screen != null) {
            screen.removeFeeler();
        }
        if (bird != 0) {
            Bird.destroy(bird);
            bird = 0;
        }
        running = null;
        MainActivity.refresh();
        super.onDestroy();
    }

    @SuppressLint("RtlHardcoded")
    private boolean showBird() {
        Display display = ((DisplayManager) getSystemService(DISPLAY_SERVICE)).getDisplay(Display.DEFAULT_DISPLAY);
        int type = Build.VERSION.SDK_INT >= 26
                ? WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY : WindowManager.LayoutParams.TYPE_PHONE;
        Context context = createDisplayContext(display);
        if (Build.VERSION.SDK_INT >= 30) {
            context = context.createWindowContext(type, null);
        }
        windows = (WindowManager) context.getSystemService(WINDOW_SERVICE);
        float density = getResources().getDisplayMetrics().density;
        screen = new ScreenArea(this, windows, display, choices);
        Rect area = screen.read(null);
        int[] pictures = new int[2];
        bird = Bird.create(density, choices.size(), System.nanoTime(),
                area.left, area.top, area.right, area.bottom, pictures);
        Bird.setVolume(bird, choices.volume());
        // The Rust half makes pictures of at most two pixels for each point.
        zoom = density / Math.min(density, 2f);
        place = new WindowManager.LayoutParams(
                0, 0, type,
                // Never takes the keyboard, and measures from the corner of the whole screen.
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT);
        makeRoomFor(pictures);
        place.gravity = Gravity.LEFT | Gravity.TOP;
        place.setTitle("ViPet bird");
        if (Build.VERSION.SDK_INT >= 30) {
            place.setFitInsetsTypes(0);
            place.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        } else if (Build.VERSION.SDK_INT >= 28) {
            place.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
        view = new BirdView(context);
        takeStep();
        screen.addFeeler(context, type, this::areaMayHaveChanged); // First, so that the bird is above it.
        try {
            feather = new FeatherWindow(context, windows, type);
            feather.readPicture(bird, zoom);
            windows.addView(view, place);
        } catch (WindowManager.BadTokenException | SecurityException e) {
            Report.log(this, "Android refused the window: " + e.getMessage());
            view = null;
            return false;
        }
        view.post(this::updateArea); // Older versions tell the exact area only once there is a window.
        lookForHome();
        return true;
    }

    /** Prepares for pictures of this width and height. */
    private void makeRoomFor(int[] pictures) {
        picture = Bitmap.createBitmap(pictures[0], pictures[1], Bitmap.Config.ARGB_8888);
        pixels = ByteBuffer.allocateDirect(pictures[0] * pictures[1] * 4);
        place.width = Math.round(pictures[0] * zoom);
        place.height = Math.round(pictures[1] * zoom);
    }

    /** The user chose another size. */
    void sizeChanged() {
        handler.removeCallbacks(newSize);
        handler.postDelayed(newSize, BEFORE_NEW_SIZE);
    }

    private void resize() {
        if (view == null) {
            return;
        }
        int[] pictures = new int[2];
        Bird.setSize(bird, choices.size(), pictures);
        makeRoomFor(pictures);
        if (feather != null) {
            feather.readPicture(bird, zoom);
        }
        lastStep = SystemClock.uptimeMillis(); // The bird must not jump by the time that this took.
        // Also while the screen is off, because the new window needs its new picture.
        handler.removeCallbacks(nextStep);
        takeStep();
        if (view.isAttachedToWindow()) {
            windows.updateViewLayout(view, place);
        }
    }

    /** The user is moving the slider, or let go of it and wants to hear the result. */
    void volumeChanged(boolean done) {
        if (view == null) {
            return;
        }
        Bird.setVolume(bird, choices.volume());
        if (done) {
            Bird.chirp(bird);
            stepNow();
        }
    }

    private void lookForHome() {
        handler.removeCallbacks(nextLook);
        if (view == null || asleep) {
            return;
        }
        if (!power.isInteractive()) {
            fallAsleep();
            return;
        }
        screen.lookForHome();
        areaMayHaveChanged();
        handler.postDelayed(nextLook, LOOK_FOR_HOME);
    }

    void showDock(boolean shows) {
        if (screen != null) {
            screen.showDock(shows);
            areaMayHaveChanged();
        }
    }

    private void updateArea() {
        if (view != null) {
            Rect area = screen.read(view);
            lastArea = area;
            Bird.setArea(bird, area.left, area.top, area.right, area.bottom);
            stepNow();
        }
    }

    private void areaMayHaveChanged() {
        if (view != null && !screen.read(view).equals(lastArea)) {
            updateArea();
        }
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
        super.onConfigurationChanged(configuration);
        updateArea();
        handler.postDelayed(this::updateArea, 500); // The bars may still be moving now.
    }

    private final BroadcastReceiver screenChanged = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            handler.removeCallbacks(missedMessage);
            // A message can come late, so what counts is how the screen is now.
            if (power.isInteractive()) {
                wakeUp();
            } else {
                fallAsleep();
            }
        }
    };

    private void fallAsleep() {
        if (!asleep) {
            asleep = true;
            darkSince = SystemClock.elapsedRealtime();
        }
        handler.removeCallbacks(nextStep);
        handler.removeCallbacks(nextLook);
        handler.removeCallbacks(nextLight);
        handler.postDelayed(nextLight, LOOK_FOR_LIGHT);
        speaker.stop();
        if (view != null) {
            Bird.dropFeather(bird);
            feather.show(0, 0, 0);
        }
    }

    private void wakeUp() {
        handler.removeCallbacks(nextLight);
        if (!asleep) {
            return;
        }
        if (waitedTooLong()) { // The phone slept or froze the app, so that it could not go earlier.
            goToNest();
            return;
        }
        asleep = false;
        lastStep = SystemClock.uptimeMillis();
        if (view != null) {
            view.invalidate(); // Android may have thrown the picture away meanwhile.
        }
        updateArea();
        lookForHome();
    }

    /** Some phones freeze apps while they are locked, and the message that the screen is on can get lost. */
    private void lookForLight() {
        if (power.isInteractive()) {
            handler.postDelayed(missedMessage, 2 * LOOK_FOR_LIGHT); // Unless it is only a little late.
            wakeUp();
        } else if (waitedTooLong()) {
            goToNest();
        } else {
            handler.postDelayed(nextLight, LOOK_FOR_LIGHT);
        }
    }

    private boolean waitedTooLong() {
        return SystemClock.elapsedRealtime() - darkSince >= WAITS_FOR_YOU;
    }

    /** Ends the app, and leaves a notification that brings the bird back. */
    private void goToNest() {
        long seconds = (SystemClock.elapsedRealtime() - darkSince) / 1000;
        Report.log(this, "went to its nest, " + seconds + " seconds after the screen went off");
        handler.removeCallbacksAndMessages(null);
        stopForeground(true);
        PetNotification.showNest(this);
        stopSelf();
    }

    private void stepNow() {
        handler.removeCallbacks(nextStep);
        step();
    }

    private void step() {
        if (view == null || asleep) {
            return;
        }
        int x = place.x;
        int y = place.y;
        takeStep();
        if ((place.x != x || place.y != y) && view.isAttachedToWindow()) {
            windows.updateViewLayout(view, place);
        }
    }

    private void takeStep() {
        long now = SystemClock.uptimeMillis();
        Bird.step(bird, lastStep == 0 ? 0 : (now - lastStep) / 1000f, result);
        lastStep = now;
        place.x = (int) result[Bird.X];
        place.y = (int) result[Bird.Y];
        if (result[Bird.NEW_PICTURE] != 0) {
            pixels.rewind();
            Bird.draw(bird, pixels);
            pixels.rewind();
            picture.copyPixelsFromBuffer(pixels);
            view.invalidate();
        }
        if (feather != null) {
            feather.show((int) result[Bird.FEATHER_X], (int) result[Bird.FEATHER_Y], result[Bird.FEATHER_OPACITY]);
        }
        if (result[Bird.SOUND_RATE] != 0) {
            speaker.play(Bird.sound(bird), (int) result[Bird.SOUND_RATE], (int) result[Bird.SOUND_CHANNELS]);
        }
        if (!asleep) {
            handler.postDelayed(nextStep, Math.max(1, (long) Math.ceil(result[Bird.SECONDS] * 1000)));
        }
    }

    private final class BirdView extends View {
        private final Paint smooth = new Paint(Paint.FILTER_BITMAP_FLAG);
        private final Rect whole = new Rect();

        BirdView(Context context) {
            super(context);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            whole.set(0, 0, getWidth(), getHeight());
            canvas.drawBitmap(picture, null, whole, smooth);
        }

        @SuppressLint("ClickableViewAccessibility")
        @Override
        public boolean onTouchEvent(MotionEvent event) {
            if (bird != 0) {
                Bird.touch(bird, event.getActionMasked(), event.getRawX(), event.getRawY());
                stepNow();
            }
            return true;
        }
    }

    private void showNotification() {
        PetNotification.show(this, paused, isMuted());
    }
}
