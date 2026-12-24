package com.wittywilla.wittymediaclient.next;

import android.app.BroadcastOptions;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ResolveInfo;
import android.os.Binder;
import android.os.Build;
import android.os.IBinder;
import android.util.Base64;
import android.util.Log;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyPairGenerator;
import java.security.SecureRandom;
import java.security.interfaces.ECPublicKey;
import java.security.spec.ECGenParameterSpec;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * UnifiedPush (specification AND_3): another app on the device, one the person chose to install, wakes this one when a
 * server has something new, with none of Google's services. A message is only a knock: what is new is then asked of
 * the servers themselves, so nothing of it is read here and no key to open it is kept. Everything is kept and done in
 * the notes process.
 */
public final class Push extends BroadcastReceiver {
    /** The app's own: register, where a distributor is installed. */
    private static final String REGISTER_HERE = "com.wittywilla.wittymediaclient.next.REGISTER_PUSH";
    private static final String TO = "org.unifiedpush.android.distributor.";
    private static final String FROM = "org.unifiedpush.android.connector.";
    /** What the Rust side reads to tell each server where to knock. */
    private static final String FILE = "push.json";

    static void plan(Context app) {
        app.sendBroadcast(new Intent(app, Push.class).setAction(REGISTER_HERE));
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        String action = intent.getAction();
        if (REGISTER_HERE.equals(action)) {
            register(context);
            return;
        }
        SharedPreferences kept = context.getSharedPreferences("push", Context.MODE_PRIVATE);
        // Only the distributor was told the token: anything without it is somebody else's.
        String token = kept.getString("token", null);
        if (action == null || token == null || !token.equals(intent.getStringExtra("token"))) {
            return;
        }
        switch (action) {
            case FROM + "NEW_ENDPOINT":
                ack(context, kept, intent);
                if (write(context, kept, intent.getStringExtra("endpoint"))) {
                    NotesJob.now(context, true);
                }
                break;
            case FROM + "MESSAGE":
                ack(context, kept, intent);
                NotesJob.now(context, false);
                break;
            case FROM + "UNREGISTERED":
            case FROM + "REGISTRATION_FAILED":
                // A failed or ended token is never used again; the next start registers afresh.
                kept.edit().clear().apply();
                new File(context.getFilesDir(), FILE).delete();
                break;
            default:
                break;
        }
    }

    private static void register(Context context) {
        if (!context.getSystemService(NotificationManager.class).areNotificationsEnabled()) {
            return;
        }
        SharedPreferences kept = context.getSharedPreferences("push", Context.MODE_PRIVATE);
        List<String> found = new ArrayList<>();
        for (ResolveInfo one : context.getPackageManager().queryBroadcastReceivers(new Intent(TO + "REGISTER"), 0)) {
            found.add(one.activityInfo.packageName);
        }
        if (found.isEmpty()) {
            return;
        }
        String distributor = kept.getString("distributor", null);
        String token = kept.getString("token", null);
        if (token == null || !found.contains(distributor)) {
            distributor = found.get(0);
            token = UUID.randomUUID().toString();
            kept.edit().putString("distributor", distributor).putString("token", token).apply();
        }
        Intent ask = new Intent(TO + "REGISTER").setPackage(distributor).putExtra("token", token)
                .putExtra("message", "New episodes, recordings and invites from your server");
        send(context, ask);
    }

    /** The distributor is told who sends: by the system from Android 14, by an empty pending intent before. */
    private static void send(Context context, Intent intent) {
        if (Build.VERSION.SDK_INT >= 34) {
            context.sendBroadcast(intent, null,
                    BroadcastOptions.makeBasic().setShareIdentityEnabled(true).toBundle());
        } else {
            intent.putExtra("pi", PendingIntent.getBroadcast(context, 0,
                    new Intent().setPackage("org.unifiedpush.dummy_app"), PendingIntent.FLAG_IMMUTABLE));
            context.sendBroadcast(intent);
        }
    }

    private static void ack(Context context, SharedPreferences kept, Intent from) {
        String id = from.getStringExtra("id");
        if (id != null) {
            context.sendBroadcast(new Intent(TO + "MESSAGE_ACK").setPackage(kept.getString("distributor", null))
                    .putExtra("token", kept.getString("token", null)).putExtra("id", id));
        }
    }

    /**
     * Keeps the address with a public key and a secret made for it: the server encrypts what it sends with them, as
     * Web Push asks (RFC 8291).
     */
    private static boolean write(Context context, SharedPreferences kept, String endpoint) {
        if (endpoint == null || !endpoint.startsWith("https://") || endpoint.indexOf('"') >= 0
                || endpoint.indexOf('\\') >= 0) {
            return false;
        }
        try {
            String key = kept.getString("p256dh", null);
            String auth = kept.getString("auth", null);
            if (key == null || auth == null) {
                KeyPairGenerator pair = KeyPairGenerator.getInstance("EC");
                pair.initialize(new ECGenParameterSpec("secp256r1"));
                ECPublicKey open = (ECPublicKey) pair.generateKeyPair().getPublic();
                byte[] point = new byte[65];
                point[0] = 4;
                put(open.getW().getAffineX(), point, 1);
                put(open.getW().getAffineY(), point, 33);
                byte[] secret = new byte[16];
                new SecureRandom().nextBytes(secret);
                key = text(point);
                auth = text(secret);
                kept.edit().putString("p256dh", key).putString("auth", auth).apply();
            }
            String json = "{\"kind\":\"unified\",\"endpoint\":\"" + endpoint + "\",\"p256dh\":\"" + key
                    + "\",\"auth\":\"" + auth + "\"}";
            try (FileOutputStream out = context.openFileOutput(FILE, Context.MODE_PRIVATE)) {
                out.write(json.getBytes(StandardCharsets.UTF_8));
            }
            return true;
        } catch (GeneralSecurityException | IOException why) {
            Log.w("WittyMediaClient", "Push wasn't set up", why);
            return false;
        }
    }

    /** A coordinate of the key, as its 32 bytes. */
    private static void put(BigInteger value, byte[] into, int at) {
        byte[] bytes = value.toByteArray();
        int length = Math.min(bytes.length, 32);
        System.arraycopy(bytes, bytes.length - length, into, at + 32 - length, length);
    }

    private static String text(byte[] bytes) {
        return Base64.encodeToString(bytes, Base64.URL_SAFE | Base64.NO_PADDING | Base64.NO_WRAP);
    }

    /** A distributor binds this for a moment before a message, so the app counts as in front and may act. */
    public static final class Raise extends Service {
        @Override
        public IBinder onBind(Intent intent) {
            return new Binder();
        }
    }
}
