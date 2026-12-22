package com.wittywilla.wittymediaclient.next;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.SystemClock;

import java.nio.ByteBuffer;
import java.util.Collections;

/** The camera that reads a QR code: the brightness of a few frames a second, for Rust to look at. */
final class QrCamera {
    /** What the answer to the question for the camera is known by. */
    static final int ASKED = 7;
    private static final int ON = 0;
    private static final int DENIED = 1;
    private static final int MISSING = 2;
    private static final long EVERY = 150;

    /** Everything but asking happens on this thread, so nothing here is reached from two. */
    private static Handler own;
    private static boolean wanted;
    private static CameraDevice camera;
    private static ImageReader reader;
    private static long last;

    static native void said(int what);

    static native void frame(int width, int height, byte[] luma);

    static void turn(Activity activity, boolean on) {
        if (on && activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            activity.runOnUiThread(() -> activity.requestPermissions(new String[] {Manifest.permission.CAMERA}, ASKED));
            return;
        }
        handler().post(() -> {
            wanted = on;
            if (on) {
                open(activity.getApplicationContext());
            } else {
                close();
            }
        });
    }

    /** The person answered. */
    static void answered(Activity activity, boolean yes) {
        if (yes) {
            turn(activity, true);
        } else {
            said(DENIED);
        }
    }

    private static synchronized Handler handler() {
        if (own == null) {
            HandlerThread thread = new HandlerThread("witty-camera");
            thread.start();
            own = new Handler(thread.getLooper());
        }
        return own;
    }

    private static void close() {
        if (camera != null) {
            camera.close();
            camera = null;
        }
        if (reader != null) {
            reader.close();
            reader = null;
        }
    }

    private static void failed() {
        close();
        if (wanted) {
            said(MISSING);
        }
    }

    /** The one on the back, or whichever there is. */
    private static String choose(CameraManager all) throws CameraAccessException {
        String any = null;
        for (String id : all.getCameraIdList()) {
            Integer facing = all.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING);
            if (facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) {
                return id;
            }
            any = any == null ? id : any;
        }
        return any;
    }

    private static void open(Context context) {
        if (camera != null) {
            return;
        }
        try {
            CameraManager all = (CameraManager) context.getSystemService(Context.CAMERA_SERVICE);
            String id = choose(all);
            if (id == null) {
                failed();
                return;
            }
            reader = ImageReader.newInstance(1280, 720, ImageFormat.YUV_420_888, 2);
            reader.setOnImageAvailableListener(QrCamera::read, handler());
            all.openCamera(id, new CameraDevice.StateCallback() {
                @Override
                public void onOpened(CameraDevice opened) {
                    camera = opened;
                    if (wanted && reader != null) {
                        begin(opened);
                    } else {
                        close();
                    }
                }

                @Override
                public void onDisconnected(CameraDevice gone) {
                    gone.close();
                    failed();
                }

                @Override
                public void onError(CameraDevice gone, int error) {
                    gone.close();
                    failed();
                }
            }, handler());
        } catch (CameraAccessException | RuntimeException refused) {
            failed();
        }
    }

    // The way that works on every version the app runs on.
    @SuppressWarnings("deprecation")
    private static void begin(CameraDevice opened) {
        try {
            CaptureRequest.Builder ask = opened.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
            ask.addTarget(reader.getSurface());
            ask.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
            opened.createCaptureSession(Collections.singletonList(reader.getSurface()),
                    new CameraCaptureSession.StateCallback() {
                        @Override
                        public void onConfigured(CameraCaptureSession session) {
                            try {
                                session.setRepeatingRequest(ask.build(), null, handler());
                                said(ON);
                            } catch (CameraAccessException | RuntimeException refused) {
                                failed();
                            }
                        }

                        @Override
                        public void onConfigureFailed(CameraCaptureSession session) {
                            failed();
                        }
                    }, handler());
        } catch (CameraAccessException | RuntimeException refused) {
            failed();
        }
    }

    private static void read(ImageReader from) {
        try (Image image = from.acquireLatestImage()) {
            if (image == null || SystemClock.elapsedRealtime() - last < EVERY) {
                return;
            }
            last = SystemClock.elapsedRealtime();
            int width = image.getWidth();
            int height = image.getHeight();
            Image.Plane plane = image.getPlanes()[0];
            ByteBuffer bytes = plane.getBuffer();
            byte[] luma = new byte[width * height];
            for (int line = 0; line < height; line++) {
                bytes.position(line * plane.getRowStride());
                bytes.get(luma, line * width, width);
            }
            frame(width, height, luma);
        } catch (RuntimeException closed) {
            // It was turned off while a frame was on its way.
        }
    }

    private QrCamera() {
    }
}
