package com.wittywilla.wittymediaclient.next;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

/**
 * Asks the system for one picture and tells Rust what came ({@link #picked}): its type and bytes, or nothing. Or for a
 * theme's file ({@link #brought}): its name and bytes. An
 * activity of its own, see-through, because only an activity is told what another one chose.
 */
public final class PickImage extends Activity {
    /** A little over what Rust takes, so that a picture that is too big is known to be. */
    private static final int MOST = 8 * 1024 * 1024 + 1;

    /** Asks for a theme's file instead, with the most bytes one may have. */
    static final String THEME = "theme";

    /** The same for an invitation's file, which no app has a type of its own for. */
    private static final String ANY = "any";

    private boolean told;

    /** The type and bytes of the picture, or an empty type and no bytes. */
    public static native void picked(String kind, byte[] data);

    /** The name and bytes of a theme's file. No name: nothing was chosen. {@code large}: it is over the limit, and wasn't read. */
    public static native void brought(String name, byte[] data, boolean large);

    static void file(Activity activity, int most) {
        activity.runOnUiThread(() -> activity.startActivity(
                new Intent(activity, PickImage.class).putExtra(THEME, most).putExtra(ANY, true)));
    }

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (saved != null) {
            return;
        }
        Intent choose = new Intent(Intent.ACTION_GET_CONTENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType(getIntent().hasExtra(ANY) ? "*/*" : getIntent().hasExtra(THEME) ? "application/zip" : "image/*");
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
        if (getIntent().hasExtra(THEME)) {
            new Thread(() -> {
                theme(chosen, getIntent().getIntExtra(THEME, 0));
                runOnUiThread(this::finish);
            }).start();
            return;
        }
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

    private void theme(Uri chosen, int most) {
        String name = "theme.zip";
        long size = -1;
        String[] wanted = {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        try (Cursor about = getContentResolver().query(chosen, wanted, null, null, null)) {
            if (about != null && about.moveToFirst()) {
                name = about.isNull(0) ? name : about.getString(0);
                size = about.isNull(1) ? -1 : about.getLong(1);
            }
        } catch (RuntimeException unknown) {
            // Not every app that has files says more about them: reading stops at the limit all the same.
        }
        if (size > most) {
            brought(name, new byte[0], true);
            return;
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (InputStream in = getContentResolver().openInputStream(chosen)) {
            byte[] some = new byte[65536];
            for (int n = in.read(some); n >= 0 && bytes.size() <= most; n = in.read(some)) {
                bytes.write(some, 0, n);
            }
        } catch (IOException | RuntimeException failed) {
            bytes.reset();
        }
        boolean large = bytes.size() > most;
        brought(name, large ? new byte[0] : bytes.toByteArray(), large);
    }

    @Override
    protected void onDestroy() {
        // Closed with nothing chosen: whoever asked is told so.
        if (isFinishing() && !told) {
            if (getIntent().hasExtra(THEME)) {
                brought("", new byte[0], false);
            } else {
                picked("", new byte[0]);
            }
        }
        super.onDestroy();
    }
}
