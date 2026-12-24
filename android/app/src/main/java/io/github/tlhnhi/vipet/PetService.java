package io.github.tlhnhi.vipet;

import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.ServiceInfo;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Point;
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
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.WindowMetrics;
import java.nio.ByteBuffer;

/** Keeps the bird on the screen, in one small window over the other apps. */
public final class PetService extends Service {
    static final String PAUSE = "pause";
    static final String MUTE = "mute";
    static final String QUIT = "quit";
    /** How high the Dock is, in points. Android does not tell, so the user can change it. */
    static final String DOCK = "dock";
    static final int DOCK_HEIGHT = 96;

    private static final String CHANNEL = "bird";
    private static final int NOTIFICATION = 1;
    private static final int LOOK_FOR_HOME = 1000;
    /** Points. Less than this at the bottom is a navigation bar, more is a keyboard. */
    private static final int LOWEST_KEYBOARD = 100;

    /** The one that is running, or null. For the main thread only. */
    static PetService running;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable nextStep = this::step;
    private final Runnable nextLook = this::lookForHome;
    private final float[] result = new float[6];
    private SharedPreferences choices;
    private Speaker speaker;
    private WindowManager windows;
    private Display display;
    private WindowManager.LayoutParams place;
    private BirdView view;
    /** Invisible, as high as the screen and one pixel wide: Android tells it where the keyboard is. */
    private View feeler;
    private HomeWatcher homeWatcher;
    private boolean home;
    /** The user is choosing the height of the Dock, so the bird shows it. */
    private boolean showsDock;
    private Rect lastArea = new Rect();
    private Bitmap picture;
    private ByteBuffer pixels;
    private long bird;
    private long lastStep;
    private boolean paused;
    private boolean asleep;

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
        return choices.getBoolean(MUTE, false);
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
        choices = getSharedPreferences("choices", MODE_PRIVATE);
        speaker = new Speaker(this);
        homeWatcher = new HomeWatcher(this);
        IntentFilter screen = new IntentFilter(Intent.ACTION_SCREEN_OFF);
        screen.addAction(Intent.ACTION_SCREEN_ON);
        registerReceiver(screenChanged, screen);
        asleep = !((PowerManager) getSystemService(POWER_SERVICE)).isInteractive();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        // Android ends the app if this does not happen right after every start.
        showNotification();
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
            choices.edit().putBoolean(MUTE, !isMuted()).apply();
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
        if (feeler != null) {
            windows.removeViewImmediate(feeler);
            feeler = null;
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
        display = ((DisplayManager) getSystemService(DISPLAY_SERVICE)).getDisplay(Display.DEFAULT_DISPLAY);
        int type = Build.VERSION.SDK_INT >= 26
                ? WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY : WindowManager.LayoutParams.TYPE_PHONE;
        Context context = createDisplayContext(display);
        if (Build.VERSION.SDK_INT >= 30) {
            context = context.createWindowContext(type, null);
        }
        windows = (WindowManager) context.getSystemService(WINDOW_SERVICE);
        float density = getResources().getDisplayMetrics().density;
        Rect area = readArea();
        int[] size = new int[2];
        bird = Bird.create(density, System.nanoTime(), area.left, area.top, area.right, area.bottom, size);
        picture = Bitmap.createBitmap(size[0], size[1], Bitmap.Config.ARGB_8888);
        pixels = ByteBuffer.allocateDirect(size[0] * size[1] * 4);

        // The Rust half makes pictures of at most two pixels for each point.
        float zoom = density / Math.min(density, 2f);
        place = new WindowManager.LayoutParams(
                Math.round(size[0] * zoom), Math.round(size[1] * zoom), type,
                // Never takes the keyboard, and measures from the corner of the whole screen.
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT);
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
        try {
            windows.addView(view, place);
        } catch (WindowManager.BadTokenException | SecurityException e) {
            Report.log(this, "Android refused the window: " + e.getMessage());
            view = null;
            return false;
        }
        addFeeler(context, type);
        view.post(this::updateArea); // Older versions tell the exact area only once there is a window.
        lookForHome();
        return true;
    }

    @SuppressLint("RtlHardcoded")
    @SuppressWarnings("deprecation") // ADJUST_RESIZE is how versions before Android 11 tell about the keyboard.
    private void addFeeler(Context context, int type) {
        WindowManager.LayoutParams thin = new WindowManager.LayoutParams(
                1, WindowManager.LayoutParams.MATCH_PARENT, type,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
                PixelFormat.TRANSLUCENT);
        thin.gravity = Gravity.LEFT | Gravity.TOP;
        thin.alpha = 0; // Android 12 blocks touches that go through a window that can be seen.
        thin.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE;
        thin.setTitle("ViPet feeler");
        if (Build.VERSION.SDK_INT >= 30) {
            thin.setFitInsetsTypes(0);
            thin.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        }
        View added = new View(context);
        try {
            windows.addView(added, thin);
        } catch (WindowManager.BadTokenException | SecurityException e) {
            Report.log(this, "no keyboard detection: " + e.getMessage());
            return;
        }
        feeler = added;
        feeler.setOnApplyWindowInsetsListener((v, insets) -> {
            handler.post(this::areaMayHaveChanged);
            return insets;
        });
        feeler.getViewTreeObserver().addOnGlobalLayoutListener(this::areaMayHaveChanged);
    }

    private void lookForHome() {
        handler.removeCallbacks(nextLook);
        if (view == null || asleep) {
            return;
        }
        home = homeWatcher.isHome();
        areaMayHaveChanged();
        handler.postDelayed(nextLook, LOOK_FOR_HOME);
    }

    void showDock(boolean shows) {
        showsDock = shows;
        areaMayHaveChanged();
    }

    private int points(int points) {
        return Math.round(points * getResources().getDisplayMetrics().density);
    }

    /** `floor` is the bottom of the screen above the navigation bar, and `top` that of the keyboard. */
    private int findGround(Rect area, int floor, int top) {
        boolean upright = floor - area.top > area.width();
        if ((home || showsDock) && upright) {
            return Math.min(top, floor - points(choices.getInt(DOCK, DOCK_HEIGHT)));
        }
        return top;
    }

    /** The part of the screen that the bird lives in. The bottom is the ground it walks on. */
    private Rect readArea() {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowMetrics metrics = windows.getMaximumWindowMetrics();
            Rect area = new Rect(metrics.getBounds());
            android.graphics.Insets bars = metrics.getWindowInsets().getInsetsIgnoringVisibility(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            area.left += bars.left;
            area.top += bars.top;
            area.right -= bars.right;
            area.bottom -= bars.bottom;
            int top = area.bottom;
            WindowInsets now = feeler == null ? null : feeler.getRootWindowInsets();
            if (now != null && now.isVisible(WindowInsets.Type.ime())) {
                top = Math.min(top, metrics.getBounds().bottom - now.getInsets(WindowInsets.Type.ime()).bottom);
            }
            area.bottom = findGround(area, area.bottom, top);
            return area;
        }
        Point size = new Point();
        display.getSize(size);
        Rect area = new Rect(0, 0, size.x, size.y);
        View source = feeler != null ? feeler : view;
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
        boolean keyboard = area.bottom < size.y - points(LOWEST_KEYBOARD);
        area.bottom = findGround(area, keyboard ? size.y : area.bottom, area.bottom);
        return area;
    }

    private void updateArea() {
        if (view != null) {
            Rect area = readArea();
            lastArea = area;
            Bird.setArea(bird, area.left, area.top, area.right, area.bottom);
            stepNow();
        }
    }

    private void areaMayHaveChanged() {
        if (view != null && !readArea().equals(lastArea)) {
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
            asleep = Intent.ACTION_SCREEN_OFF.equals(intent.getAction());
            if (asleep) {
                handler.removeCallbacks(nextStep);
                handler.removeCallbacks(nextLook);
                speaker.stop();
            } else {
                lastStep = SystemClock.uptimeMillis();
                stepNow();
                lookForHome();
            }
        }
    };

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
        place.x = (int) result[0];
        place.y = (int) result[1];
        if (result[3] != 0) {
            pixels.rewind();
            Bird.draw(bird, pixels);
            pixels.rewind();
            picture.copyPixelsFromBuffer(pixels);
            view.invalidate();
        }
        if (result[4] != 0 && !isMuted() && speaker.isWelcome()) {
            speaker.play(Bird.sound(bird), (int) result[4], (int) result[5]);
        }
        if (!asleep) {
            handler.postDelayed(nextStep, Math.max(1, (long) Math.ceil(result[2] * 1000)));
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
        NotificationManager manager = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        Notification.Builder builder;
        if (Build.VERSION.SDK_INT >= 26) {
            manager.createNotificationChannel(
                    new NotificationChannel(CHANNEL, "The bird", NotificationManager.IMPORTANCE_LOW));
            builder = new Notification.Builder(this, CHANNEL);
        } else {
            builder = new Notification.Builder(this).setPriority(Notification.PRIORITY_LOW);
        }
        builder.setSmallIcon(R.drawable.notification)
                .setContentTitle(paused ? "Your bird is taking a nap" : "Your bird is here")
                .setContentText("Tap to open ViPet")
                .setContentIntent(PendingIntent.getActivity(
                        this, 0, new Intent(this, MainActivity.class), pendingFlags()))
                .setShowWhen(false)
                .setOngoing(true)
                .addAction(action(paused ? "Resume" : "Pause", PAUSE, 1))
                .addAction(action(isMuted() ? "Unmute" : "Mute", MUTE, 2))
                .addAction(action("Quit", QUIT, 3));
        if (Build.VERSION.SDK_INT >= 31) {
            builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        }
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(NOTIFICATION, builder.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(NOTIFICATION, builder.build());
        }
    }

    @SuppressWarnings("deprecation") // The new way needs Android 6.
    private Notification.Action action(String title, String action, int code) {
        Intent intent = new Intent(this, PetService.class).setAction(action);
        return new Notification.Action.Builder(
                R.drawable.notification, title, PendingIntent.getService(this, code, intent, pendingFlags())).build();
    }

    private static int pendingFlags() {
        return PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 23 ? PendingIntent.FLAG_IMMUTABLE : 0);
    }
}
