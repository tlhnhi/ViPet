package io.github.tlhnhi.vipet;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;

/** The notification that Android requires for as long as the bird is there, with the controls, and the one after it left. */
final class PetNotification {
    private static final String CHANNEL = "bird";
    private static final int ID = 1;
    private static final int NEST = 2;

    private PetNotification() {}

    static void show(Service service, boolean paused, boolean muted) {
        Notification.Builder builder = quiet(service)
                .setContentTitle(paused ? "Your bird is taking a nap" : "Your bird is here")
                .setContentText("Tap to open ViPet")
                .setContentIntent(PendingIntent.getActivity(
                        service, 0, new Intent(service, MainActivity.class), pendingFlags()))
                .setShowWhen(false)
                .setOngoing(true)
                .addAction(button(service, paused ? "Resume" : "Pause", PetService.PAUSE, 1))
                .addAction(button(service, muted ? "Unmute" : "Mute", PetService.MUTE, 2))
                .addAction(button(service, "Quit", PetService.QUIT, 3));
        if (Build.VERSION.SDK_INT >= 31) {
            builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        }
        if (Build.VERSION.SDK_INT >= 34) {
            service.startForeground(ID, builder.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            service.startForeground(ID, builder.build());
        }
    }

    /** The bird went to its nest. A tap brings it back. */
    static void showNest(Service service) {
        String text = "It waited for you, but you did not come back, so it went to its nest to rest. "
                + "Tap to call it back.";
        Intent start = new Intent(service, PetService.class);
        manager(service).notify(NEST, quiet(service)
                .setContentTitle("Your bird went home")
                .setContentText("Tap to call it back")
                .setStyle(new Notification.BigTextStyle().bigText(text))
                .setContentIntent(Build.VERSION.SDK_INT >= 26
                        ? PendingIntent.getForegroundService(service, 0, start, pendingFlags())
                        : PendingIntent.getService(service, 0, start, pendingFlags()))
                .setAutoCancel(true)
                .build());
    }

    static void hideNest(Service service) {
        manager(service).cancel(NEST);
    }

    private static NotificationManager manager(Service service) {
        return (NotificationManager) service.getSystemService(Context.NOTIFICATION_SERVICE);
    }

    /** A notification without a sound. */
    @SuppressWarnings("deprecation") // The new way needs Android 8.
    private static Notification.Builder quiet(Service service) {
        Notification.Builder builder;
        if (Build.VERSION.SDK_INT >= 26) {
            manager(service).createNotificationChannel(
                    new NotificationChannel(CHANNEL, "The bird", NotificationManager.IMPORTANCE_LOW));
            builder = new Notification.Builder(service, CHANNEL);
        } else {
            builder = new Notification.Builder(service).setPriority(Notification.PRIORITY_LOW);
        }
        return builder.setSmallIcon(R.drawable.notification);
    }

    @SuppressWarnings("deprecation") // The new way needs Android 6.
    private static Notification.Action button(Service service, String title, String action, int code) {
        Intent intent = new Intent(service, PetService.class).setAction(action);
        return new Notification.Action.Builder(
                R.drawable.notification, title,
                PendingIntent.getService(service, code, intent, pendingFlags())).build();
    }

    private static int pendingFlags() {
        return PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 23 ? PendingIntent.FLAG_IMMUTABLE : 0);
    }
}
