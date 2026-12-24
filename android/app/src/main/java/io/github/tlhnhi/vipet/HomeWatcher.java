package io.github.tlhnhi.vipet;

import android.app.AppOpsManager;
import android.app.usage.UsageEvents;
import android.app.usage.UsageStatsManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.os.Process;

/**
 * Knows whether the home screen is in front. Android tells this only to apps with "Usage access",
 * which the user can turn on for the Dock. Nothing about other apps is kept or written down.
 */
final class HomeWatcher {
    private static final long FIRST_LOOK = 6 * 60 * 60 * 1000;

    private final Context context;
    private long lookedAt;
    private boolean home;

    HomeWatcher(Context context) {
        this.context = context;
    }

    @SuppressWarnings("deprecation") // The new name needs Android 10.
    static boolean isAllowed(Context context) {
        AppOpsManager manager = (AppOpsManager) context.getSystemService(Context.APP_OPS_SERVICE);
        int mode = manager.checkOpNoThrow(
                AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), context.getPackageName());
        return mode == AppOpsManager.MODE_ALLOWED;
    }

    /** Looks at what came to the front since the last time. */
    boolean isHome() {
        if (!isAllowed(context)) {
            lookedAt = 0;
            return home = false;
        }
        long now = System.currentTimeMillis();
        // Events can arrive a little late, so the last seconds are looked at again.
        long from = lookedAt == 0 || lookedAt > now ? now - FIRST_LOOK : lookedAt - 3000;
        UsageStatsManager manager = (UsageStatsManager) context.getSystemService("usagestats");
        UsageEvents events = manager == null ? null : manager.queryEvents(from, now);
        lookedAt = now;
        if (events == null) {
            return home;
        }
        String front = null;
        UsageEvents.Event event = new UsageEvents.Event();
        while (events.getNextEvent(event)) {
            if (event.getEventType() == UsageEvents.Event.MOVE_TO_FOREGROUND) {
                front = event.getPackageName();
            }
        }
        if (front != null) {
            Intent intent = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME);
            ResolveInfo launcher = context.getPackageManager().resolveActivity(intent, PackageManager.MATCH_DEFAULT_ONLY);
            home = launcher != null && front.equals(launcher.activityInfo.packageName);
        }
        return home;
    }
}
