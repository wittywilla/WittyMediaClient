package com.wittywilla.wittymediaclient.next;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.net.Uri;

/**
 * The server's notices as the system's own: a category each that a person can switch off, buttons, and the server's id
 * so one read elsewhere is taken away here. A press opens the app by the same kind of link as any other.
 */
public final class Notices extends BroadcastReceiver {
    private static final String TAG = "notice";
    /** The extra a button's intent carries, so the notice goes once the button was pressed. */
    static final String PRESSED = "notice";
    private static final int PLAY = 1;
    private static final int LATER = 2;
    private static final int ACCEPT = 4;
    private static int unread;

    private static final String LATER_EXTRA = "later";

    /** Asks the servers and shows what is new: for {@link NotesJob}, in its own process. */
    static native void check(Context app, String folder);

    /** Keeps what was done with one, to tell its server at the next connection. */
    private static native void did(String folder, long id, boolean later);

    /** "Later" or a swipe: the notice goes, nothing opens, and the server is told. */
    @Override
    public void onReceive(Context context, Intent intent) {
        long id = intent.getLongExtra(PRESSED, 0);
        withdraw(context, id);
        System.loadLibrary("witty_client");
        did(context.getFilesDir().getPath(), id, intent.getBooleanExtra(LATER_EXTRA, false));
    }

    static void post(Context from, long id, String category, String title, String body, String link,
            String play, int actions, String picture, boolean urgent, boolean secret) {
        Context app = from.getApplicationContext();
        // A television shows none of the system's: the app's own card does.
        if (app.getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK)) {
            return;
        }
        show(app, id, category, title, body, link, play, actions, picture, urgent, secret);
    }

    private static void show(Context app, long id, String category, String title, String body, String link, String play,
            int actions, String picture, boolean urgent, boolean secret) {
        NotificationManager all = app.getSystemService(NotificationManager.class);
        String channel = "n-" + (category.isEmpty() ? "other" : category);
        all.createNotificationChannel(new NotificationChannel(channel, named(category),
                urgent ? NotificationManager.IMPORTANCE_HIGH : NotificationManager.IMPORTANCE_DEFAULT));
        Notification.Builder one = new Notification.Builder(app, channel)
                .setSmallIcon(android.R.drawable.ic_popup_reminder)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(new Notification.BigTextStyle().bigText(body))
                .setAutoCancel(true)
                .setNumber(Math.max(unread, 1))
                .setContentIntent(open(app, link, id, 0))
                .setDeleteIntent(gone(app, id, false));
        Bitmap art = picture.isEmpty() ? null : BitmapFactory.decodeFile(picture);
        if (art != null) {
            one.setLargeIcon(art);
        }
        if (secret) {
            one.setVisibility(Notification.VISIBILITY_PRIVATE).setPublicVersion(new Notification.Builder(app, channel)
                    .setSmallIcon(android.R.drawable.ic_popup_reminder)
                    .setContentTitle("Something new")
                    .build());
        }
        // While something plays there is no sound: only a group's summary would make one, and there is none.
        if (Playing.going()) {
            one.setGroup("quiet").setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY);
        }
        if ((actions & PLAY) != 0) {
            one.addAction(button(app, "Play", open(app, play.isEmpty() ? link : play, id, 1)));
        }
        if ((actions & ACCEPT) != 0) {
            one.addAction(button(app, "Accept", open(app, link, id, 2)));
        }
        if ((actions & LATER) != 0) {
            one.addAction(button(app, "Later", gone(app, id, true)));
        }
        all.notify(TAG, (int) id, one.build());
    }

    private static PendingIntent gone(Context app, long id, boolean later) {
        Intent gone = new Intent(app, Notices.class).putExtra(PRESSED, id).putExtra(LATER_EXTRA, later);
        return PendingIntent.getBroadcast(app, code(id, later ? 3 : 0), gone,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    static void withdraw(Context app, long id) {
        app.getSystemService(NotificationManager.class).cancel(TAG, (int) id);
    }

    /** Android has no count to set on an icon: the launcher shows what the notices say, and none when all are read. */
    static void badge(Context app, long count) {
        unread = (int) Math.min(count, 999);
        if (unread == 0) {
            NotificationManager all = app.getSystemService(NotificationManager.class);
            for (android.service.notification.StatusBarNotification shown : all.getActiveNotifications()) {
                if (TAG.equals(shown.getTag())) {
                    all.cancel(TAG, shown.getId());
                }
            }
        }
    }

    private static Notification.Action button(Context app, String words, PendingIntent pressed) {
        return new Notification.Action.Builder((Icon) null, words, pressed).build();
    }

    /** Each notice and button has its own number, or the system would give all of them the last one's link. */
    private static int code(long id, int which) {
        return (int) id * 4 + which;
    }

    private static PendingIntent open(Context app, String link, long id, int which) {
        Intent open = new Intent(app, Main.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        if (!link.isEmpty()) {
            open.setAction(Intent.ACTION_VIEW).setData(Uri.parse(link));
        }
        if (which != 0) {
            open.putExtra(PRESSED, id);
        }
        return PendingIntent.getActivity(app, code(id, which), open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** What a category is called in the system's settings: the server's kinds (shared/NOTIFICATIONS.md). */
    private static String named(String category) {
        switch (category) {
            case "titles":
                return "New titles";
            case "episodes":
                return "New episodes";
            case "recordings":
                return "Recordings";
            case "downloads":
                return "Downloads";
            case "invites":
                return "Invites to watch together";
            case "signins":
                return "Sign-ins on a new device";
            case "scans":
                return "Library scans";
            case "modules":
                return "Modules";
            case "server":
                return "Server";
            case "messages":
                return "Messages";
            case "":
                return "Other";
            default:
                String words = category.replace('_', ' ').replace('-', ' ');
                return Character.toUpperCase(words.charAt(0)) + words.substring(1);
        }
    }
}
