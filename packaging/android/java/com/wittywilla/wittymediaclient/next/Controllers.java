package com.wittywilla.wittymediaclient.next;

import android.graphics.Color;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.hardware.lights.Light;
import android.hardware.lights.LightState;
import android.hardware.lights.LightsManager;
import android.hardware.lights.LightsRequest;
import android.os.Build;
import android.os.CombinedVibration;
import android.os.Handler;
import android.os.Looper;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.view.InputDevice;
import java.util.HashMap;
import java.util.Map;

/** What a game does with a controller besides its buttons: two motors, its light and how it is moved. */
public final class Controllers implements SensorEventListener {
    private static final float G = SensorManager.GRAVITY_EARTH;
    private static final Map<Integer, Controllers> MOVING = new HashMap<>();
    /** A light stays as asked only while its session is open. */
    private static final Map<Integer, LightsManager.LightsSession> LIT = new HashMap<>();

    /** Acceleration in g, then turning in degrees a second. */
    private final float[] now = new float[6];
    private final SensorManager manager;

    private Controllers(SensorManager manager) {
        this.manager = manager;
    }

    /** The heavy motor and the light one, 0 to 1. */
    public static void rumble(int id, float strong, float weak, int ms) {
        InputDevice device = InputDevice.getDevice(id);
        if (device == null) return;
        if (Build.VERSION.SDK_INT >= 31) {
            VibratorManager motors = device.getVibratorManager();
            int[] ids = motors.getVibratorIds();
            if (ids.length >= 2) {
                float[] each = {strong, weak};
                boolean any = false;
                CombinedVibration.ParallelCombination both = CombinedVibration.startParallel();
                for (int at = 0; at < 2; at++) {
                    int amplitude = Math.round(Math.max(0, Math.min(1, each[at])) * 255);
                    if (amplitude > 0 && ms > 0) {
                        both.addVibrator(ids[at], VibrationEffect.createOneShot(ms, amplitude));
                        any = true;
                    }
                }
                if (any) motors.vibrate(both.combine());
                else motors.cancel();
                return;
            }
        }
        // One motor, or an older Android: the stronger of the two.
        Vibrator motor = device.getVibrator();
        if (!motor.hasVibrator()) return;
        int amplitude = Math.round(Math.max(0, Math.min(1, Math.max(strong, weak))) * 255);
        if (amplitude == 0 || ms <= 0) motor.cancel();
        else motor.vibrate(VibrationEffect.createOneShot(ms, amplitude));
    }

    /** Lights a controller's coloured light, white by the share asked; 0 puts it out. */
    public static synchronized void light(int id, float share) {
        InputDevice device = InputDevice.getDevice(id);
        if (device == null || Build.VERSION.SDK_INT < 31) return;
        LightsManager lights = device.getLightsManager();
        for (Light light : lights.getLights()) {
            if (!light.hasRgbControl()) continue;
            LightsManager.LightsSession session = LIT.get(id);
            if (session == null) {
                session = lights.openSession();
                LIT.put(id, session);
            }
            int level = Math.round(Math.max(0, Math.min(1, share)) * 255);
            LightState state = new LightState.Builder().setColor(Color.rgb(level, level, level)).build();
            session.requestLights(new LightsRequest.Builder().addLight(light, state).build());
        }
    }

    /** How a controller is moved, or null when it can't say. The first question starts its sensors. */
    public static synchronized float[] motion(int id) {
        Controllers reading = MOVING.get(id);
        if (reading == null) {
            InputDevice device = InputDevice.getDevice(id);
            if (device == null || Build.VERSION.SDK_INT < 31) return null;
            SensorManager manager = device.getSensorManager();
            Sensor accel = manager.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
            Sensor gyro = manager.getDefaultSensor(Sensor.TYPE_GYROSCOPE);
            if (accel == null && gyro == null) return null;
            reading = new Controllers(manager);
            Handler main = new Handler(Looper.getMainLooper());
            if (accel != null) manager.registerListener(reading, accel, SensorManager.SENSOR_DELAY_GAME, main);
            if (gyro != null) manager.registerListener(reading, gyro, SensorManager.SENSOR_DELAY_GAME, main);
            MOVING.put(id, reading);
        }
        synchronized (reading.now) {
            return reading.now.clone();
        }
    }

    /** Stops every controller's sensors: they cost its battery. */
    public static synchronized void rest() {
        for (Controllers reading : MOVING.values()) reading.manager.unregisterListener(reading);
        MOVING.clear();
    }

    @Override
    public void onSensorChanged(SensorEvent event) {
        boolean accel = event.sensor.getType() == Sensor.TYPE_ACCELEROMETER;
        float by = accel ? 1 / G : (float) (180 / Math.PI);
        synchronized (now) {
            for (int axis = 0; axis < 3; axis++) now[(accel ? 0 : 3) + axis] = event.values[axis] * by;
        }
    }

    @Override
    public void onAccuracyChanged(Sensor sensor, int accuracy) {}
}
