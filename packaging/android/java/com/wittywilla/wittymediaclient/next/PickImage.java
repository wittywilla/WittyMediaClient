package com.wittywilla.wittymediaclient.next;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

/**
 * Asks the system for one picture and tells Rust what came ({@link #picked}): its type and bytes, or nothing. An
 * activity of its own, see-through, because only an activity is told what another one chose.
 */
public final class PickImage extends Activity {
    /** A little over what Rust takes, so that a picture that is too big is known to be. */
    private static final int MOST = 8 * 1024 * 1024 + 1;

    private boolean told;

    /** The type and bytes of the picture, or an empty type and no bytes. */
    public static native void picked(String kind, byte[] data);

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (saved != null) {
            return;
        }
        Intent choose = new Intent(Intent.ACTION_GET_CONTENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("image/*");
        try {
            startActivityForResult(choose, 1);
        } catch (ActivityNotFoundException none) {
            finish();
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        final Uri chosen = result == RESULT_OK && data != null ? data.getData() : null;
        if (chosen == null) {
            finish();
            return;
        }
        told = true;
        // Reading may be a download from a cloud's storage, so not on the interface thread.
        new Thread(() -> {
            String kind = getContentResolver().getType(chosen);
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            try (InputStream in = getContentResolver().openInputStream(chosen)) {
                byte[] some = new byte[65536];
                for (int n = in.read(some); n >= 0 && bytes.size() < MOST; n = in.read(some)) {
                    bytes.write(some, 0, n);
                }
            } catch (IOException | RuntimeException failed) {
                bytes.reset();
                kind = null;
            }
            picked(kind == null ? "" : kind, bytes.toByteArray());
            runOnUiThread(this::finish);
        }).start();
    }

    @Override
    protected void onDestroy() {
        // Closed with nothing chosen: whoever asked is told so.
        if (isFinishing() && !told) {
            picked("", new byte[0]);
        }
        super.onDestroy();
    }
}
