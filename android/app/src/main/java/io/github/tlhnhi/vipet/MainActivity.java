package io.github.tlhnhi.vipet;

import android.Manifest;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.View;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;

/** Opening the app starts the bird. This page has its controls. */
public final class MainActivity extends Activity {
    /** Points. */
    private static final int LOWEST_DOCK = 40;
    private static final int HIGHEST_DOCK = 240;

    /** Milliseconds between looks at what keeps the bird silent, because Android does not tell about all of it. */
    private static final int LOOK_FOR_SILENCE = 1000;

    /** The one that is open, or null. */
    private static MainActivity open;

    private TextView status;
    private Button main;
    private Button pause;
    private Button mute;
    private Speaker speaker;
    private TextView sound;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable nextLook = this::lookForSilence;
    private TextView dockHelp;
    private Button dock;
    private SeekBar dockHeight;
    /** The user chose Quit here, so coming back to this page must not start the bird. */
    private boolean quit;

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
        int space = Math.round(20 * getResources().getDisplayMetrics().density);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setPadding(space, space, space, space);

        ImageView bird = new ImageView(this);
        bird.setImageResource(R.drawable.bird);
        page.addView(bird, new LinearLayout.LayoutParams(-1, space * 6));
        text(page, "ViPet", 28);
        status = text(page, "", 16);
        main = button(page, view -> pressMain());
        pause = button(page, view -> PetService.send(this, PetService.PAUSE));
        mute = button(page, view -> PetService.send(this, PetService.MUTE));
        text(page, "Tap the bird to surprise it. Rub it to pet it. Hold your finger on it to pick it up, "
                + "then move it, drop it or throw it.", 16);
        Choices choices = new Choices(this);
        addVolume(page, choices);
        addSize(page, choices);
        dockHelp = text(page, "", 16);
        dock = button(page, view -> openUsageAccess());
        dock.setText("Let it walk on the Dock");
        dockHeight = new SeekBar(this);
        dockHeight.setMax(HIGHEST_DOCK - LOWEST_DOCK);
        dockHeight.setContentDescription("Height of the Dock");
        dockHeight.setProgress(choices.dockHeight() - LOWEST_DOCK);
        dockHeight.setOnSeekBarChangeListener(new Moved() {
            @Override
            void to(int progress) {
                choices.setDockHeight(LOWEST_DOCK + progress);
                showDock(true);
            }
        });
        page.addView(dockHeight);
        button(page, view -> share()).setText("Share a test report");
        text(page, Report.phone(), 13);

        ScrollView scroll = new ScrollView(this);
        scroll.setFitsSystemWindows(true);
        scroll.addView(page);
        setContentView(scroll);

        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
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

    private void addVolume(LinearLayout page, Choices choices) {
        speaker = new Speaker(this, choices);
        TextView label = text(page, "", 16);
        SeekBar volume = new SeekBar(this);
        volume.setMax(100);
        volume.setKeyProgressIncrement(10);
        volume.setContentDescription("Volume of the bird");
        volume.setProgress(choices.volume());
        label.setText("Volume of the bird: " + choices.volume() + "%");
        volume.setOnSeekBarChangeListener(new Moved() {
            @Override
            void to(int progress) {
                choices.setVolume(progress);
                label.setText("Volume of the bird: " + progress + "%");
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
        page.addView(volume);
        sound = text(page, "", 16);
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

    private void lookForSilence() {
        showSilence();
        handler.postDelayed(nextLook, LOOK_FOR_SILENCE);
    }

    private void addSize(LinearLayout page, Choices choices) {
        TextView label = text(page, "", 16);
        SeekBar size = new SeekBar(this);
        size.setMax((Choices.LARGEST - Choices.SMALLEST) / Choices.SIZE_STEP);
        size.setKeyProgressIncrement(1);
        size.setContentDescription("Size of the bird");
        size.setProgress((choices.size() - Choices.SMALLEST) / Choices.SIZE_STEP);
        showSize(label, size, choices.size());
        size.setOnSeekBarChangeListener(new Moved() {
            @Override
            void to(int progress) {
                int percent = Choices.SMALLEST + progress * Choices.SIZE_STEP;
                choices.setSize(percent);
                showSize(label, size, percent);
                if (PetService.running != null) {
                    PetService.running.sizeChanged();
                }
            }
        });
        page.addView(size);
    }

    private static void showSize(TextView label, SeekBar slider, int percent) {
        label.setText("Size of the bird: " + percent + "%");
        if (Build.VERSION.SDK_INT >= 30) {
            // Otherwise screen readers say how far along the slider is, which is another number.
            slider.setStateDescription(percent + "%");
        }
    }

    private TextView text(LinearLayout page, String text, int size) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(size);
        view.setPadding(0, 16, 0, 16);
        page.addView(view);
        return view;
    }

    private Button button(LinearLayout page, View.OnClickListener action) {
        Button button = new Button(this);
        button.setOnClickListener(action);
        page.addView(button);
        return button;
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
    }

    @Override
    protected void onResume() {
        super.onResume();
        open = this;
        if (!quit && PetService.running == null && PetService.isAllowed(this)) {
            PetService.send(this, null);
        }
        show();
        handler.removeCallbacks(nextLook);
        lookForSilence();
    }

    @Override
    protected void onPause() {
        open = null;
        handler.removeCallbacks(nextLook);
        showDock(false);
        super.onPause();
    }

    private static void showDock(boolean shows) {
        if (PetService.running != null) {
            PetService.running.showDock(shows);
        }
    }

    private void openUsageAccess() {
        try {
            startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS));
        } catch (ActivityNotFoundException e) {
            dockHelp.setText("This phone has no page for this permission. Look for \"Usage access\" in its settings.");
        }
    }

    private void show() {
        showSilence();
        PetService service = PetService.running;
        boolean allowed = PetService.isAllowed(this);
        status.setText(!allowed
                ? "To walk around on your screen, the bird needs your permission. Find ViPet in the list that "
                        + "opens and allow it to display over other apps. Then come back here."
                : service != null ? "Your bird is on the screen. You can leave this page." : "Your bird is not here.");
        main.setText(!allowed ? "Give permission" : service != null ? "Quit" : "Start");
        pause.setVisibility(service != null ? View.VISIBLE : View.GONE);
        mute.setVisibility(service != null ? View.VISIBLE : View.GONE);
        boolean onDock = HomeWatcher.isAllowed(this);
        dock.setVisibility(onDock ? View.GONE : View.VISIBLE);
        dockHeight.setVisibility(onDock ? View.VISIBLE : View.GONE);
        dockHelp.setText(onDock
                ? "On the home screen, the bird walks on the Dock. If it stands too high or too low there, "
                        + "move this:"
                : "Optional: on the home screen, the bird can walk on the Dock. It has to know when you are there, "
                        + "and Android calls that \"Usage access\". It lets ViPet see which app is open. ViPet only "
                        + "checks whether that is the home screen, and keeps and sends nothing.");
        if (service != null) {
            pause.setText(service.isPaused() ? "Resume" : "Pause");
            mute.setText(service.isMuted() ? "Unmute" : "Mute");
        }
    }

    private void pressMain() {
        if (!PetService.isAllowed(this)) {
            Intent settings = new Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:" + getPackageName()));
            try {
                startActivity(settings);
            } catch (ActivityNotFoundException e) {
                status.setText("This phone has no page for this permission. Look for \"Display over other apps\" in its settings.");
            }
            return;
        }
        quit = PetService.running != null;
        PetService.send(this, quit ? PetService.QUIT : null);
    }

    private void share() {
        Intent send = new Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_SUBJECT, "ViPet test report")
                .putExtra(Intent.EXTRA_TEXT, Report.text(this));
        startActivity(Intent.createChooser(send, "Share a test report"));
    }
}
