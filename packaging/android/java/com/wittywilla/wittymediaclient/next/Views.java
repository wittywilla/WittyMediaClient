package com.wittywilla.wittymediaclient.next;

import android.app.Activity;
import android.app.DownloadManager;
import android.app.Fragment;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.util.Log;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.webkit.DownloadListener;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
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
 * A module's own view, in Android System WebView, in a small window of its own over the activity's: the app draws the
 * activity's window itself and takes its touches and keys, so a view in it would be neither seen nor pressed. The same page, bridge,
 * content rules and lockdown as the other systems' web views (WittyMediaSDK's witty-webview). Rust calls the static methods on
 * its own thread; every one of them hands its work to the interface thread. What the web view says goes to Rust through
 * {@link #heard}, and the files of the page and of the view are asked of Rust through {@link #serve}, on the web view's
 * own threads.
 *
 * Nothing leaves the two names the page and the view are served from: every other request is refused, a window is
 * never opened, nothing is downloaded, and no permission is given. A page may ask for files, which the person picks
 * from the system's own chooser, and may show a video on the whole screen.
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
            // A download that is done belongs to the Downloads channel, so it can be switched off by itself.
            boolean fetched = android.net.Uri.decode(link).endsWith("/downloads");
            String id = fetched ? "n-downloads" : "news";
            all.createNotificationChannel(new android.app.NotificationChannel(
                    id, fetched ? "Downloads" : "What is new",
                    android.app.NotificationManager.IMPORTANCE_DEFAULT));
            one = new android.app.Notification.Builder(activity, id);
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
                .setSmallIcon(R.drawable.status_icon)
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
                web.setFocusable(true);
                web.setFocusableInTouchMode(true);
                // The page's own name for how it reaches the app (window.ipc.postMessage).
                web.addJavascriptInterface(new Object() {
                    @JavascriptInterface
                    public void postMessage(String message) {
                        heard(id, message);
                    }
                }, "ipc");
                web.setWebChromeClient(new Asks(activity));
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
                if (!hold(activity, web)) {
                    web.destroy();
                    return;
                }
                OPEN.put(key, web);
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
                Holder holder = (Holder) web.getParent();
                holder.at.width = Math.max(Math.round(width * density), 1);
                holder.at.height = Math.max(Math.round(height * density), 1);
                holder.at.x = Math.round(x * density);
                holder.at.y = Math.round(y * density);
                holder.update();
            }
        });
    }

    public static void show(final Activity activity, final String key, final boolean visible) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView web = OPEN.get(key);
                if (web == null) return;
                Holder holder = (Holder) web.getParent();
                holder.setVisibility(visible ? View.VISIBLE : View.GONE);
                if (!visible) holder.keys(false);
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
                ((Holder) web.getParent()).keys(into);
                if (into) web.requestFocus();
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
                web.setFocusable(true);
                web.setFocusableInTouchMode(true);
                // What the page says of focus and going back, which Rust believes only with the script's own number.
                web.addJavascriptInterface(new Object() {
                    @JavascriptInterface
                    public void postMessage(String message) {
                        heard(id, message);
                    }
                }, "ipc");
                web.setWebChromeClient(new Asks(activity));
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
                if (!hold(activity, web)) {
                    web.destroy();
                    return;
                }
                OPEN.put(key, web);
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
        if (web.getWebChromeClient() instanceof Asks) ((Asks) web.getWebChromeClient()).closed();
        Holder holder = (Holder) web.getParent();
        holder.gone();
        holder.removeView(web);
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

    /** Puts a web view in a window of its own, out of sight until {@link #show}. */
    private static boolean hold(Activity activity, WebView web) {
        Holder holder = new Holder(activity);
        holder.addView(web, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        holder.setVisibility(View.GONE);
        return holder.open();
    }

    /** A window over the activity's, where the app says. Its keys go to it only while it is asked to have them. */
    private static final class Holder extends FrameLayout {
        final WindowManager.LayoutParams at = new WindowManager.LayoutParams(
                1, 1, WindowManager.LayoutParams.TYPE_APPLICATION_PANEL,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                        | WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS
                        | WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
                PixelFormat.TRANSLUCENT);
        private final WindowManager windows;
        private boolean open;

        Holder(Activity activity) {
            super(activity);
            windows = activity.getWindowManager();
            at.gravity = Gravity.TOP | Gravity.LEFT;
            at.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE;
            if (Build.VERSION.SDK_INT >= 30) {
                at.setFitInsetsTypes(0);
                at.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
            } else if (Build.VERSION.SDK_INT >= 28) {
                at.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            }
        }

        boolean open() {
            try {
                windows.addView(this, at);
                open = true;
            } catch (WindowManager.BadTokenException closing) {
                Log.i("WittyMediaClient", "There is no window to show a page over: " + closing.getMessage());
            }
            return open;
        }

        void update() {
            if (open) windows.updateViewLayout(this, at);
        }

        void gone() {
            if (open) windows.removeViewImmediate(this);
            open = false;
        }

        void keys(boolean here) {
            int flags = here
                    ? at.flags & ~WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                    : at.flags | WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE;
            if (flags == at.flags) return;
            at.flags = flags;
            update();
        }

        /** A finger on the page is about to type or press there; one beside it, in the app. */
        @Override
        public boolean dispatchTouchEvent(MotionEvent event) {
            if (event.getActionMasked() == MotionEvent.ACTION_OUTSIDE) {
                keys(false);
                return false;
            }
            if (event.getActionMasked() == MotionEvent.ACTION_DOWN) keys(true);
            return super.dispatchTouchEvent(event);
        }

        /** The page is made shorter by what the keyboard covers of it, and brings its own field in sight. */
        @Override
        @SuppressWarnings("deprecation")
        public WindowInsets onApplyWindowInsets(WindowInsets insets) {
            int foot = Build.VERSION.SDK_INT >= 30
                    ? insets.getInsets(WindowInsets.Type.ime()).bottom
                    : insets.getSystemWindowInsetBottom() > insets.getStableInsetBottom()
                            ? insets.getSystemWindowInsetBottom() : 0;
            setPadding(0, 0, 0, foot);
            return insets.consumeSystemWindowInsets();
        }
    }

    /** What a page asks of the app around it: files to send, and the whole screen for a video. */
    private static final class Asks extends WebChromeClient {
        private final Activity activity;
        private Whole whole;

        Asks(Activity activity) {
            this.activity = activity;
        }

        @Override
        public boolean onShowFileChooser(WebView web, ValueCallback<Uri[]> answer, FileChooserParams wanted) {
            Chooser chooser = new Chooser();
            chooser.answer = answer;
            chooser.wanted = wanted;
            activity.getFragmentManager().beginTransaction().add(chooser, "witty-files").commitAllowingStateLoss();
            return true;
        }

        @Override
        public void onShowCustomView(View video, CustomViewCallback done) {
            if (whole != null && whole.open) {
                done.onCustomViewHidden();
                return;
            }
            whole = new Whole(activity, video, done);
            if (!whole.open()) {
                whole = null;
                done.onCustomViewHidden();
            }
        }

        @Override
        public void onHideCustomView() {
            closed();
        }

        /** The page has gone, or its video is small again. */
        void closed() {
            if (whole != null) whole.gone();
            whole = null;
        }

        /** Nothing, where the web view would show a big Play sign while a video loads. */
        @Override
        public Bitmap getDefaultVideoPoster() {
            return Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888);
        }
    }

    /** A page's video on the whole screen, over everything, until Back or the page's own button. */
    private static final class Whole extends FrameLayout {
        private final WindowManager windows;
        private final WebChromeClient.CustomViewCallback done;
        private boolean open;

        Whole(Activity activity, View video, WebChromeClient.CustomViewCallback done) {
            super(activity);
            this.done = done;
            windows = activity.getWindowManager();
            setBackgroundColor(Color.BLACK);
            setFocusableInTouchMode(true);
            addView(video, new FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        }

        @SuppressWarnings("deprecation")
        boolean open() {
            WindowManager.LayoutParams at = new WindowManager.LayoutParams(
                    WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT,
                    WindowManager.LayoutParams.TYPE_APPLICATION_SUB_PANEL,
                    WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                            | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS
                            | WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
                            | WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
                    PixelFormat.OPAQUE);
            if (Build.VERSION.SDK_INT >= 30) at.setFitInsetsTypes(0);
            if (Build.VERSION.SDK_INT >= 28) {
                at.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            }
            // Works on every version, and for this window only: the app's own bars are as they were once it closes.
            setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
            try {
                windows.addView(this, at);
                open = true;
                requestFocus();
            } catch (WindowManager.BadTokenException closing) {
                Log.i("WittyMediaClient", "There is no window for a page's video: " + closing.getMessage());
            }
            return open;
        }

        void gone() {
            if (!open) return;
            open = false;
            windows.removeViewImmediate(this);
            removeAllViews();
            done.onCustomViewHidden();
        }

        @Override
        public boolean dispatchKeyEvent(KeyEvent event) {
            if (isBack(event)) {
                if (event.getAction() == KeyEvent.ACTION_UP) post(this::gone);
                return true;
            }
            return super.dispatchKeyEvent(chosen(event));
        }
    }

    /**
     * Asks the system for the files a page wants. A fragment without a view, because only an activity and its fragments
     * are told what was chosen. Public, as the system makes it again by its name; one it made again has nobody to
     * answer, and goes.
     */
    @SuppressWarnings("deprecation")
    public static final class Chooser extends Fragment {
        private ValueCallback<Uri[]> answer;
        private WebChromeClient.FileChooserParams wanted;

        @Override
        public void onCreate(Bundle saved) {
            super.onCreate(saved);
            if (answer == null) {
                leave();
                return;
            }
            Intent choose = wanted.createIntent();
            if (wanted.getMode() == WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE) {
                choose.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            }
            String[] kinds = kinds(wanted.getAcceptTypes());
            if (kinds.length > 0) {
                choose.setType(kinds.length == 1 ? kinds[0] : "*/*");
                choose.putExtra(Intent.EXTRA_MIME_TYPES, kinds);
            } else {
                choose.setType("*/*");
            }
            try {
                startActivityForResult(choose, 1);
            } catch (ActivityNotFoundException none) {
                tell(null);
            }
        }

        /** The types a page takes, of which some are endings of names. None: any file, also when one isn't known. */
        private static String[] kinds(String[] accepted) {
            java.util.LinkedHashSet<String> kinds = new java.util.LinkedHashSet<>();
            for (String some : accepted) {
                for (String one : some.split(",")) {
                    String kind = one.trim().toLowerCase(java.util.Locale.ROOT);
                    if (kind.isEmpty()) continue;
                    if (kind.startsWith(".")) {
                        kind = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(kind.substring(1));
                    }
                    if (kind == null || kind.indexOf('/') < 0) return new String[0];
                    kinds.add(kind);
                }
            }
            return kinds.toArray(new String[0]);
        }

        @Override
        public void onActivityResult(int request, int result, Intent data) {
            java.util.LinkedHashSet<Uri> files = new java.util.LinkedHashSet<>();
            if (result == Activity.RESULT_OK && data != null) {
                ClipData several = data.getClipData();
                for (int i = 0; several != null && i < several.getItemCount(); i++) files.add(several.getItemAt(i).getUri());
                if (several == null || several.getItemCount() == 0) files.add(data.getData());
            }
            // Only what another app gave leave to read, never a path in this one's own folder.
            files.removeIf(file -> file == null || !"content".equals(file.getScheme()));
            tell(files.isEmpty() ? null : files.toArray(new Uri[0]));
        }

        /** The page has to hear something, or it never asks again. */
        private void tell(Uri[] files) {
            if (answer != null) answer.onReceiveValue(files);
            answer = null;
            leave();
        }

        private void leave() {
            getFragmentManager().beginTransaction().remove(this).commitAllowingStateLoss();
        }

        @Override
        public void onDestroy() {
            if (answer != null) answer.onReceiveValue(null);
            answer = null;
            super.onDestroy();
        }
    }
}
