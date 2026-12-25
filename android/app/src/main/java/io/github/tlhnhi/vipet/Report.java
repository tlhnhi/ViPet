package io.github.tlhnhi.vipet;

import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.content.Context;
import android.os.Build;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * What happened on this phone, for testers who cannot connect it to a computer. It stays on the
 * phone until the user shares it.
 */
final class Report {
    private static final int LONGEST_LOG = 8000;
    private static boolean ready;

    private Report() {}

    /** Keeps the reason when the app crashes, in Java or in Rust. */
    static void catchCrashes(Context context) {
        if (ready) {
            return;
        }
        ready = true;
        Context app = context.getApplicationContext();
        Bird.writePanicsTo(file(app, "panic.txt").getPath());
        Thread.UncaughtExceptionHandler next = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, problem) -> {
            StringWriter text = new StringWriter();
            problem.printStackTrace(new PrintWriter(text));
            write(file(app, "crash.txt"), text.toString());
            if (next != null) {
                next.uncaughtException(thread, problem);
            }
        });
    }

    static void log(Context context, String event) {
        String old = read(file(context, "log.txt"));
        if (old.length() > LONGEST_LOG) {
            old = old.substring(old.indexOf('\n', old.length() - LONGEST_LOG / 2) + 1);
        }
        write(file(context, "log.txt"), old + time(System.currentTimeMillis()) + "  " + event + "\n");
    }

    static String phone() {
        return "ViPet " + BuildConfig.VERSION_NAME + ", " + BuildConfig.CHARACTER + "\n"
                + Build.MANUFACTURER + " " + Build.MODEL + ", Android " + Build.VERSION.RELEASE
                + " (API " + Build.VERSION.SDK_INT + ", " + Build.SUPPORTED_ABIS[0] + ")";
    }

    static String text(Context context) {
        PetService service = PetService.running;
        StringBuilder text = new StringBuilder(phone())
                .append("\nSound: ").append(service == null ? "no bird" : service.describeSound()).append("\n\nEvents:\n").append(read(file(context, "log.txt")));
        if (Build.VERSION.SDK_INT >= 30) {
            text.append("\nHow Android ended it:\n");
            ActivityManager manager = context.getSystemService(ActivityManager.class);
            for (ApplicationExitInfo exit : manager.getHistoricalProcessExitReasons(null, 0, 10)) {
                text.append(time(exit.getTimestamp())).append("  reason ").append(exit.getReason())
                        .append(", ").append(exit.getDescription()).append('\n');
            }
        }
        for (String name : new String[] {"crash.txt", "panic.txt"}) {
            String problem = read(file(context, name));
            if (!problem.isEmpty()) {
                text.append("\nLast ").append(name).append(", ").append(time(file(context, name).lastModified()))
                        .append(":\n").append(problem).append('\n');
            }
        }
        return text.toString();
    }

    private static String time(long at) {
        return new SimpleDateFormat("MM-dd HH:mm:ss", Locale.ROOT).format(new Date(at));
    }

    private static File file(Context context, String name) {
        return new File(context.getFilesDir(), name);
    }

    private static String read(File file) {
        if (!file.exists()) {
            return "";
        }
        byte[] data = new byte[(int) file.length()];
        int size = 0;
        try (InputStream in = new FileInputStream(file)) {
            for (int n; size < data.length && (n = in.read(data, size, data.length - size)) > 0; ) {
                size += n;
            }
        } catch (IOException e) {
            return "";
        }
        return new String(data, 0, size, StandardCharsets.UTF_8);
    }

    private static void write(File file, String text) {
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        } catch (IOException e) {
            // A missing report must not stop the bird.
        }
    }
}
