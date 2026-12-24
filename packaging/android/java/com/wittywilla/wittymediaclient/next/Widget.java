package com.wittywilla.wittymediaclient.next;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.view.View;
import android.widget.RemoteViews;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The home screen's "Continue watching": up to three titles somebody is in the middle of, from the same rows a
 * television gets, each a link back into the app. It asks no server itself: what the app last heard is what it shows,
 * and signing out empties it.
 */
public final class Widget extends AppWidgetProvider {
    private static final String FILE = "widget.json";
    private static final int[] LINES = {R.id.first, R.id.second, R.id.third};

    /** The newest rows (Playing.java). Not on the UI thread. */
    static synchronized void put(Context app, String rows) {
        try (FileOutputStream out = app.openFileOutput(FILE, Context.MODE_PRIVATE)) {
            out.write(rows.getBytes(StandardCharsets.UTF_8));
        } catch (IOException full) {
            return;
        }
        AppWidgetManager widgets = app.getSystemService(AppWidgetManager.class);
        if (widgets != null) {
            int[] ids = widgets.getAppWidgetIds(new ComponentName(app, Widget.class));
            if (ids.length > 0) {
                widgets.updateAppWidget(ids, drawn(app));
            }
        }
    }

    @Override
    public void onUpdate(Context context, AppWidgetManager widgets, int[] ids) {
        widgets.updateAppWidget(ids, drawn(context));
    }

    private static RemoteViews drawn(Context app) {
        RemoteViews views = new RemoteViews(app.getPackageName(), R.layout.widget);
        JSONArray items = new JSONArray();
        try {
            JSONArray rows = new JSONArray(new String(
                    Files.readAllBytes(new File(app.getFilesDir(), FILE).toPath()), StandardCharsets.UTF_8));
            for (int at = 0; at < rows.length(); at++) {
                JSONObject row = rows.getJSONObject(at);
                if ("continue".equals(row.getString("kind"))) {
                    items = row.getJSONArray("items");
                }
            }
        } catch (IOException | JSONException none) {
            // Nothing heard yet.
        }
        int shown = 0;
        for (int at = 0; at < LINES.length; at++) {
            JSONObject item = items.optJSONObject(at);
            views.setViewVisibility(LINES[at], item == null ? View.GONE : View.VISIBLE);
            if (item != null) {
                views.setTextViewText(LINES[at], item.optString("title"));
                views.setOnClickPendingIntent(LINES[at], open(app, item.optString("link"), at + 1));
                shown++;
            }
        }
        views.setViewVisibility(R.id.none, shown == 0 ? View.VISIBLE : View.GONE);
        views.setOnClickPendingIntent(R.id.all, open(app, "", 0));
        return views;
    }

    private static PendingIntent open(Context app, String link, int which) {
        Intent open = new Intent(app, Main.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        if (!link.isEmpty()) {
            open.setAction(Intent.ACTION_VIEW).setData(Uri.parse(link));
        }
        return PendingIntent.getActivity(app, which, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }
}
