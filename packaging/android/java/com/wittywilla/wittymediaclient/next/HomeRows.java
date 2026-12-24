package com.wittywilla.wittymediaclient.next;

import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.media.tv.TvContract;
import android.net.Uri;
import android.provider.BaseColumns;
import android.util.Log;

import java.io.IOException;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The rows on a television's home screen: a channel of the app's, and what someone is in the middle of. */
final class HomeRows {
    private static final int LOGO = 240;

    private HomeRows() {
    }

    /** Changes what is there into the rows, so the order the person gave them and what they hid stay so. */
    static synchronized void put(Context app, String json) {
        try {
            JSONArray rows = new JSONArray(json);
            ContentResolver system = app.getContentResolver();
            Map<String, Kept> channels = kept(system, TvContract.Channels.CONTENT_URI,
                    TvContract.Channels.COLUMN_INTERNAL_PROVIDER_ID, null);
            Map<String, Kept> watching = kept(system, TvContract.WatchNextPrograms.CONTENT_URI,
                    TvContract.WatchNextPrograms.COLUMN_INTERNAL_PROVIDER_ID,
                    TvContract.WatchNextPrograms.COLUMN_LAST_PLAYBACK_POSITION_MILLIS);
            for (int at = 0; at < rows.length(); at++) {
                JSONObject row = rows.getJSONObject(at);
                JSONArray items = row.getJSONArray("items");
                if (row.getString("kind").equals("continue")) {
                    for (int one = 0; one < items.length(); one++) {
                        next(app, items.getJSONObject(one), watching, System.currentTimeMillis() - one);
                    }
                } else {
                    channel(app, row.getString("title"), items, channels);
                }
            }
            // What the television now holds of ours: a launcher may show none of it, so the log says it.
            Log.i("WittyMediaClient", "Home screen rows: " + kept(system, TvContract.Channels.CONTENT_URI,
                    TvContract.Channels.COLUMN_INTERNAL_PROVIDER_ID, null).size() + " channels, "
                    + kept(system, TvContract.WatchNextPrograms.CONTENT_URI,
                            TvContract.WatchNextPrograms.COLUMN_INTERNAL_PROVIDER_ID,
                            TvContract.WatchNextPrograms.COLUMN_LAST_PLAYBACK_POSITION_MILLIS).size() + " to continue");
            // What is left is in no row any more.
            for (Kept gone : channels.values()) {
                system.delete(TvContract.buildChannelUri(gone.id), null, null);
            }
            for (Kept gone : watching.values()) {
                system.delete(TvContract.buildWatchNextProgramUri(gone.id), null, null);
            }
        } catch (IOException | JSONException | RuntimeException failed) {
            // A television with no home rows, or one that refuses them.
            Log.i("WittyMediaClient", "No rows on the home screen: " + failed.getMessage());
        }
    }

    /** An entry of the app's that is already there. */
    private static final class Kept {
        final long id;
        final long position;

        Kept(long id, long position) {
            this.id = id;
            this.position = position;
        }
    }

    /**
     * The app's entries at an address, by its own id for them. One without an id, or with another's, is taken away.
     * The provider lets an app see only its own, and takes no selection from it.
     */
    private static Map<String, Kept> kept(ContentResolver system, Uri at, String key, String position) {
        Map<String, Kept> found = new HashMap<>();
        String[] columns = position == null ? new String[] {BaseColumns._ID, key}
                : new String[] {BaseColumns._ID, key, position};
        List<Long> spare = new ArrayList<>();
        try (Cursor all = system.query(at, columns, null, null, null)) {
            while (all != null && all.moveToNext()) {
                long id = all.getLong(0);
                String name = all.getString(1);
                if (name == null || found.containsKey(name)) {
                    spare.add(id);
                } else {
                    found.put(name, new Kept(id, position == null ? 0 : all.getLong(2)));
                }
            }
        }
        for (long id : spare) {
            system.delete(ContentUris.withAppendedId(at, id), null, null);
        }
        return found;
    }

    private static ContentValues shared(JSONObject item) throws JSONException {
        ContentValues values = new ContentValues();
        values.put(TvContract.PreviewPrograms.COLUMN_TYPE, TvContract.PreviewPrograms.TYPE_MOVIE);
        values.put(TvContract.PreviewPrograms.COLUMN_TITLE, item.getString("title"));
        values.put(TvContract.PreviewPrograms.COLUMN_SHORT_DESCRIPTION, item.getString("line"));
        if (!item.getString("picture").isEmpty()) {
            values.put(TvContract.PreviewPrograms.COLUMN_POSTER_ART_URI, ShelfPictures.AT + item.getString("picture"));
        } else {
            values.putNull(TvContract.PreviewPrograms.COLUMN_POSTER_ART_URI);
        }
        values.put(TvContract.PreviewPrograms.COLUMN_POSTER_ART_ASPECT_RATIO,
                TvContract.PreviewPrograms.ASPECT_RATIO_16_9);
        values.put(TvContract.PreviewPrograms.COLUMN_INTENT_URI, item.getString("link"));
        values.put(TvContract.PreviewPrograms.COLUMN_INTERNAL_PROVIDER_ID, item.getString("id"));
        if (item.getLong("durationMs") > 0) {
            values.put(TvContract.PreviewPrograms.COLUMN_DURATION_MILLIS, (int) item.getLong("durationMs"));
        }
        return values;
    }

    private static void next(Context app, JSONObject item, Map<String, Kept> there, long when) throws JSONException {
        ContentValues values = shared(item);
        values.put(TvContract.WatchNextPrograms.COLUMN_WATCH_NEXT_TYPE,
                TvContract.WatchNextPrograms.WATCH_NEXT_TYPE_CONTINUE);
        int position = (int) item.getLong("positionMs");
        values.put(TvContract.WatchNextPrograms.COLUMN_LAST_PLAYBACK_POSITION_MILLIS, position);
        Kept old = there.remove(item.getString("id"));
        // Only something watched since moves to the front of the system's row.
        if (old == null || old.position != position) {
            values.put(TvContract.WatchNextPrograms.COLUMN_LAST_ENGAGEMENT_TIME_UTC_MILLIS, when);
        }
        if (old == null) {
            app.getContentResolver().insert(TvContract.WatchNextPrograms.CONTENT_URI, values);
        } else {
            app.getContentResolver().update(TvContract.buildWatchNextProgramUri(old.id), values, null, null);
        }
    }

    private static void channel(Context app, String name, JSONArray items, Map<String, Kept> there)
            throws IOException, JSONException {
        ContentResolver system = app.getContentResolver();
        ContentValues values = new ContentValues();
        values.put(TvContract.Channels.COLUMN_TYPE, TvContract.Channels.TYPE_PREVIEW);
        values.put(TvContract.Channels.COLUMN_DISPLAY_NAME, name);
        values.put(TvContract.Channels.COLUMN_INTERNAL_PROVIDER_ID, name);
        values.put(TvContract.Channels.COLUMN_APP_LINK_INTENT_URI,
                new Intent(Intent.ACTION_MAIN).setPackage(app.getPackageName()).toUri(Intent.URI_INTENT_SCHEME));
        Kept old = there.remove(name);
        long channel;
        if (old != null) {
            channel = old.id;
            system.update(TvContract.buildChannelUri(channel), values, null, null);
        } else {
            if (items.length() == 0) {
                return;
            }
            Uri made = system.insert(TvContract.Channels.CONTENT_URI, values);
            if (made == null) {
                return;
            }
            channel = ContentUris.parseId(made);
            logo(app, channel);
            // The first channel of an app shows without anyone asking; the person can hide it.
            TvContract.requestChannelBrowsable(app, channel);
        }
        Map<String, Kept> programs = kept(system, TvContract.buildPreviewProgramsUriForChannel(channel),
                TvContract.PreviewPrograms.COLUMN_INTERNAL_PROVIDER_ID, null);
        for (int one = 0; one < items.length(); one++) {
            JSONObject item = items.getJSONObject(one);
            ContentValues program = shared(item);
            program.put(TvContract.PreviewPrograms.COLUMN_CHANNEL_ID, channel);
            program.put(TvContract.PreviewPrograms.COLUMN_WEIGHT, items.length() - one);
            Kept before = programs.remove(item.getString("id"));
            if (before == null) {
                system.insert(TvContract.PreviewPrograms.CONTENT_URI, program);
            } else {
                system.update(TvContract.buildPreviewProgramUri(before.id), program, null, null);
            }
        }
        for (Kept gone : programs.values()) {
            system.delete(TvContract.buildPreviewProgramUri(gone.id), null, null);
        }
    }

    /** The app's icon, which a television shows beside the channel's row. */
    private static void logo(Context app, long channel) throws IOException {
        Bitmap drawn = Bitmap.createBitmap(LOGO, LOGO, Bitmap.Config.ARGB_8888);
        Drawable icon = app.getApplicationInfo().loadIcon(app.getPackageManager());
        icon.setBounds(0, 0, LOGO, LOGO);
        icon.draw(new Canvas(drawn));
        try (OutputStream out = app.getContentResolver().openOutputStream(TvContract.buildChannelLogoUri(channel))) {
            if (out != null) {
                drawn.compress(Bitmap.CompressFormat.PNG, 100, out);
            }
        }
    }
}
