package io.github.tlhnhi.vipet;

import android.Manifest;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.view.View;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** Opening the app starts the bird. This page has its controls. */
public final class MainActivity extends Activity {
    /** The one that is open, or null. */
    private static MainActivity open;

    private TextView status;
    private Button main;
    private Button pause;
    private Button mute;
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
                + "then move it, drop it or throw it.\n\nIt is silent while your phone is on silent or vibrate.", 16);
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
    }

    @Override
    protected void onPause() {
        open = null;
        super.onPause();
    }

    private void show() {
        PetService service = PetService.running;
        boolean allowed = PetService.isAllowed(this);
        status.setText(!allowed
                ? "To walk around on your screen, the bird needs your permission. Find ViPet in the list that "
                        + "opens and allow it to display over other apps. Then come back here."
                : service != null ? "Your bird is on the screen. You can leave this page." : "Your bird is not here.");
        main.setText(!allowed ? "Give permission" : service != null ? "Quit" : "Start");
        pause.setVisibility(service != null ? View.VISIBLE : View.GONE);
        mute.setVisibility(service != null ? View.VISIBLE : View.GONE);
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
