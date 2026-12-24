package com.wittywilla.wittymediaclient.next;

import android.app.Activity;
import android.hardware.display.DisplayManager;
import android.media.AudioDeviceInfo;
import android.media.AudioManager;
import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.os.Build;
import android.util.Log;
import android.view.Display;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * What this device plays in hardware, what its screen shows and how many channels its sound goes out on, as Rust's
 * {@code device.rs} reads it. Each part that the system can't answer is left out.
 */
final class Caps {
    /** Pictures a decoder is asked about, the largest first. */
    private static final int[][] SIZES = {
        {7680, 4320}, {4096, 2160}, {3840, 2160}, {2560, 1440}, {1920, 1080}, {1280, 720}, {720, 576},
    };

    static String ask(Activity activity) {
        JSONObject said = new JSONObject();
        // A device's lists can throw on some firmware: what could be asked is still said.
        try {
            said.put("video", decoders());
        } catch (JSONException | RuntimeException problem) {
            Log.w("Caps", "The decoders couldn't be asked", problem);
        }
        try {
            screen(activity, said);
        } catch (JSONException | RuntimeException problem) {
            Log.w("Caps", "The screen couldn't be asked", problem);
        }
        try {
            said.put("channels", channels(activity));
        } catch (JSONException | RuntimeException problem) {
            Log.w("Caps", "The sound's way out couldn't be asked", problem);
        }
        return said.toString();
    }

    /** FFmpeg's name for a kind that the player hands to MediaCodec, or null. */
    private static String name(String type) {
        switch (type.toLowerCase(java.util.Locale.ROOT)) {
            case "video/avc":
                return "h264";
            case "video/hevc":
                return "hevc";
            case "video/av01":
                return "av1";
            case "video/x-vnd.on2.vp9":
                return "vp9";
            case "video/x-vnd.on2.vp8":
                return "vp8";
            case "video/mpeg2":
                return "mpeg2video";
            case "video/mp4v-es":
                return "mpeg4";
            default:
                return null;
        }
    }

    private static boolean hardware(MediaCodecInfo info) {
        if (Build.VERSION.SDK_INT >= 29) {
            return info.isHardwareAccelerated();
        }
        String codec = info.getName().toLowerCase(java.util.Locale.ROOT);
        return !codec.startsWith("omx.google.") && !codec.startsWith("c2.android.") && !codec.startsWith("omx.ffmpeg.");
    }

    /** For each codec with a hardware decoder: the largest picture, its frame rate, the level and the bits. */
    private static JSONArray decoders() throws JSONException {
        java.util.Map<String, JSONObject> found = new java.util.LinkedHashMap<>();
        for (MediaCodecInfo info : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) {
            if (info.isEncoder() || !hardware(info)) {
                continue;
            }
            for (String type : info.getSupportedTypes()) {
                String codec = name(type);
                if (codec == null) {
                    continue;
                }
                MediaCodecInfo.CodecCapabilities can = info.getCapabilitiesForType(type);
                MediaCodecInfo.VideoCapabilities video = can.getVideoCapabilities();
                if (video == null) {
                    continue;
                }
                JSONObject one = found.get(codec);
                if (one == null) {
                    one = new JSONObject().put("codec", codec).put("width", 0).put("height", 0).put("fps", 0)
                            .put("level", 0).put("tenBit", false);
                    found.put(codec, one);
                }
                for (int[] size : SIZES) {
                    if (!video.isSizeSupported(size[0], size[1])) {
                        continue;
                    }
                    long pixels = (long) size[0] * size[1];
                    long before = (long) one.getInt("width") * one.getInt("height");
                    int fps = (int) Math.ceil(video.getSupportedFrameRatesFor(size[0], size[1]).getUpper() - 0.01);
                    if (pixels > before || (pixels == before && fps > one.getInt("fps"))) {
                        one.put("width", size[0]).put("height", size[1]).put("fps", fps);
                    }
                    break;
                }
                for (MediaCodecInfo.CodecProfileLevel with : can.profileLevels) {
                    one.put("level", Math.max(one.getInt("level"), level(codec, with.level)));
                    if (tenBit(codec, with.profile)) {
                        one.put("tenBit", true);
                    }
                }
            }
        }
        return new JSONArray(found.values());
    }

    /** MediaCodec's level, a bit of its own for each, as FFmpeg numbers it. 0 where it isn't known. */
    private static int level(String codec, int bit) {
        int at = Integer.numberOfTrailingZeros(bit);
        int[] numbers;
        switch (codec) {
            case "h264":
                numbers = new int[] {10, 9, 11, 12, 13, 20, 21, 22, 30, 31, 32, 40, 41, 42, 50, 51, 52, 60, 61, 62};
                break;
            case "hevc":
                // Each level comes twice, for the main tier and the high one.
                at /= 2;
                numbers = new int[] {30, 60, 63, 90, 93, 120, 123, 150, 153, 156, 180, 183, 186};
                break;
            case "vp9":
                numbers = new int[] {10, 11, 20, 21, 30, 31, 40, 41, 50, 51, 52, 60, 61, 62};
                break;
            case "av1":
                // The bit's place is the number.
                return at < 24 ? at : 0;
            default:
                return 0;
        }
        return at < numbers.length ? numbers[at] : 0;
    }

    private static boolean tenBit(String codec, int profile) {
        switch (codec) {
            case "h264":
                return profile == MediaCodecInfo.CodecProfileLevel.AVCProfileHigh10;
            case "hevc":
                return profile == MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10
                        || profile == MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10HDR10
                        || profile == MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10HDR10Plus;
            case "vp9":
                return profile == MediaCodecInfo.CodecProfileLevel.VP9Profile2
                        || profile == MediaCodecInfo.CodecProfileLevel.VP9Profile2HDR
                        || profile == MediaCodecInfo.CodecProfileLevel.VP9Profile2HDR10Plus;
            case "av1":
                return profile == MediaCodecInfo.CodecProfileLevel.AV1ProfileMain10
                        || profile == MediaCodecInfo.CodecProfileLevel.AV1ProfileMain10HDR10
                        || profile == MediaCodecInfo.CodecProfileLevel.AV1ProfileMain10HDR10Plus;
            default:
                return false;
        }
    }

    /** The screen's largest mode, long side first, and whether it says it shows HDR10+. */
    private static void screen(Activity activity, JSONObject said) throws JSONException {
        DisplayManager displays = activity.getSystemService(DisplayManager.class);
        Display screen = displays == null ? null : displays.getDisplay(Display.DEFAULT_DISPLAY);
        if (screen == null) {
            return;
        }
        int width = 0;
        int height = 0;
        for (Display.Mode mode : screen.getSupportedModes()) {
            int wide = Math.max(mode.getPhysicalWidth(), mode.getPhysicalHeight());
            int high = Math.min(mode.getPhysicalWidth(), mode.getPhysicalHeight());
            if ((long) wide * high > (long) width * height) {
                width = wide;
                height = high;
            }
        }
        said.put("width", width).put("height", height);
        Display.HdrCapabilities hdr = screen.getHdrCapabilities();
        if (hdr != null) {
            for (int type : hdr.getSupportedHdrTypes()) {
                // Its number, as the constant came with Android 10.
                if (type == 4) {
                    said.put("hdr10plus", true);
                }
            }
        }
    }

    /** The most channels a cable out takes. 2 for speakers and headphones. */
    private static int channels(Activity activity) {
        AudioManager audio = activity.getSystemService(AudioManager.class);
        int most = 2;
        if (audio == null) {
            return most;
        }
        for (AudioDeviceInfo out : audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)) {
            int type = out.getType();
            // 29 is HDMI eARC, which came with Android 12.
            if (type != AudioDeviceInfo.TYPE_HDMI && type != AudioDeviceInfo.TYPE_HDMI_ARC && type != 29
                    && type != AudioDeviceInfo.TYPE_USB_DEVICE) {
                continue;
            }
            for (int count : out.getChannelCounts()) {
                most = Math.max(most, count);
            }
        }
        return most;
    }
}
