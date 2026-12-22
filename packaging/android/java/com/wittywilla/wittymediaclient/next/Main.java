package com.wittywilla.wittymediaclient.next;

import android.app.NativeActivity;
import android.app.PictureInPictureParams;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.KeyEvent;

/** The app's window. It says which links it is opened with, and goes small when it is left with a film playing. */
public final class Main extends NativeActivity {
    @Override
    protected void onCreate(Bundle saved) {
        // Java's own native methods are looked for in libraries Java loaded.
        System.loadLibrary("witty_client");
        super.onCreate(saved);
        // From Android 17 a server on the local network is reached only with the person's leave.
        String lan = "android.permission.ACCESS_LOCAL_NETWORK";
        if (Build.VERSION.SDK_INT >= 37 && checkSelfPermission(lan) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {lan}, 3);
        }
        if (saved == null) {
            opened(getIntent());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        opened(intent);
    }

    private static void opened(Intent intent) {
        Uri link = intent == null || !Intent.ACTION_VIEW.equals(intent.getAction()) ? null : intent.getData();
        if (link != null) {
            Playing.opened(link.toString());
        }
    }

    @Override
    public void onRequestPermissionsResult(int asked, String[] what, int[] answers) {
        super.onRequestPermissionsResult(asked, what, answers);
        if (asked == QrCamera.ASKED) {
            boolean yes = answers.length > 0 && answers[0] == android.content.pm.PackageManager.PERMISSION_GRANTED;
            QrCamera.answered(this, yes);
        }
    }

    @Override
    protected void onUserLeaveHint() {
        super.onUserLeaveHint();
        // From Android 12 on the system does this by itself, and smoother.
        if (Build.VERSION.SDK_INT < 31 && Playing.shape != null && Playing.canBeSmall(this)) {
            enterPictureInPictureMode(new PictureInPictureParams.Builder().setAspectRatio(Playing.shape).build());
        }
    }

    @Override
    public void onPictureInPictureModeChanged(boolean small, Configuration now) {
        super.onPictureInPictureModeChanged(small, now);
        Playing.heard("small", small ? 1 : 0);
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_GUIDE) {
            if (event.getAction() == KeyEvent.ACTION_UP) {
                Playing.heard("guide", 0);
            }
            return true;
        }
        return super.dispatchKeyEvent(event);
    }
}
