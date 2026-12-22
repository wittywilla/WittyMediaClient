package com.wittywilla.wittymediaclient.next;

import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;

import java.security.GeneralSecurityException;
import java.security.KeyStore;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** Seals the sign-ins' secrets with a key of the system's own store, which never leaves it and dies with the app. */
final class Keeper {
    private static final String STORE = "AndroidKeyStore";
    private static final String NAME = "sign-ins";
    private static final int NONCE = 12;

    private static SecretKey key(boolean make) throws GeneralSecurityException, java.io.IOException {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        SecretKey there = (SecretKey) store.getKey(NAME, null);
        if (there != null || !make) {
            return there;
        }
        KeyGenerator maker = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
        maker.init(new KeyGenParameterSpec.Builder(
                NAME, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return maker.generateKey();
    }

    /** The nonce and what is sealed for this server, or null when the store wouldn't. */
    static synchronized byte[] seal(byte[] secret, byte[] server) {
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key(true));
            cipher.updateAAD(server);
            byte[] sealed = cipher.doFinal(secret);
            byte[] nonce = cipher.getIV();
            if (nonce.length != NONCE) {
                return null;
            }
            byte[] all = java.util.Arrays.copyOf(nonce, NONCE + sealed.length);
            System.arraycopy(sealed, 0, all, NONCE, sealed.length);
            return all;
        } catch (GeneralSecurityException | java.io.IOException | RuntimeException failed) {
            return null;
        }
    }

    /** What was sealed for this server, or null when it is another's, was changed, or the key is gone. */
    static synchronized byte[] unseal(byte[] all, byte[] server) {
        try {
            SecretKey key = key(false);
            if (key == null || all.length <= NONCE) {
                return null;
            }
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, all, 0, NONCE));
            cipher.updateAAD(server);
            return cipher.doFinal(all, NONCE, all.length - NONCE);
        } catch (GeneralSecurityException | java.io.IOException | RuntimeException failed) {
            return null;
        }
    }

    private Keeper() {
    }
}
