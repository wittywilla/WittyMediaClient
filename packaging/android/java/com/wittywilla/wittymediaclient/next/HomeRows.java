package com.wittywilla.wittymediaclient.next;

import android.content.ContentUris;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.media.tv.TvContract;
import android.net.Uri;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The rows on a television's home screen: a channel of the app's, and what someone is in the middle of. */
final class HomeRows {
    private HomeRows() {
    }

    static synchronized void put(Context app, String json) {
        try {
            JSONArray rows = new JSONArray(json);
            clear(app);
            for (int at = 0; at < rows.length(); at++) {
                JSONObject row = rows.getJSONObject(at);
                JSONArray items = row.getJSONArray("items");
                if (row.getString("kind").equals("continue")) {
                    for (int one = 0; one < items.length(); one++) {
                        next(app, items.getJSONObject(one), System.currentTimeMillis() - one);
                    }
                } else if (items.length() > 0) {
                    channel(app, row.getString("title"), items);
                }
            }
        } catch (JSONException | RuntimeException failed) {
            // A television with no home rows, or one that refuses them.
            Log.i("WittyMediaClient", "No rows on the home screen: " + failed.getMessage());
        }
    }

    private static void clear(Context app) {
        app.getContentResolver().delete(TvContract.Channels.CONTENT_URI, null, null);
        app.getContentResolver().delete(TvContract.WatchNextPrograms.CONTENT_URI, null, null);
    }

    private static ContentValues shared(JSONObject item) throws JSONException {
        ContentValues values = new ContentValues();
        values.put(TvContract.PreviewPrograms.COLUMN_TYPE, TvContract.PreviewPrograms.TYPE_MOVIE);
        values.put(TvContract.PreviewPrograms.COLUMN_TITLE, item.getString("title"));
        values.put(TvContract.PreviewPrograms.COLUMN_SHORT_DESCRIPTION, item.getString("line"));
        if (!item.getString("picture").isEmpty()) {
            values.put(TvContract.PreviewPrograms.COLUMN_POSTER_ART_URI, ShelfPictures.AT + item.getString("picture"));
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

    private static void next(Context app, JSONObject item, long when) throws JSONException {
        ContentValues values = shared(item);
        values.put(TvContract.WatchNextPrograms.COLUMN_WATCH_NEXT_TYPE,
                TvContract.WatchNextPrograms.WATCH_NEXT_TYPE_CONTINUE);
        values.put(TvContract.WatchNextPrograms.COLUMN_LAST_ENGAGEMENT_TIME_UTC_MILLIS, when);
        values.put(TvContract.WatchNextPrograms.COLUMN_LAST_PLAYBACK_POSITION_MILLIS, (int) item.getLong("positionMs"));
        app.getContentResolver().insert(TvContract.WatchNextPrograms.CONTENT_URI, values);
    }

    private static void channel(Context app, String name, JSONArray items) throws JSONException {
        ContentValues values = new ContentValues();
        values.put(TvContract.Channels.COLUMN_TYPE, TvContract.Channels.TYPE_PREVIEW);
        values.put(TvContract.Channels.COLUMN_DISPLAY_NAME, name);
        values.put(TvContract.Channels.COLUMN_APP_LINK_INTENT_URI,
                new Intent(Intent.ACTION_MAIN).setPackage(app.getPackageName()).toUri(Intent.URI_INTENT_SCHEME));
        Uri made = app.getContentResolver().insert(TvContract.Channels.CONTENT_URI, values);
        if (made == null) {
            return;
        }
        long channel = ContentUris.parseId(made);
        // The first channel of an app shows without anyone asking; the person can hide it.
        TvContract.requestChannelBrowsable(app, channel);
        for (int one = 0; one < items.length(); one++) {
            ContentValues program = shared(items.getJSONObject(one));
            program.put(TvContract.PreviewPrograms.COLUMN_CHANNEL_ID, channel);
            program.put(TvContract.PreviewPrograms.COLUMN_WEIGHT, items.length() - one);
            app.getContentResolver().insert(TvContract.PreviewPrograms.CONTENT_URI, program);
        }
    }
}
