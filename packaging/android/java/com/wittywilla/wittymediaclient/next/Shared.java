package com.wittywilla.wittymediaclient.next;

import android.app.Activity;
import android.content.ClipData;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Intent;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.util.Log;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.util.Locale;

/**
 * Hands one file at a time to another app: a copy in the app's own cache, which that app may only read, and only
 * because it was given that one address.
 */
public final class Shared extends ContentProvider {
    private static final String AUTHORITY = "com.wittywilla.wittymediaclient.next.shared";

    /** Copies the file under the name and offers it: to an app that shows it, or to the system's share sheet. */
    static void give(Activity activity, String from, String name, boolean view) {
        new Thread(() -> {
            try {
                File folder = new File(activity.getCacheDir(), "shared");
                folder.mkdirs();
                File[] before = folder.listFiles();
                if (before != null) {
                    for (File old : before) {
                        old.delete();
                    }
                }
                File to = new File(folder, new File(name).getName());
                try (InputStream in = Files.newInputStream(new File(from).toPath());
                        OutputStream out = Files.newOutputStream(to.toPath())) {
                    byte[] some = new byte[65536];
                    for (int read = in.read(some); read > 0; read = in.read(some)) {
                        out.write(some, 0, read);
                    }
                }
                Uri uri = new Uri.Builder().scheme("content").authority(AUTHORITY).appendPath(to.getName()).build();
                Intent intent = new Intent(view ? Intent.ACTION_VIEW : Intent.ACTION_SEND);
                if (view) {
                    intent.setDataAndType(uri, kind(to.getName()));
                } else {
                    intent.setType(kind(to.getName()));
                    intent.putExtra(Intent.EXTRA_STREAM, uri);
                    intent.setClipData(ClipData.newRawUri(to.getName(), uri));
                }
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                activity.runOnUiThread(() -> {
                    try {
                        activity.startActivity(Intent.createChooser(intent, to.getName()));
                    } catch (RuntimeException error) {
                        Log.w("witty", "No app took the file", error);
                    }
                });
            } catch (IOException | RuntimeException error) {
                Log.w("witty", "The file couldn't be handed over", error);
            }
        }).start();
    }

    /** Removes the copies with this ending, once what they were handed over for is done with. */
    static void tidy(Activity activity, String ending) {
        File[] files = new File(activity.getCacheDir(), "shared").listFiles();
        if (files != null) {
            for (File file : files) {
                if (file.getName().endsWith("." + ending)) {
                    file.delete();
                }
            }
        }
    }

    private static String kind(String name) {
        String end = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        String kind = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(end);
        return kind != null ? kind : "application/octet-stream";
    }

    /** The one file an address names, straight in the folder and nowhere else. */
    private File file(Uri uri) throws FileNotFoundException {
        String name = uri.getLastPathSegment();
        if (name == null || uri.getPathSegments().size() != 1 || name.contains("/") || name.startsWith(".")) {
            throw new FileNotFoundException();
        }
        File file = new File(new File(getContext().getCacheDir(), "shared"), name);
        if (!file.isFile()) {
            throw new FileNotFoundException();
        }
        return file;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!mode.equals("r")) {
            throw new FileNotFoundException();
        }
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri uri) {
        String name = uri.getLastPathSegment();
        return name == null ? null : kind(name);
    }

    /** Its name and size, which the app that takes it asks for. */
    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] with, String order) {
        MatrixCursor cursor = new MatrixCursor(new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        try {
            File file = file(uri);
            cursor.addRow(new Object[] {file.getName(), file.length()});
        } catch (FileNotFoundException gone) {
            Log.w("witty", "Asked about a file that isn't there", gone);
        }
        return cursor;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String where, String[] with) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String where, String[] with) {
        return 0;
    }
}
