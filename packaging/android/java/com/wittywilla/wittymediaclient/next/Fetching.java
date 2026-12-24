package com.wittywilla.wittymediaclient.next;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import android.os.Looper;
import android.os.Handler;
import android.net.Uri;

/**
 * Keeps the app's process while titles are being downloaded, so leaving the app doesn't stop them. The transfers are
 * the app's own (downloads/ in the library); closed or restarted, they go on from where they were.
 */
public final class Fetching extends Service {
    private static final String CHANNEL = "fetching";
    private static final int ID = 8;
    private static boolean running;

    static boolean off(Context app) {
        return !app.getSystemService(NotificationManager.class).areNotificationsEnabled();
    }

    private static String title = "";
    private static int far = -1;

    /** What is being fetched, if anything (from the library, on its own thread). */
    static void set(Context context, boolean on, String what, int done) {
        new Handler(Looper.getMainLooper()).post(() -> told(context.getApplicationContext(), on, what, done));
    }

    private static void told(Context app, boolean on, String what, int done) {
        title = what;
        far = done;
        if (on && running) {
            // The same notice, changed: it makes no sound and doesn't come up again.
            app.getSystemService(NotificationManager.class).notify(ID, shown(app));
            return;
        }
        if (on == running) {
            return;
        }
        Intent service = new Intent(app, Fetching.class);
        if (!on) {
            running = false;
            app.stopService(service);
            return;
        }
        try {
            app.startForegroundService(service);
            running = true;
        } catch (IllegalStateException inTheBackground) {
            // The system lets this start only from the screen: the downloads go on for as long as the app is kept.
        }
    }

    private static Notification shown(Context context) {
        PendingIntent open = PendingIntent.getActivity(context, 0,
                new Intent(context, Main.class).setAction(Intent.ACTION_VIEW)
                        .setData(Uri.parse("wittymedia://route/%2Fdownloads")).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Builder(context, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle(title.isEmpty() ? "Downloading" : title)
                .setContentText(far < 0 ? "Downloading" : "Downloading, " + far + "%")
                .setProgress(100, Math.max(far, 0), far < 0)
                .setContentIntent(open)
                .setOnlyAlertOnce(true)
                .setOngoing(true)
                .build();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        NotificationManager notices = getSystemService(NotificationManager.class);
        notices.createNotificationChannel(
                new NotificationChannel(CHANNEL, "Downloading", NotificationManager.IMPORTANCE_LOW));
        Notification shown = shown(this);
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(ID, shown, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } else {
            startForeground(ID, shown);
        }
        return START_NOT_STICKY;
    }

    /** The system allows this kind of work some hours a day. */
    @Override
    public void onTimeout(int id, int type) {
        stopSelf();
    }

    /** Swiped away from the recent apps: the person closed it. */
    @Override
    public void onTaskRemoved(Intent root) {
        stopSelf();
    }

    @Override
    public void onDestroy() {
        running = false;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
