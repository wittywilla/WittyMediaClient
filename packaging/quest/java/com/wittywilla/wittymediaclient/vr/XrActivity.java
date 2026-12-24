package com.wittywilla.wittymediaclient.vr;

import android.app.NativeActivity;
import android.app.PictureInPictureParams;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import java.lang.reflect.Method;

/**
 * The headset app's window: a NativeActivity that runs libwitty_xr.so. It is there for what a bare NativeActivity
 * can't do for the classes shared with the phone app (packaging/android/java).
 */
public final class XrActivity extends NativeActivity {
    @Override
    protected void onCreate(Bundle saved) {
        // Java's own native methods (Playing.heard, Views.serve, ...) are looked for only in libraries Java loaded.
        System.loadLibrary("witty_xr");
        super.onCreate(saved);
        planNotes();
        if (saved == null) {
            opened(getIntent());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        opened(intent);
    }

    /** Asks for what is new while the app is closed, as the phone app does. */
    private void planNotes() {
        try {
            Class<?> job = Class.forName("com.wittywilla.wittymediaclient.next.NotesJob");
            Method method = job.getDeclaredMethod("plan", android.content.Context.class);
            method.setAccessible(true);
            method.invoke(null, getApplicationContext());
        } catch (ReflectiveOperationException error) {
            android.util.Log.w("witty", "The check for notices couldn't be planned", error);
        }
    }

    private static void opened(Intent intent) {
        Uri link = intent == null || !Intent.ACTION_VIEW.equals(intent.getAction()) ? null : intent.getData();
        if (link == null) {
            return;
        }
        try {
            // Package-private in the phone app's class.
            Class<?> playing = Class.forName("com.wittywilla.wittymediaclient.next.Playing");
            Method method = playing.getDeclaredMethod("opened", String.class);
            method.setAccessible(true);
            method.invoke(null, link.toString());
        } catch (ReflectiveOperationException | UnsatisfiedLinkError error) {
            android.util.Log.w("witty", "The link couldn't be passed on", error);
        }
    }

    /** Called when "Look to point" is turned on: the system asks the person, once, for what their eyes look at. */
    public void askEyes() {
        String eyes = "com.oculus.permission.EYE_TRACKING";
        runOnUiThread(() -> {
            if (checkSelfPermission(eyes) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[] {eyes}, 1);
            }
        });
    }

    /** Asked by the shell before it offers searching by voice (speech/android.rs): there is none here. */
    public boolean canListen() {
        return false;
    }

    public void listen() {}

    public void quiet() {}

    /** An immersive app has no small window, and the system throws if one is asked for (Playing.small). */
    @Override
    public void setPictureInPictureParams(PictureInPictureParams params) {}
}
