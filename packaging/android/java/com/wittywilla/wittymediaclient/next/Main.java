package com.wittywilla.wittymediaclient.next;

import android.Manifest;
import android.app.NativeActivity;
import android.app.PictureInPictureParams;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.view.KeyEvent;
import java.util.ArrayList;

/** The app's window. It says which links it is opened with, and goes small when it is left with a film playing. */
public final class Main extends NativeActivity {
    private static final int MICROPHONE = 7;

    @Override
    protected void onCreate(Bundle saved) {
        // Java's own native methods are looked for in libraries Java loaded.
        System.loadLibrary("witty_client");
        super.onCreate(saved);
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

    private static void opened(Intent intent) {
        Uri link = intent == null || !Intent.ACTION_VIEW.equals(intent.getAction()) ? null : intent.getData();
        if (link != null) {
            Playing.opened(link.toString());
        }
    }

    @Override
    public void onRequestPermissionsResult(int asked, String[] what, int[] answers) {
        super.onRequestPermissionsResult(asked, what, answers);
        if (asked == QrCamera.ASKED) {
            boolean yes = answers.length > 0 && answers[0] == android.content.pm.PackageManager.PERMISSION_GRANTED;
            QrCamera.answered(this, yes);
        }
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
