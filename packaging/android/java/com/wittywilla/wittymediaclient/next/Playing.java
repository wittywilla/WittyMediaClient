package com.wittywilla.wittymediaclient.next;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.app.PendingIntent;
import android.app.PictureInPictureParams;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Rational;
import android.view.Display;
import android.view.View;
import android.view.Window;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * What the system is told of what plays: its card, the keys of a headset or a remote, and a service that keeps the
 * sound going with the app out of sight. Rust calls the static methods and hears back through {@link #heard}.
 */
public final class Playing extends Service {
    private static final String CHANNEL = "playing";
    private static final int CARD = 1;

    private static MediaSession session;
    private static AudioFocusRequest focus;
    private static boolean quietened;
    private static BroadcastReceiver unplugged;
    private static String picturePath = "";
    private static Bitmap picture;
    private static String title = "";
    private static String line = "";
    private static boolean going;
    private static boolean more;
    /** A book or a podcast: its card steps by seconds. */
    private static boolean spoken;
    /** Keep the processor and the Wi-Fi going while something plays with the screen off. */
    private static PowerManager.WakeLock wake;
    private static WifiManager.WifiLock wifi;
    private static final Handler LATER = new Handler(Looper.getMainLooper());
    private static final Runnable REST = Playing::rest;
    /** How long the locks outlast playing, so that buffering and the gap to the next title don't lose them. */
    private static final long GRACE_MS = 30_000;
    private static boolean immersive;
    /** The app is light under the system's bars, so their icons are dark. */
    private static boolean pale;
    /** The shape of the film's picture, when it may go on in a small window. */
    static Rational shape;

    static native void heard(String what, long value);

    /** Whether something is playing now. */
    static boolean going() {
        return going;
    }

    static native void opened(String link);

    /** A file with no path: a descriptor that is Rust's from now on, and the name it goes by. */
    static native void handed(int fd, String name);

    static void now(Activity activity, String name, String about, String art, long duration, long position, float speed,
            boolean playing, boolean next, boolean film, boolean book) {
        activity.runOnUiThread(() -> {
            title = name;
            line = about;
            more = next;
            spoken = book;
            boolean began = playing && !going;
            going = playing;
            Context app = activity.getApplicationContext();
            hold(app, playing);
            if (!art.equals(picturePath)) {
                picturePath = art;
                picture = art.isEmpty() ? null : BitmapFactory.decodeFile(art);
            }
            if (session == null) {
                session = new MediaSession(app, "WittyMediaClient");
                session.setCallback(new Keys());
                // A press on the notification opens what is playing, by the same link the app takes from anywhere.
                Intent open = app.getPackageManager().getLaunchIntentForPackage(app.getPackageName())
                        .setAction(Intent.ACTION_VIEW)
                        .setData(Uri.parse("wittymedia://route/%2Fnow-playing"))
                        .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
                session.setSessionActivity(PendingIntent.getActivity(app, 0, open, PendingIntent.FLAG_IMMUTABLE));
            }
            MediaMetadata.Builder told = new MediaMetadata.Builder()
                    .putString(MediaMetadata.METADATA_KEY_TITLE, name)
                    .putString(MediaMetadata.METADATA_KEY_ARTIST, about)
                    .putLong(MediaMetadata.METADATA_KEY_DURATION, duration);
            if (picture != null) {
                told.putBitmap(MediaMetadata.METADATA_KEY_ART, picture);
            }
            session.setMetadata(told.build());
            // A book keeps its place: no Previous or Next, but steps of seconds, which the card shows as its own.
            PlaybackState.Builder state = new PlaybackState.Builder()
                    .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                            | PlaybackState.ACTION_STOP | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_REWIND
                            | PlaybackState.ACTION_FAST_FORWARD
                            | (book ? 0 : PlaybackState.ACTION_SKIP_TO_PREVIOUS)
                            | (next && !book ? PlaybackState.ACTION_SKIP_TO_NEXT : 0))
                    .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, position,
                            playing ? speed : 0f);
            if (book) {
                state.addCustomAction(new PlaybackState.CustomAction.Builder(
                        "back", "Back 15 seconds", android.R.drawable.ic_media_rew).build());
                state.addCustomAction(new PlaybackState.CustomAction.Builder(
                        "on", "Forward 30 seconds", android.R.drawable.ic_media_ff).build());
            }
            session.setPlaybackState(state.build());
            session.setActive(true);
            if (began) {
                listen(app, film);
            }
            try {
                app.startForegroundService(new Intent(app, Playing.class));
            } catch (RuntimeException refused) {
                // Out of sight, and the system starts no new service then: the card comes with the next start.
            }
        });
    }

    static void give(Activity activity, String from, String name, boolean view) {
        Shared.give(activity, from, name, view);
    }

    static void over(Activity activity) {
        activity.runOnUiThread(() -> {
            going = false;
            rest();
            Context app = activity.getApplicationContext();
            if (session != null) {
                session.setActive(false);
                session.release();
                session = null;
            }
            AudioManager audio = app.getSystemService(AudioManager.class);
            if (focus != null) {
                audio.abandonAudioFocusRequest(focus);
                focus = null;
            }
            if (unplugged != null) {
                app.unregisterReceiver(unplugged);
                unplugged = null;
            }
            app.stopService(new Intent(app, Playing.class));
        });
    }

    @SuppressWarnings("deprecation") // The high-performance Wi-Fi lock is what keeps the older versions' Wi-Fi awake.
    private static void hold(Context app, boolean playing) {
        if (!playing) {
            if (wake != null && wake.isHeld()) {
                LATER.removeCallbacks(REST);
                LATER.postDelayed(REST, GRACE_MS);
            }
            return;
        }
        LATER.removeCallbacks(REST);
        if (wake == null) {
            wake = app.getSystemService(PowerManager.class)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "WittyMediaClient:playing");
            wake.setReferenceCounted(false);
            WifiManager network = app.getSystemService(WifiManager.class);
            if (network != null) {
                wifi = network.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "WittyMediaClient:playing");
                wifi.setReferenceCounted(false);
            }
        }
        wake.acquire();
        if (wifi != null) {
            wifi.acquire();
        }
    }

    private static WifiManager.MulticastLock nearby;

    /** What is sent to every device on the network comes to the app, or no longer. */
    static void nearby(Activity activity, boolean on) {
        if (nearby == null) {
            WifiManager network = activity.getApplicationContext().getSystemService(WifiManager.class);
            if (network == null) {
                return;
            }
            nearby = network.createMulticastLock("WittyMediaClient:nearby");
            nearby.setReferenceCounted(false);
        }
        if (on) {
            nearby.acquire();
        } else if (nearby.isHeld()) {
            nearby.release();
        }
    }

    private static void rest() {
        LATER.removeCallbacks(REST);
        if (wake != null && wake.isHeld()) {
            wake.release();
        }
        if (wifi != null && wifi.isHeld()) {
            wifi.release();
        }
    }

    /** Other sound gives way to this, and this to a call or another player; headphones that come out pause it. */
    private static void listen(Context app, boolean film) {
        AudioManager audio = app.getSystemService(AudioManager.class);
        if (focus == null) {
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(film ? AudioAttributes.CONTENT_TYPE_MOVIE : AudioAttributes.CONTENT_TYPE_MUSIC)
                            .build())
                    .setOnAudioFocusChangeListener(change -> {
                        if (change == AudioManager.AUDIOFOCUS_GAIN) {
                            if (quietened) {
                                quietened = false;
                                heard("play", 0);
                            }
                        } else if (change == AudioManager.AUDIOFOCUS_LOSS
                                || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                            quietened = going && change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT;
                            heard("pause", 0);
                        }
                    })
                    .build();
        }
        audio.requestAudioFocus(focus);
        if (unplugged == null) {
            unplugged = new BroadcastReceiver() {
                @Override
                public void onReceive(Context context, Intent intent) {
                    heard("pause", 0);
                }
            };
            app.registerReceiver(unplugged, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
        }
    }

    /** Bit 1: saving power. Bit 2: the data is counted or saved. Bit 4: short of memory. */
    static int conditions(Activity activity) {
        Context app = activity.getApplicationContext();
        int said = 0;
        android.os.PowerManager power = (android.os.PowerManager) app.getSystemService(Context.POWER_SERVICE);
        if (power != null && power.isPowerSaveMode()) {
            said |= 1;
        }
        android.net.ConnectivityManager net =
                (android.net.ConnectivityManager) app.getSystemService(Context.CONNECTIVITY_SERVICE);
        if (net != null && (net.isActiveNetworkMetered() || (Build.VERSION.SDK_INT >= 24
                && net.getRestrictBackgroundStatus() == android.net.ConnectivityManager.RESTRICT_BACKGROUND_STATUS_ENABLED))) {
            said |= 2;
        }
        android.app.ActivityManager memory = (android.app.ActivityManager) app.getSystemService(Context.ACTIVITY_SERVICE);
        if (memory != null) {
            android.app.ActivityManager.MemoryInfo info = new android.app.ActivityManager.MemoryInfo();
            memory.getMemoryInfo(info);
            if (info.lowMemory) {
                said |= 4;
            }
        }
        return said;
    }

    static void flag(Activity activity, String what, boolean on) {
        activity.runOnUiThread(() -> {
            if (what.equals("awake")) {
                int flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON;
                if (on) {
                    activity.getWindow().addFlags(flag);
                } else {
                    activity.getWindow().clearFlags(flag);
                }
            } else if (what.equals("bars")) {
                immersive = on;
                visibility(activity.getWindow());
            } else if (what.equals("sideways")) {
                activity.setRequestedOrientation(on ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                        : ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
            }
        });
    }

    // Deprecated from Android 11, and still what every version does: a swipe shows the bars for a moment.
    private static void visibility(Window window) {
        int flags = immersive ? View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE : 0;
        // Before Android 11 the icons' colour is among the same flags.
        if (Build.VERSION.SDK_INT < 30 && pale) {
            flags |= View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        }
        window.getDecorView().setSystemUiVisibility(flags);
    }

    /** The colour the app draws under the system's bars: theirs where they have one, with icons that show on it. */
    static void barsOver(Activity activity, int rgb) {
        activity.runOnUiThread(() -> {
            pale = (rgb >> 16 & 255) * 299 + (rgb >> 8 & 255) * 587 + (rgb & 255) * 114 > 128_000;
            Window window = activity.getWindow();
            window.setStatusBarColor(0xff000000 | rgb);
            window.setNavigationBarColor(0xff000000 | rgb);
            if (Build.VERSION.SDK_INT < 30) {
                visibility(window);
            } else if (window.getInsetsController() != null) {
                int both = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                        | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                window.getInsetsController().setSystemBarsAppearance(pale ? both : 0, both);
            }
        });
    }

    /** The film's shape, for the small window when the app is left. 0: no small window. */
    static void small(Activity activity, int wide, int high) {
        activity.runOnUiThread(() -> {
            shape = wide > 0 && high > 0 ? fitting(wide, high) : null;
            if (Build.VERSION.SDK_INT >= 31 && canBeSmall(activity)) {
                PictureInPictureParams.Builder how = new PictureInPictureParams.Builder().setAutoEnterEnabled(shape != null);
                if (shape != null) {
                    how.setAspectRatio(shape);
                }
                activity.setPictureInPictureParams(how.build());
            }
        });
    }

    /** The system takes nothing wider than 2.39:1 or taller than 1:2.39. */
    private static Rational fitting(int wide, int high) {
        double ratio = (double) wide / high;
        return ratio > 2.38 ? new Rational(238, 100) : ratio < 0.42 ? new Rational(42, 100) : new Rational(wide, high);
    }

    /** Whether the screen is switched off or going off. */
    static boolean screenOff(Activity activity) {
        PowerManager power = activity.getSystemService(PowerManager.class);
        return power != null && !power.isInteractive();
    }

    static boolean canBeSmall(Activity activity) {
        return activity.getPackageManager().hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE);
    }

    /** Asks the screen for the mode of its size whose rate suits a film, or for its own with a rate of 0. */
    static boolean display(Activity activity, float rate, boolean hdr) {
        Display screen = activity.getWindowManager().getDefaultDisplay();
        Display.Mode now = screen.getMode();
        int best = 0;
        float off = 0.1f;
        for (Display.Mode mode : screen.getSupportedModes()) {
            if (mode.getPhysicalWidth() != now.getPhysicalWidth() || mode.getPhysicalHeight() != now.getPhysicalHeight()) {
                continue;
            }
            // A whole number of screen pictures to one of the film's suits it as well.
            float times = rate > 0 ? mode.getRefreshRate() / rate : 0;
            float away = Math.abs(times - Math.round(times));
            if (Math.round(times) >= 1 && away < off) {
                off = away;
                best = mode.getModeId();
            }
        }
        final int mode = best;
        activity.runOnUiThread(() -> {
            WindowManager.LayoutParams params = activity.getWindow().getAttributes();
            params.preferredDisplayModeId = mode;
            if (Build.VERSION.SDK_INT >= 26) {
                activity.getWindow().setColorMode(hdr ? ActivityInfo.COLOR_MODE_HDR : ActivityInfo.COLOR_MODE_DEFAULT);
            }
            activity.getWindow().setAttributes(params);
        });
        return rate == 0 || mode != 0;
    }

    static void shelf(Activity activity, String rows) {
        Context app = activity.getApplicationContext();
        boolean television = app.getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK);
        new Thread(() -> {
            if (television) {
                HomeRows.put(app, rows);
            } else {
                Widget.put(app, rows);
            }
        }).start();
    }

    private static final class Keys extends MediaSession.Callback {
        @Override
        public void onPlay() {
            heard("play", 0);
        }

        @Override
        public void onPause() {
            heard("pause", 0);
        }

        @Override
        public void onStop() {
            heard("stop", 0);
        }

        @Override
        public void onSkipToNext() {
            heard("next", 0);
        }

        @Override
        public void onSkipToPrevious() {
            heard("previous", 0);
        }

        @Override
        public void onRewind() {
            heard("back", 0);
        }

        @Override
        public void onFastForward() {
            heard("on", 0);
        }

        @Override
        public void onCustomAction(String action, Bundle extras) {
            heard(action, 0);
        }

        @Override
        public void onSeekTo(long to) {
            heard("seek", to);
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        String asked = intent == null ? null : intent.getAction();
        if (asked != null) {
            heard(asked, 0);
        }
        getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel(CHANNEL, "Playing", NotificationManager.IMPORTANCE_LOW));
        Notification.Builder card = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.status_icon)
                .setContentTitle(title)
                .setContentText(line)
                .setLargeIcon(picture)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setOngoing(going);
        card.addAction(spoken ? button(android.R.drawable.ic_media_rew, "Back 15 seconds", "back")
                : button(android.R.drawable.ic_media_previous, "Previous", "previous"));
        card.addAction(button(going ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play,
                going ? "Pause" : "Play", "toggle"));
        if (spoken) {
            card.addAction(button(android.R.drawable.ic_media_ff, "Forward 30 seconds", "on"));
        } else if (more) {
            card.addAction(button(android.R.drawable.ic_media_next, "Next", "next"));
        }
        Notification.MediaStyle style = new Notification.MediaStyle();
        if (spoken) {
            style.setShowActionsInCompactView(0, 1, 2);
        } else {
            style.setShowActionsInCompactView(1);
        }
        if (session != null) {
            style.setMediaSession(session.getSessionToken());
            card.setContentIntent(session.getController().getSessionActivity());
        }
        Notification shown = card.setStyle(style).build();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(CARD, shown, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(CARD, shown);
        }
        if (session == null) {
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    private Notification.Action button(int icon, String words, String what) {
        PendingIntent pressed = PendingIntent.getService(this, what.hashCode(),
                new Intent(this, Playing.class).setAction(what), PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, icon), words, pressed)
                .build();
    }

    /** The app was swiped away: what played ends with it. */
    @Override
    public void onTaskRemoved(Intent intent) {
        heard("stop", 0);
        rest();
        stopSelf();
    }
}
