package com.wittywilla.wittymediaclient.next;

import android.Manifest;
import android.app.SearchManager;
import android.content.ClipDescription;
import android.view.DragEvent;
import android.view.View;
import android.provider.MediaStore;
import android.app.NativeActivity;
import android.app.PictureInPictureParams;
import android.content.ContentResolver;
import android.content.Intent;
import android.database.Cursor;
import android.net.ConnectivityManager;
import android.net.Network;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.util.Log;
import android.view.KeyEvent;
import android.webkit.MimeTypeMap;
import java.io.IOException;
import java.util.ArrayList;

/** The app's window. It says which links it is opened with, and goes small when it is left with a film playing. */
public final class Main extends NativeActivity {
    private static final int MICROPHONE = 8;

    /** Another network, such as Wi-Fi after mobile data: what waited for it goes on. */
    private final ConnectivityManager.NetworkCallback network = new ConnectivityManager.NetworkCallback() {
        private boolean first = true;

        @Override
        public void onAvailable(Network now) {
            // The one the app started on is no news.
            if (!first) {
                Playing.heard("network", 0);
            }
            first = false;
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        // Java's own native methods are looked for in libraries Java loaded.
        System.loadLibrary("witty_client");
        // Before the library opens the list of downloads: a job that was carrying them on ends.
        FetchJob.stop(getApplicationContext());
        super.onCreate(saved);
        getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(network);
        NotesJob.plan(getApplicationContext());
        getWindow().getDecorView().setOnDragListener(this::dragged);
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

    /** A film or a song dragged onto the window from another app (split screen, a desktop's windows). */
    private boolean dragged(View window, DragEvent drag) {
        switch (drag.getAction()) {
            case DragEvent.ACTION_DRAG_STARTED:
                ClipDescription what = drag.getClipDescription();
                return what != null && (what.hasMimeType("video/*") || what.hasMimeType("audio/*")
                        || what.hasMimeType("application/*"));
            case DragEvent.ACTION_DROP:
                Uri file = drag.getClipData().getItemCount() == 0 ? null : drag.getClipData().getItemAt(0).getUri();
                if (file == null || !"content".equals(file.getScheme()) || requestDragAndDropPermissions(drag) == null) {
                    return false;
                }
                hand(file, getContentResolver().getType(file));
                return true;
            default:
                return true;
        }
    }

    private void opened(Intent intent) {
        // A film or a song another app shares: only one it lends out, never a path of its saying.
        if (intent != null && Intent.ACTION_SEND.equals(intent.getAction())) {
            Uri shared = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (shared != null && "content".equals(shared.getScheme())) {
                hand(shared, intent.getType());
            }
            return;
        }
        // "Play such a thing" or "search for it", said to the system's assistant or a remote: the app's search.
        String asked = intent == null ? null : intent.getAction();
        if (MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH.equals(asked) || Intent.ACTION_SEARCH.equals(asked)
                || "android.media.action.MEDIA_SEARCH".equals(asked)) {
            String words = intent.getStringExtra(SearchManager.QUERY);
            String route = words == null || words.trim().isEmpty() ? "/search" : "/search?q=" + Uri.encode(words.trim());
            Playing.opened("wittymedia://route/" + Uri.encode(route));
            return;
        }
        Uri link = intent == null || !Intent.ACTION_VIEW.equals(intent.getAction()) ? null : intent.getData();
        if (link == null) {
            return;
        }
        long notice = intent.getLongExtra(Notices.PRESSED, 0);
        if (notice != 0) {
            Notices.opened(this, notice);
        }
        String scheme = link.getScheme() == null ? "" : link.getScheme();
        if (scheme.equals("content") || scheme.equals("file")) {
            hand(link, intent.getType());
        } else if (!scheme.equals("handed")) {
            // "handed" is the app's own, made after a file was opened here.
            Playing.opened(link.toString());
        }
    }

    /** Opens another app's file while this one still may, and gives Rust the descriptor. */
    private void hand(Uri file, String type) {
        ContentResolver system = getContentResolver();
        new Thread(() -> {
            try {
                String name = null;
                try (Cursor about = system.query(file, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                    if (about != null && about.moveToFirst()) {
                        name = about.getString(0);
                    }
                } catch (RuntimeException unknown) {
                    // Not every provider says a name.
                }
                if (name == null) {
                    name = file.getLastPathSegment() == null ? "file" : file.getLastPathSegment();
                }
                String kind = type != null ? type : system.getType(file);
                String ending = kind == null ? null : MimeTypeMap.getSingleton().getExtensionFromMimeType(kind);
                if (name.lastIndexOf('.') < 0 && ending != null) {
                    name = name + "." + ending;
                }
                ParcelFileDescriptor open = system.openFileDescriptor(file, "r");
                if (open != null) {
                    Playing.handed(open.detachFd(), name);
                }
            } catch (IOException | RuntimeException refused) {
                Log.i("WittyMediaClient", "The file couldn't be opened: " + refused.getMessage());
            }
        }).start();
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

    /** Heard: 0 words so far, 1 the last of them, 2 stopped, 3 why it can't listen. */
    private static native void spoken(long kind, String words);

    private SpeechRecognizer recognizer;

    /** Whether there is a speech service and a microphone to use it with. Called from the app's own thread. */
    public boolean canListen() {
        return SpeechRecognizer.isRecognitionAvailable(this)
                && getPackageManager().hasSystemFeature(PackageManager.FEATURE_MICROPHONE);
    }

    /** Starts listening, asking for the microphone first if that wasn't given yet. */
    public void listen() {
        runOnUiThread(() -> {
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MICROPHONE);
                return;
            }
            hear();
        });
    }

    public void quiet() {
        runOnUiThread(() -> {
            if (recognizer != null) {
                recognizer.stopListening();
            }
        });
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] asked, int[] given) {
        super.onRequestPermissionsResult(request, asked, given);
        if (request == QrCamera.ASKED) {
            QrCamera.answered(this, given.length > 0 && given[0] == PackageManager.PERMISSION_GRANTED);
        }
        if (request != MICROPHONE) {
            return;
        }
        if (given.length > 0 && given[0] == PackageManager.PERMISSION_GRANTED) {
            hear();
        } else {
            spoken(3, "The microphone wasn't allowed. It can be allowed in the system's settings for this app.");
        }
    }

    private void hear() {
        forget();
        recognizer = SpeechRecognizer.createSpeechRecognizer(this);
        recognizer.setRecognitionListener(new RecognitionListener() {
            @Override
            public void onPartialResults(Bundle heard) {
                String words = first(heard);
                if (words != null) {
                    spoken(0, words);
                }
            }

            @Override
            public void onResults(Bundle heard) {
                String words = first(heard);
                if (words != null) {
                    spoken(1, words);
                }
                spoken(2, "");
                forget();
            }

            @Override
            public void onError(int error) {
                if (error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT) {
                    spoken(2, "");
                } else {
                    spoken(3, "The speech service couldn't listen (error " + error + ").");
                }
                forget();
            }

            @Override public void onReadyForSpeech(Bundle params) {}
            @Override public void onBeginningOfSpeech() {}
            @Override public void onRmsChanged(float level) {}
            @Override public void onBufferReceived(byte[] sound) {}
            @Override public void onEndOfSpeech() {}
            @Override public void onEvent(int type, Bundle params) {}
        });
        Intent ask = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
                .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_WEB_SEARCH)
                .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
        recognizer.startListening(ask);
    }

    private void forget() {
        if (recognizer != null) {
            recognizer.destroy();
            recognizer = null;
        }
    }

    private static String first(Bundle heard) {
        ArrayList<String> words = heard.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
        return words == null || words.isEmpty() ? null : words.get(0);
    }

    @Override
    protected void onDestroy() {
        forget();
        getSystemService(ConnectivityManager.class).unregisterNetworkCallback(network);
        // The window library doesn't end its loop when the activity goes, and super.onDestroy waits for that loop:
        // the app would freeze on its last picture. Nor can the loop be started again in this process, so the process
        // ends here (downloads and notices run in their own), and the next activity starts in a new one.
        android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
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
