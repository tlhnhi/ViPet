package io.github.tlhnhi.vipet;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.graphics.Point;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.text.Html;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;

/** Opening the app starts the bird. This page has its controls, or explains the permission that it needs first. */
public final class MainActivity extends Activity {
    /**
     * Milliseconds between looks at what keeps the bird silent, and whether it may come now, because Android
     * does not tell about all of it.
     */
    private static final int LOOK_AGAIN = 1000;

    /** Height and width of the bird in the header, in points. */
    private static final int PORTRAIT = 176;

    /** The one that is open, or null. */
    private static MainActivity open;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable nextLook = this::lookAgain;
    private Style style;
    private Speaker speaker;
    private TextView title;
    private TextView status;
    private ImageView portrait;
    private View firstStart;
    private TextView permissionHelp;
    private View controls;
    private View buttons;
    private Button start;
    private Button pause;
    private Button mute;
    private TextView sound;
    private GroundPicture groundPicture;
    /** Whether the page shows the controls, and not the first start. */
    private boolean allowed;
    /** The user chose Quit here, so coming back to this page must not start the bird. */
    private boolean quit;
    /** Android asks about notifications at most once each time the page is opened, whatever the answer is. */
    private boolean asked;

    static void refresh() {
        if (open != null) {
            open.show();
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Report.catchCrashes(this);
        setVolumeControlStream(AudioManager.STREAM_MUSIC); // For the buttons of the phone, while this page is open.
        quit = state != null && state.getBoolean("quit");
        asked = state != null && state.getBoolean("asked");
        style = new Style(this);
        Choices choices = new Choices(this);
        speaker = new Speaker(this, choices);

        LinearLayout page = style.column(0);
        page.setBackgroundColor(Style.PAGE);
        addHeader(page);
        firstStart = addFirstStart(page);
        LinearLayout parts = style.column(14);
        parts.setPadding(style.px(16), style.px(16), style.px(16), style.px(24));
        page.addView(parts);
        controls = parts;
        addButtons(parts);
        addGround(parts, choices);
        addSize(parts, choices);
        addVolume(parts, choices);
        addHelp(parts);

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(page);
        setContentView(withBars(scroll));
    }

    /** From Android 15 on, the page is also behind the bars of the system. This gives them the colors of the page. */
    @SuppressWarnings("deprecation") // The old ways are for older versions.
    private View withBars(View page) {
        LinearLayout all = new LinearLayout(this);
        all.setOrientation(LinearLayout.VERTICAL);
        all.setBackgroundColor(Style.PAGE);
        View top = new View(this);
        top.setBackgroundColor(Style.SKY);
        all.addView(top, new LinearLayout.LayoutParams(-1, 0));
        all.addView(page, new LinearLayout.LayoutParams(-1, 0, 1));
        all.setOnApplyWindowInsetsListener((view, insets) -> {
            int left = insets.getSystemWindowInsetLeft();
            int up = insets.getSystemWindowInsetTop();
            int right = insets.getSystemWindowInsetRight();
            int down = insets.getSystemWindowInsetBottom();
            if (Build.VERSION.SDK_INT >= 30) {
                Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                left = bars.left;
                up = bars.top;
                right = bars.right;
                down = bars.bottom;
            }
            view.setPadding(left, 0, right, down);
            top.getLayoutParams().height = up;
            top.requestLayout();
            return insets;
        });
        if (Build.VERSION.SDK_INT >= 23) { // Before that, the icons in the bar are always white.
            getWindow().setStatusBarColor(Style.SKY);
            int dark = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
            if (Build.VERSION.SDK_INT >= 26) {
                getWindow().setNavigationBarColor(Style.PAGE);
                dark |= View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            }
            all.setSystemUiVisibility(dark);
        }
        return all;
    }

    private void addHeader(LinearLayout page) {
        LinearLayout header = new LinearLayout(this);
        header.setBackgroundColor(Style.SKY);
        header.setGravity(Gravity.BOTTOM);
        header.setPadding(style.px(20), style.px(20), style.px(6), 0);
        LinearLayout words = style.column(6);
        words.setPadding(0, 0, 0, style.px(32));
        title = style.heading(words, "", 26);
        status = style.text(words, "", 16, Style.INK);
        header.addView(words, new LinearLayout.LayoutParams(0, -2, 1));
        portrait = new ImageView(this);
        portrait.setImageResource(R.drawable.bird);
        portrait.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        int side = style.px(PORTRAIT);
        LinearLayout.LayoutParams place = new LinearLayout.LayoutParams(side, side);
        // Its feet stand on the lower edge.
        float height = portrait.getDrawable().getIntrinsicHeight();
        place.bottomMargin = -Math.round(side * (1 - BuildConfig.BASELINE / height));
        header.addView(portrait, place);
        page.addView(header);
    }

    private View addFirstStart(LinearLayout page) {
        LinearLayout part = style.column(16);
        part.setPadding(style.px(24), style.px(24), style.px(24), style.px(32));
        permissionHelp = style.text(part, "", 16, Style.INK);
        permissionHelp.setText(bold("To walk on your screen, it needs one permission: <b>display over other apps</b>. "
                + (Build.VERSION.SDK_INT >= 30 ? "Find ViPet in the list that opens, turn it on, then come back."
                        : "Turn it on in the page that opens, then come back.")));
        style.text(part, "ViPet cannot use the internet, and does not see which apps you open or what you type.",
                16, Style.SOFT_INK);
        Button give = style.button(Style.ACCENT, Style.CARD, view -> openPermission());
        give.setText("Open the permission page");
        part.addView(give, new LinearLayout.LayoutParams(-1, -2));
        page.addView(part);
        return part;
    }

    private void addButtons(LinearLayout page) {
        LinearLayout line = new LinearLayout(this);
        style.space(line, 10);
        pause = style.button(Style.ACCENT, Style.CARD, view -> PetService.send(this, PetService.PAUSE));
        mute = style.button(Style.CARD, Style.ACCENT, view -> PetService.send(this, PetService.MUTE));
        Button leave = style.button(Style.CARD, Style.WARNING, view -> {
            quit = true;
            PetService.send(this, PetService.QUIT);
        });
        leave.setText("Quit");
        // Three buttons with large letters do not fit beside each other.
        boolean large = getResources().getConfiguration().fontScale > 1.3f;
        line.setOrientation(large ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
        for (Button button : new Button[] {pause, mute, leave}) {
            line.addView(button, large ? new LinearLayout.LayoutParams(-1, -2) : new LinearLayout.LayoutParams(0, -2, 1));
        }
        page.addView(line);
        buttons = line;
        start = style.button(Style.ACCENT, Style.CARD, view -> {
            quit = false;
            PetService.send(this, null);
        });
        start.setText("Bring it back");
        page.addView(start, new LinearLayout.LayoutParams(-1, -2));
    }

    /** Hears about a slider that the user moves. */
    private abstract static class Moved implements SeekBar.OnSeekBarChangeListener {
        abstract void to(int progress);

        @Override
        public void onProgressChanged(SeekBar bar, int progress, boolean byUser) {
            if (byUser) {
                to(progress);
            }
        }

        @Override
        public void onStartTrackingTouch(SeekBar bar) {}

        @Override
        public void onStopTrackingTouch(SeekBar bar) {}
    }

    private void addGround(LinearLayout page, Choices choices) {
        LinearLayout card = style.card(page);
        TextView value = style.setting(card, "Where it walks");
        LinearLayout line = new LinearLayout(this);
        line.setGravity(Gravity.CENTER_VERTICAL);
        style.space(line, 16);
        groundPicture = new GroundPicture(this, style);
        groundPicture.show(choices.ground(), choices.size());
        line.addView(groundPicture, new LinearLayout.LayoutParams(-2, -2));
        // Of the whole screen, as for the bird: in a split screen, this window may be wide on an upright phone.
        Point screen = new Point();
        getWindowManager().getDefaultDisplay().getRealSize(screen);
        boolean sideways = screen.x > screen.y;
        line.addView(style.text(null, sideways
                ? "This is for when you hold the phone upright. Now that it is sideways, the bird walks at the bottom."
                : "Move the slider until the bird stands where you like, such as on top of your home screen icons. "
                        + "It keeps this height in every app. When the keyboard opens, it walks on that.",
                14, Style.SOFT_INK), new LinearLayout.LayoutParams(0, -2, 1));
        card.addView(line);
        SeekBar slider = style.slider(card, Choices.HIGHEST_GROUND / Choices.GROUND_STEP);
        slider.setKeyProgressIncrement(2);
        slider.setProgress(choices.ground() / Choices.GROUND_STEP);
        showGround(value, slider, choices.ground());
        slider.setOnSeekBarChangeListener(new Moved() {
            @Override
            void to(int progress) {
                int points = progress * Choices.GROUND_STEP;
                choices.setGround(points);
                showGround(value, slider, points);
                groundPicture.show(points, choices.size());
                if (PetService.running != null) {
                    PetService.running.groundChanged();
                }
            }
        });
        style.marks(card, "Bottom", "Higher");
    }

    private static void showGround(TextView value, SeekBar slider, int points) {
        value.setText(points == 0 ? "Bottom" : "Raised");
        Style.describe(slider, "Height that the bird walks at", points == 0
                ? "Bottom of the screen" : "Raised, step " + slider.getProgress() + " of " + slider.getMax());
    }

    private void addSize(LinearLayout page, Choices choices) {
        LinearLayout card = style.card(page);
        TextView value = style.setting(card, "Size");
        SeekBar slider = style.slider(card, (Choices.LARGEST - Choices.SMALLEST) / Choices.SIZE_STEP);
        slider.setKeyProgressIncrement(1);
        slider.setProgress((choices.size() - Choices.SMALLEST) / Choices.SIZE_STEP);
        showSize(value, slider, choices.size());
        slider.setOnSeekBarChangeListener(new Moved() {
            @Override
            void to(int progress) {
                int percent = Choices.SMALLEST + progress * Choices.SIZE_STEP;
                choices.setSize(percent);
                showSize(value, slider, percent);
                groundPicture.show(choices.ground(), percent);
                if (PetService.running != null) {
                    PetService.running.sizeChanged();
                }
            }
        });
        style.marks(card, Choices.sizeLabel(Choices.SMALLEST),
                Choices.sizeLabel((Choices.SMALLEST + Choices.LARGEST) / 2), Choices.sizeLabel(Choices.LARGEST));
    }

    private static void showSize(TextView value, SeekBar slider, int percent) {
        String name = Choices.sizeLabel(percent);
        value.setText(name);
        // Several steps have the same name, so screen readers also say which step it is.
        Style.describe(slider, "Size of the bird",
                name + ", step " + (slider.getProgress() + 1) + " of " + (slider.getMax() + 1));
    }

    private void addVolume(LinearLayout page, Choices choices) {
        LinearLayout card = style.card(page);
        TextView value = style.setting(card, "Volume");
        SeekBar slider = style.slider(card, 100);
        slider.setKeyProgressIncrement(10);
        slider.setProgress(choices.volume());
        showVolume(value, slider, choices.volume());
        slider.setOnSeekBarChangeListener(new Moved() {
            @Override
            void to(int progress) {
                choices.setVolume(progress);
                showVolume(value, slider, progress);
                changed(false);
            }

            @Override
            public void onStopTrackingTouch(SeekBar bar) {
                changed(true);
            }

            private void changed(boolean done) {
                if (PetService.running != null) {
                    PetService.running.volumeChanged(done);
                }
                showSilence();
            }
        });
        sound = style.text(card, "", 14, Style.SOFT_INK);
    }

    private static void showVolume(TextView value, SeekBar slider, int percent) {
        value.setText(percent + "%");
        Style.describe(slider, "Volume of the bird", percent + "%");
    }

    private void addHelp(LinearLayout page) {
        LinearLayout card = style.card(page);
        style.heading(card, "Play with it", 18);
        style.text(card, "", 14, Style.SOFT_INK).setText(bold("<b>Tap</b> to surprise it. <b>Rub</b> to pet it. "
                + "<b>Hold</b> to pick it up, then move it, drop it or throw it."));
        Button share = style.button(Style.PAGE, Style.ACCENT, view -> share());
        share.setText("Share a test report");
        page.addView(share, new LinearLayout.LayoutParams(-1, -2));
        style.text(page, Report.phone(), 13, Style.SOFT_INK).setGravity(Gravity.CENTER);
    }

    @SuppressWarnings("deprecation") // The new way needs Android 7.
    private static CharSequence bold(String html) {
        return Html.fromHtml(html);
    }

    private void showSilence() {
        String why = speaker.whySilent();
        String now = why == null
                ? "You can hear it at the media volume of your phone. It is silent while your phone is on silent or vibrate."
                : "You cannot hear the bird now, because " + why + ".";
        if (!now.contentEquals(sound.getText())) {
            sound.setText(now);
        }
    }

    private void lookAgain() {
        showSilence();
        // Some versions tell only some moments after the user came back that the bird may come.
        if (!allowed && PetService.isAllowed(this)) {
            arrive();
        }
        handler.removeCallbacks(nextLook);
        handler.postDelayed(nextLook, LOOK_AGAIN);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        quit = false; // Started again from the home screen.
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putBoolean("quit", quit);
        state.putBoolean("asked", asked);
    }

    @Override
    protected void onResume() {
        super.onResume();
        open = this;
        arrive();
        lookAgain();
    }

    @Override
    protected void onPause() {
        open = null;
        handler.removeCallbacks(nextLook);
        super.onPause();
    }

    /** Lets the bird out if it may come, and only then asks about its notification. */
    private void arrive() {
        if (PetService.isAllowed(this)) {
            if (!quit && PetService.running == null) {
                PetService.send(this, null);
            }
            if (Build.VERSION.SDK_INT >= 33 && !asked
                    && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                asked = true;
                requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
            }
        }
        show();
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        boolean yes = results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED;
        if (yes && PetService.running != null) {
            PetService.send(this, null); // Shows its notification, which Android hid until now.
        }
    }

    @SuppressLint("SetTextI18n")
    private void show() {
        PetService service = PetService.running;
        allowed = PetService.isAllowed(this);
        boolean here = service != null;
        boolean naps = here && service.isPaused();
        firstStart.setVisibility(allowed ? View.GONE : View.VISIBLE);
        controls.setVisibility(allowed ? View.VISIBLE : View.GONE);
        title.setText(!allowed ? "Let the bird out" : !here ? "Your bird went home"
                : naps ? "Your bird is napping" : "Your bird is out");
        status.setText(!allowed ? "It is waiting to meet you." : !here ? "It is not on your screen."
                : naps ? "It sleeps until you wake it." : "You can leave this page. It stays on your screen.");
        portrait.setImageResource(allowed && (naps || !here) ? R.drawable.bird_asleep : R.drawable.bird);
        buttons.setVisibility(here ? View.VISIBLE : View.GONE);
        start.setVisibility(here ? View.GONE : View.VISIBLE);
        if (here) {
            pause.setText(naps ? "Resume" : "Pause");
            mute.setText(service.isMuted() ? "Unmute" : "Mute");
        }
        showSilence();
    }

    private void openPermission() {
        Intent settings = new Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:" + getPackageName()));
        try {
            startActivity(settings);
        } catch (ActivityNotFoundException e) {
            permissionHelp.setText("This phone has no page for this permission. Look for \"Display over other apps\" in its settings.");
        }
    }

    private void share() {
        Intent send = new Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_SUBJECT, "ViPet test report")
                .putExtra(Intent.EXTRA_TEXT, Report.text(this));
        startActivity(Intent.createChooser(send, "Share a test report"));
    }
}
