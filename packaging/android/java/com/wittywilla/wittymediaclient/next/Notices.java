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
import android.service.notification.StatusBarNotification;
import java.time.OffsetDateTime;
import java.time.format.DateTimeParseException;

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
    /** A kind's group, under which the system folds its notices together. */
    private static final String GROUP_TAG = "notice-group";
    private static final int DISMISSED = 0;
    private static final int PUT_OFF = 1;
    private static final int OPENED = 2;

    /** Asks the servers and shows what is new: for {@link NotesJob}, in its own process. */
    static native void check(Context app, String folder);

    /** Keeps what was done with one, to tell its server at the next connection. */
    private static native void did(String folder, long id, int what);

    /** "Later" or a swipe: the notice goes, nothing opens, and the server is told. */
    @Override
    public void onReceive(Context context, Intent intent) {
        long id = intent.getLongExtra(PRESSED, 0);
        done(context, id, intent.getBooleanExtra(LATER_EXTRA, false) ? PUT_OFF : DISMISSED);
    }

    /** It or one of its buttons was pressed, which opened the app: it is read, here and on every device. */
    static void opened(Context app, long id) {
        done(app, id, OPENED);
    }

    private static void done(Context app, long id, int what) {
        withdraw(app, id);
        System.loadLibrary("witty_client");
        did(app.getFilesDir().getPath(), id, what);
    }

    static void post(Context from, long id, String category, String title, String body, String link,
            String play, int actions, String picture, boolean sound, String lock, int count, String expires) {
        Context app = from.getApplicationContext();
        // A television shows none of the system's: the app's own card does.
        if (app.getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK)) {
            return;
        }
        show(app, id, category, title, body, link, play, actions, picture, sound, lock, count, expires);
    }

    private static void show(Context app, long id, String category, String title, String body, String link, String play,
            int actions, String picture, boolean sound, String lock, int count, String expires) {
        long left = left(expires);
        if (left < 0) {
            withdraw(app, id);
            return;
        }
        NotificationManager all = app.getSystemService(NotificationManager.class);
        String channel = channel(all, category);
        Notification.Builder one = new Notification.Builder(app, channel)
                .setSmallIcon(R.drawable.status_icon)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(new Notification.BigTextStyle().bigText(body))
                .setAutoCancel(true)
                // The same one again (a count that grew) changes its words without another sound.
                .setOnlyAlertOnce(true)
                .setGroup(channel)
                .setNumber(Math.max(count, 1))
                .setContentIntent(open(app, link, id, 0))
                .setDeleteIntent(gone(app, id, false));
        Bitmap art = picture.isEmpty() ? null : BitmapFactory.decodeFile(picture);
        if (art != null) {
            one.setLargeIcon(art);
        }
        // The server's choice for a locked screen: everything (no title given), its other words, or nothing at all.
        if (lock != null && lock.isEmpty()) {
            one.setVisibility(Notification.VISIBILITY_SECRET);
        } else if (lock != null) {
            one.setVisibility(Notification.VISIBILITY_PRIVATE).setPublicVersion(new Notification.Builder(app, channel)
                    .setSmallIcon(R.drawable.status_icon)
                    .setContentTitle(lock)
                    .build());
        }
        if (left > 0) {
            one.setTimeoutAfter(left);
        }
        // Quiet by the server's say (quiet hours, the person's choices) or while something plays: only its group's
        // summary would make a sound, and the summary never does.
        if (!sound || Playing.going()) {
            one.setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY);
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
        all.notify(GROUP_TAG, channel.hashCode(), new Notification.Builder(app, channel)
                .setSmallIcon(R.drawable.status_icon)
                .setSubText(named(category))
                .setGroup(channel)
                .setGroupSummary(true)
                .setGroupAlertBehavior(Notification.GROUP_ALERT_CHILDREN)
                .setAutoCancel(true)
                .setVisibility(lock == null ? Notification.VISIBILITY_PUBLIC : Notification.VISIBILITY_PRIVATE)
                .build());
    }

    /** Takes away the groups with nothing left in them, but for one being taken away now. */
    private static void tidy(NotificationManager all, int leaving) {
        StatusBarNotification[] shown = all.getActiveNotifications();
        for (StatusBarNotification group : shown) {
            if (!GROUP_TAG.equals(group.getTag())) {
                continue;
            }
            String key = group.getNotification().getGroup();
            boolean left = false;
            for (StatusBarNotification one : shown) {
                left |= TAG.equals(one.getTag()) && one.getId() != leaving
                        && key != null && key.equals(one.getNotification().getGroup());
            }
            if (!left) {
                all.cancel(GROUP_TAG, group.getId());
            }
        }
    }

    private static PendingIntent gone(Context app, long id, boolean later) {
        Intent gone = new Intent(app, Notices.class).putExtra(PRESSED, id).putExtra(LATER_EXTRA, later);
        return PendingIntent.getBroadcast(app, code(id, later ? 3 : 0), gone,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    static void withdraw(Context app, long id) {
        NotificationManager all = app.getSystemService(NotificationManager.class);
        all.cancel(TAG, (int) id);
        tidy(all, (int) id);
    }

    /** Android has no count to set on an icon: the launcher shows what the notices say, and none when all are read. */
    static void badge(Context app, long count) {
        unread = (int) Math.min(count, 999);
        if (unread == 0) {
            NotificationManager all = app.getSystemService(NotificationManager.class);
            for (StatusBarNotification shown : all.getActiveNotifications()) {
                if (TAG.equals(shown.getTag()) || GROUP_TAG.equals(shown.getTag())) {
                    all.cancel(shown.getTag(), shown.getId());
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
        open.putExtra(PRESSED, id);
        return PendingIntent.getActivity(app, code(id, which), open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** How long it still counts, in milliseconds: 0 with no end, less than 0 when it is over. */
    private static long left(String expires) {
        if (expires.isEmpty()) {
            return 0;
        }
        try {
            long left = OffsetDateTime.parse(expires).toInstant().toEpochMilli() - System.currentTimeMillis();
            return left > 0 ? left : -1;
        } catch (DateTimeParseException unreadable) {
            return 0;
        }
    }

    /**
     * The kind's channel, made if it isn't there. How loud it is belongs to the person once it is made: this is only
     * where it starts. Somebody waiting (an invite, a sign-in) pops up; the server's own housekeeping is silent.
     */
    private static String channel(NotificationManager all, String category) {
        String id = "n-" + (category.isEmpty() ? "other" : category);
        int importance;
        switch (category) {
            case "invites":
            case "signins":
            case "messages":
            case "people":
                importance = NotificationManager.IMPORTANCE_HIGH;
                break;
            case "scans":
            case "modules":
            case "server":
                importance = NotificationManager.IMPORTANCE_LOW;
                break;
            default:
                importance = NotificationManager.IMPORTANCE_DEFAULT;
        }
        all.createNotificationChannel(new NotificationChannel(id, named(category), importance));
        return id;
    }

    /** Every kind's channel from the start, so each can be set in the system's settings before its first notice. */
    static void channels(Context app) {
        NotificationManager all = app.getSystemService(NotificationManager.class);
        for (String kind : new String[] {"titles", "episodes", "recordings", "downloads", "invites", "signins",
                "scans", "modules", "server", "messages", "requests", "people", "weekly"}) {
            channel(all, kind);
        }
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
            case "requests":
                return "Wishes";
            case "people":
                return "From people here";
            case "weekly":
                return "A weekly letter";
            case "":
                return "Other";
            default:
                String words = category.replace('_', ' ').replace('-', ' ');
                return Character.toUpperCase(words.charAt(0)) + words.substring(1);
        }
    }
}
