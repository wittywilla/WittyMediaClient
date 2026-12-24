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

/**
 * Keeps the app's process while titles are being downloaded, so leaving the app doesn't stop them. The transfers are
 * the app's own (downloads/ in the library); closed or restarted, they go on from where they were.
 */
public final class Fetching extends Service {
    private static final String CHANNEL = "fetching";
    private static boolean running;

    /** Whether something is being fetched (Playing.java, from the library). On the UI thread. */
    static void set(Context context, boolean on) {
        Context app = context.getApplicationContext();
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

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        NotificationManager notices = getSystemService(NotificationManager.class);
        notices.createNotificationChannel(
                new NotificationChannel(CHANNEL, "Downloading", NotificationManager.IMPORTANCE_LOW));
        PendingIntent open = PendingIntent.getActivity(this, 0,
                new Intent(this, Main.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE);
        Notification shown = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle("Downloading")
                .setContentIntent(open)
                .setOngoing(true)
                .build();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(8, shown, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } else {
            startForeground(8, shown);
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
