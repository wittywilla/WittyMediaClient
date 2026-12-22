package com.wittywilla.wittymediaclient.next;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;

import java.io.File;
import java.io.FileNotFoundException;

/** Gives a television's home screen the pictures of the titles the app put there, and nothing else. */
public final class ShelfPictures extends ContentProvider {
    static final String AT = "content://com.wittywilla.wittymediaclient.next.shelf/";

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        String name = uri.getLastPathSegment();
        if (name == null || !name.matches("[0-9]{1,4}\\.img") || !mode.equals("r")) {
            throw new FileNotFoundException();
        }
        return ParcelFileDescriptor.open(new File(new File(getContext().getFilesDir(), "shelf"), name),
                ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri uri) {
        return "image/*";
    }

    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] with, String order) {
        return null;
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
