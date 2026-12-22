package com.wittywilla.wittymediaclient.next;

import android.app.Activity;
import android.app.DownloadManager;
import android.content.Context;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.DownloadListener;
import android.webkit.JavascriptInterface;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.HashMap;
import java.util.Map;

/**
 * A module's own view, in Android System WebView, as a child of the activity's content: the same page, bridge,
 * content rules and lockdown as the other systems' web views (WittyMediaSDK's witty-webview). Rust calls the static methods on
 * its own thread; every one of them hands its work to the interface thread. What the web view says goes to Rust through
 * {@link #heard}, and the files of the page and of the view are asked of Rust through {@link #serve}, on the web view's
 * own threads.
 *
 * Nothing leaves the two names the page and the view are served from: every other request is refused, a window is
 * never opened, nothing is downloaded, and no permission is given.
 */
public final class Views {
    private static final String HOSTS[] = {"http://witty-host.app/", "http://witty-view.app/"};
    private static final Map<String, WebView> OPEN = new HashMap<>();

    private Views() {}

    /** Asks the person for a picture: {@link PickImage} tells Rust what came. */
    public static void pickImage(Activity activity) {
        activity.runOnUiThread(() -> activity.startActivity(new android.content.Intent(activity, PickImage.class)));
    }

    /** Asks the person for a theme's file, no larger than {@code most}: {@link PickImage} tells Rust what came. */
    public static void pickTheme(Activity activity, int most) {
        activity.runOnUiThread(() -> activity.startActivity(
                new android.content.Intent(activity, PickImage.class).putExtra(PickImage.THEME, most)));
    }

    /** Turns the camera that reads a QR code on or off: {@link QrCamera} tells Rust what happens. */
    public static void camera(Activity activity, boolean on) {
        QrCamera.turn(activity, on);
    }

    public static byte[] seal(byte[] secret, byte[] server) {
        return Keeper.seal(secret, server);
    }

    public static byte[] unseal(byte[] sealed, byte[] server) {
        return Keeper.unseal(sealed, server);
    }

    /** Asks for leave to show notifications, on the versions of Android that want it asked for. */
    public static void askToNotify(Activity activity) {
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            String wanted = "android.permission.POST_NOTIFICATIONS";
            activity.runOnUiThread(() -> activity.requestPermissions(new String[] {wanted}, 2));
        }
    }

    /** Shows what is new. The system leaves it out when it was told to. A press on it opens the app. */
    public static void notify(Activity activity, String title, String body, String link) {
        android.app.NotificationManager all =
                (android.app.NotificationManager) activity.getSystemService(Context.NOTIFICATION_SERVICE);
        android.app.Notification.Builder one;
        if (android.os.Build.VERSION.SDK_INT >= 26) {
            all.createNotificationChannel(new android.app.NotificationChannel(
                    "news", "What is new", android.app.NotificationManager.IMPORTANCE_DEFAULT));
            one = new android.app.Notification.Builder(activity, "news");
        } else {
            one = new android.app.Notification.Builder(activity);
        }
        android.content.Intent open = new android.content.Intent(activity, activity.getClass())
                .addFlags(android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP);
        // The window reads it as it does any other link. Each has its own, or the system would give all of them the last.
        if (!link.isEmpty()) {
            open.setAction(android.content.Intent.ACTION_VIEW).setData(android.net.Uri.parse(link));
        }
        one.setContentTitle(title)
                .setContentText(body)
                .setSmallIcon(android.R.drawable.ic_popup_reminder)
                .setAutoCancel(true)
                .setContentIntent(android.app.PendingIntent.getActivity(
                        activity, 0, open, android.app.PendingIntent.FLAG_IMMUTABLE));
        all.notify((title + body).hashCode(), one.build());
    }

    /** What the page says, as the bridge's text. {@code id} is the view's number in Rust. */
    public static native void heard(long id, String message);

    /**
     * What a request for a file of the page ({@code shell}) or of the view is answered with: the status, a line for
     * each header, an empty line, and the body.
     */
    public static native byte[] serve(long id, boolean shell, String path);

    /** The person pressed Back, or Escape, and the page didn't see it. */
    public static native void back(long id);

    /** Back, and a controller's B. */
    private static boolean isBack(KeyEvent event) {
        return event.getKeyCode() == KeyEvent.KEYCODE_BACK || event.getKeyCode() == KeyEvent.KEYCODE_BUTTON_B;
    }

    /** A controller's A is the remote's OK to a page. */
    private static KeyEvent chosen(KeyEvent event) {
        if (event.getKeyCode() != KeyEvent.KEYCODE_BUTTON_A) return event;
        return new KeyEvent(event.getAction(), KeyEvent.KEYCODE_DPAD_CENTER);
    }

    public static void open(final Activity activity, final String key, final long id, final String url, final int background) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                close(key);
                WebView web = new WebView(activity) {
                    @Override
                    public boolean dispatchKeyEvent(KeyEvent event) {
                        if (isBack(event)) {
                            if (event.getAction() == KeyEvent.ACTION_UP) back(id);
                            return true;
                        }
                        return super.dispatchKeyEvent(chosen(event));
                    }
                };
                WebSettings settings = web.getSettings();
                settings.setJavaScriptEnabled(true);
                settings.setDomStorageEnabled(false);
                settings.setAllowFileAccess(false);
                settings.setAllowContentAccess(false);
                settings.setAllowFileAccessFromFileURLs(false);
                settings.setAllowUniversalAccessFromFileURLs(false);
                settings.setGeolocationEnabled(false);
                settings.setSupportMultipleWindows(false);
                settings.setJavaScriptCanOpenWindowsAutomatically(false);
                settings.setMediaPlaybackRequiresUserGesture(false);
                settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
                settings.setCacheMode(WebSettings.LOAD_NO_CACHE);
                web.setBackgroundColor(background);
                web.setVisibility(View.GONE);
                web.setFocusable(true);
                web.setFocusableInTouchMode(true);
                // The page's own name for how it reaches the app (window.ipc.postMessage).
                web.addJavascriptInterface(new Object() {
                    @JavascriptInterface
                    public void postMessage(String message) {
                        heard(id, message);
                    }
                }, "ipc");
                web.setWebChromeClient(new WebChromeClient());
                web.setWebViewClient(new WebViewClient() {
                    @Override
                    public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                        String address = request.getUrl().toString();
                        for (int which = 0; which < HOSTS.length; which++) {
                            if (address.startsWith(HOSTS[which])) {
                                String path = request.getUrl().getPath();
                                return answer(serve(id, which == 0, path == null ? "/" : path));
                            }
                        }
                        // Anything else the page asks for itself (the server's pictures and media come by signed
                        // addresses the view's content rules name) is for the web view to fetch.
                        return null;
                    }

                    @Override
                    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                        String address = request.getUrl().toString();
                        return !(address.startsWith(HOSTS[0]) || address.startsWith(HOSTS[1]));
                    }
                });
                OPEN.put(key, web);
                activity.addContentView(web, new FrameLayout.LayoutParams(1, 1));
                web.loadUrl(url);
            }
        });
    }

    /** Parses what {@link #serve} answered: the status, the headers and the body. */
    private static WebResourceResponse answer(byte[] bytes) {
        if (bytes == null) return new WebResourceResponse("text/plain", "utf-8", 500, "Failed", new HashMap<String, String>(), new ByteArrayInputStream(new byte[0]));
        int at = 0;
        int status = 500;
        Map<String, String> headers = new HashMap<>();
        String type = "application/octet-stream";
        boolean first = true;
        while (at < bytes.length) {
            int end = at;
            while (end < bytes.length && bytes[end] != '\n') end++;
            String line = new String(bytes, at, end - at, java.nio.charset.StandardCharsets.UTF_8);
            at = Math.min(end + 1, bytes.length);
            if (line.isEmpty()) break;
            if (first) {
                try { status = Integer.parseInt(line.trim()); } catch (NumberFormatException e) { status = 500; }
                first = false;
            } else {
                int colon = line.indexOf(':');
                if (colon > 0) {
                    String name = line.substring(0, colon).trim();
                    String value = line.substring(colon + 1).trim();
                    if (name.equalsIgnoreCase("content-type")) type = value;
                    else headers.put(name, value);
                }
            }
        }
        String mime = type.split(";")[0].trim();
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        body.write(bytes, at, bytes.length - at);
        String reason = status == 200 ? "OK" : status == 404 ? "Not Found" : "Error";
        return new WebResourceResponse(mime, "utf-8", status, reason, headers, new ByteArrayInputStream(body.toByteArray()));
    }

    /** Puts the view where the app says, in points (the system's density-independent pixels) from the window's top left corner. */
    public static void place(final Activity activity, final String key, final float x, final float y, final float width, final float height) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView web = OPEN.get(key);
                if (web == null) return;
                float density = activity.getResources().getDisplayMetrics().density;
                FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(
                    Math.max(Math.round(width * density), 1), Math.max(Math.round(height * density), 1));
                params.leftMargin = Math.round(x * density);
                params.topMargin = Math.round(y * density);
                web.setLayoutParams(params);
            }
        });
    }

    public static void show(final Activity activity, final String key, final boolean visible) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView web = OPEN.get(key);
                if (web != null) web.setVisibility(visible ? View.VISIBLE : View.GONE);
            }
        });
    }

    /** Runs a script in the page that holds the view. */
    public static void run(final Activity activity, final String key, final String script) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView web = OPEN.get(key);
                if (web != null) web.evaluateJavascript(script, null);
            }
        });
    }

    /** Keys go into the view, or back to the app's own surface. */
    public static void focus(final Activity activity, final String key, final boolean into) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView web = OPEN.get(key);
                if (web == null) return;
                if (into) {
                    web.requestFocus();
                } else {
                    web.clearFocus();
                    View root = activity.getWindow().getDecorView();
                    root.requestFocus();
                }
            }
        });
    }

    /**
     * A page of the server itself (a game, a player): it carries the sign-in as a header on its first request, it can't
     * leave the server, and a file it offers for saving goes to the system's download manager.
     */
    public static void openPage(final Activity activity, final String key, final long id, final String url,
                                final String bearer, final String origin, final int background,
                                final String script) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                close(key);
                WebView web = new WebView(activity) {
                    @Override
                    public boolean dispatchKeyEvent(KeyEvent event) {
                        // Back leaves a page of the server only at its first screen.
                        if (isBack(event)) {
                            if (event.getAction() == KeyEvent.ACTION_UP) {
                                if (canGoBack()) goBack();
                                else back(id);
                            }
                            return true;
                        }
                        return super.dispatchKeyEvent(chosen(event));
                    }
                };
                WebSettings settings = web.getSettings();
                settings.setJavaScriptEnabled(true);
                settings.setDomStorageEnabled(true);
                settings.setAllowFileAccess(false);
                settings.setAllowContentAccess(false);
                settings.setSupportMultipleWindows(false);
                settings.setJavaScriptCanOpenWindowsAutomatically(false);
                settings.setMediaPlaybackRequiresUserGesture(false);
                web.setBackgroundColor(background);
                web.setVisibility(View.GONE);
                web.setFocusable(true);
                web.setFocusableInTouchMode(true);
                // What the page says of focus and going back, which Rust believes only with the script's own number.
                web.addJavascriptInterface(new Object() {
                    @JavascriptInterface
                    public void postMessage(String message) {
                        heard(id, message);
                    }
                }, "ipc");
                web.setWebChromeClient(new WebChromeClient());
                web.setWebViewClient(new WebViewClient() {
                    @Override
                    public void onPageFinished(WebView view, String address) {
                        view.evaluateJavascript(script, null);
                    }

                    @Override
                    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                        String address = request.getUrl().toString();
                        return !(address.equals(origin) || address.startsWith(origin + "/"));
                    }
                });
                web.setDownloadListener(new DownloadListener() {
                    @Override
                    public void onDownloadStart(String address, String agent, String disposition, String type, long length) {
                        if (!(address.equals(origin) || address.startsWith(origin + "/"))) return;
                        // Before Android 10 writing to Downloads is asked for; without it nothing is saved.
                        String storage = "android.permission.WRITE_EXTERNAL_STORAGE";
                        if (Build.VERSION.SDK_INT < 29 && activity.checkSelfPermission(storage) != PackageManager.PERMISSION_GRANTED) {
                            activity.requestPermissions(new String[] {storage}, 4);
                            return;
                        }
                        String name = android.webkit.URLUtil.guessFileName(address, disposition, type);
                        DownloadManager.Request request = new DownloadManager.Request(Uri.parse(address));
                        request.addRequestHeader("Authorization", "Bearer " + bearer);
                        request.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
                        request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name);
                        ((DownloadManager) activity.getSystemService(Context.DOWNLOAD_SERVICE)).enqueue(request);
                    }
                });
                OPEN.put(key, web);
                activity.addContentView(web, new FrameLayout.LayoutParams(1, 1));
                Map<String, String> headers = new HashMap<>();
                headers.put("Authorization", "Bearer " + bearer);
                web.loadUrl(url, headers);
            }
        });
    }

    public static void close(final String key) {
        WebView web = OPEN.remove(key);
        if (web == null) return;
        web.stopLoading();
        if (web.getParent() instanceof ViewGroup) ((ViewGroup) web.getParent()).removeView(web);
        web.destroy();
    }

    /** Gives a view another name, closing one that has it. */
    public static void rename(final Activity activity, final String from, final String to) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                close(to);
                WebView web = OPEN.remove(from);
                if (web != null) OPEN.put(to, web);
            }
        });
    }

    /** {@link #close}, from any thread. */
    public static void closeOn(final Activity activity, final String key) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                close(key);
            }
        });
    }
}
