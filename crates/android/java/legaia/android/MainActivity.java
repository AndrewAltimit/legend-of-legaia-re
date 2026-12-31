// The activity the engine runs in. It is a NativeActivity whose input comes
// through Java instead of the native queue, so a controller's device, its axes
// and the Back key reach the engine as Android reports them. Everything it
// tells the engine is a text line (crates/android/src/wire.rs); everything the
// engine asks of it is engine(cmd, arg).
package legaia.android;

import android.app.NativeActivity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.database.Cursor;
import android.hardware.input.InputManager;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.util.Log;
import android.view.Display;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.HapticFeedbackConstants;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.Arrays;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.TimeUnit;

public class MainActivity extends NativeActivity implements InputManager.InputDeviceListener {
    private static final int PICK = 1;
    private static final int EXPORT = 2;
    private static final int ALLOW_INSTALL = 3;
    private static final String INSTALL_RESULT = "legaia.android.INSTALL_RESULT";

    // Set by the first onCreate in this process (see onCreate).
    private static boolean created;

    private final StringBuilder out = new StringBuilder();
    private String pickKind = "disc";
    private volatile boolean cancelled;
    private File exportFrom;
    private String insets = "";
    private AudioFocusRequest focus;
    // The answer an update's install is waiting for: the settings page
    // closing, then the package installer's result.
    private final ArrayBlockingQueue<String> installAnswer = new ArrayBlockingQueue<>(4);

    private void put(String line) {
        synchronized (out) {
            out.append(line).append('\n');
        }
    }

    @Override
    protected void onCreate(Bundle saved) {
        // A second activity on a process that already ran one cannot start
        // the game (see onDestroy). End the process before the native side
        // starts; the system then starts the launch again in a new one.
        if (created) {
            Log.w("legaia", "a second activity on a process that already ran the game: ending the process");
            android.os.Process.killProcess(android.os.Process.myPid());
        }
        created = true;
        super.onCreate(saved);
        // Leave input to the window's ordinary dispatch, which this class
        // overrides below, rather than the native queue.
        getWindow().takeInputQueue(null);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        // The game runs at 60 frames a second: a display that can, runs at 60
        // (or a multiple). A 144 Hz panel shows a 60 Hz game 2.4 refreshes a
        // frame, an uneven 2-3 cadence no frame pacing can hide.
        WindowManager.LayoutParams lp = getWindow().getAttributes();
        lp.preferredRefreshRate = 60f;
        Display.Mode mode = sixtyMode();
        if (mode != null) {
            lp.preferredDisplayModeId = mode.getModeId();
        }
        getWindow().setAttributes(lp);
        immersive();
        InputManager im = getSystemService(InputManager.class);
        im.registerInputDeviceListener(this, new Handler(Looper.getMainLooper()));
        for (int id : InputDevice.getDeviceIds()) {
            device(id);
        }
    }

    // The display mode at the current resolution whose refresh is 60 Hz, or
    // failing that the lowest multiple of 60 (120, 180, 240); null when the
    // display has neither (the system keeps its own choice).
    private Display.Mode sixtyMode() {
        Display d = getWindowManager().getDefaultDisplay();
        Display.Mode cur = d.getMode();
        Display.Mode best = null;
        for (Display.Mode m : d.getSupportedModes()) {
            if (m.getPhysicalWidth() != cur.getPhysicalWidth()
                    || m.getPhysicalHeight() != cur.getPhysicalHeight()) {
                continue;
            }
            float k = m.getRefreshRate() / 60f;
            if (Math.abs(k - Math.round(k)) > 0.02f || Math.round(k) < 1) {
                continue;
            }
            if (best == null || m.getRefreshRate() < best.getRefreshRate()) {
                best = m;
            }
        }
        Log.i("legaia", "display: " + Math.round(cur.getRefreshRate()) + " Hz, asking for "
                + (best == null ? "no mode change" : Math.round(best.getRefreshRate()) + " Hz"));
        return best;
    }

    // The surface's frame rate hint: 60, a fixed-rate source, so the system
    // runs the display at 60 or a multiple even where the mode list or the
    // window's preference is not honoured (Android 11+; 12+ allows a
    // non-seamless switch, a brief blank, rather than keeping 144 Hz).
    private static void frameRateHint(SurfaceHolder holder) {
        Surface s = holder.getSurface();
        if (s == null || !s.isValid()) {
            return;
        }
        try {
            if (Build.VERSION.SDK_INT >= 31) {
                s.setFrameRate(60f, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE,
                        Surface.CHANGE_FRAME_RATE_ALWAYS);
            } else if (Build.VERSION.SDK_INT >= 30) {
                s.setFrameRate(60f, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE);
            }
        } catch (RuntimeException e) {
            Log.w("legaia", "frame rate hint: " + e);
        }
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        super.surfaceCreated(holder);
        frameRateHint(holder);
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        super.surfaceChanged(holder, format, width, height);
        frameRateHint(holder);
    }

    private void immersive() {
        WindowInsetsController c = getWindow().getInsetsController();
        if (c != null) {
            c.hide(WindowInsets.Type.systemBars());
            c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
        }
    }

    @Override
    public void onWindowFocusChanged(boolean has) {
        super.onWindowFocusChanged(has);
        if (has) {
            immersive();
        } else {
            put("R");
        }
    }

    @Override
    protected void onStart() {
        super.onStart();
        put("F 1");
        AudioManager am = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_GAME)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build())
                .setOnAudioFocusChangeListener(change -> {
                    if (change == AudioManager.AUDIOFOCUS_GAIN) {
                        put("A 1");
                    } else if (change == AudioManager.AUDIOFOCUS_LOSS
                            || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                        put("A 0");
                    }
                })
                .build();
        if (am.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            put("A 1");
        }
    }

    @Override
    protected void onStop() {
        put("F 0");
        rumble("0");
        if (focus != null) {
            getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
        }
        super.onStop();
    }

    // The engine's event loop is one per process (winit refuses a second), and
    // the system may keep the process after the activity is gone: swiped out
    // of recents, finished by the game, or reclaimed in the background. So
    // the process ends with its activity, and every launch gets a fresh one.
    //
    // It ends before super.onDestroy(), never after: NativeActivity's
    // onDestroy unloads the native code, and android-activity's destroy
    // handler waits there, on this (the main) thread, for android_main to
    // return. The winit loop android_main runs does not return on a destroy,
    // so the wait never ends: the activity never finishes destroying, the
    // process stays "running" with its main thread stuck, and the next launch
    // sits on the splash screen until the app is force-stopped. (AOSP kills
    // such a process after its remove-task destroy timeout; not every phone
    // does.) The running game needs nothing from this: its interrupted-game
    // copy is written as it plays. A rotation does not come here
    // (configChanges covers it).
    @Override
    protected void onDestroy() {
        Log.i("legaia", "activity destroyed: ending the process");
        android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
    }

    // --- Input -------------------------------------------------------------

    @Override
    public boolean dispatchKeyEvent(KeyEvent e) {
        int code = e.getKeyCode();
        switch (code) {
            case KeyEvent.KEYCODE_VOLUME_UP:
            case KeyEvent.KEYCODE_VOLUME_DOWN:
            case KeyEvent.KEYCODE_VOLUME_MUTE:
            case KeyEvent.KEYCODE_POWER:
            case KeyEvent.KEYCODE_HOME:
            case KeyEvent.KEYCODE_APP_SWITCH:
                return super.dispatchKeyEvent(e);
            default:
                break;
        }
        int action = e.getAction();
        if (action != KeyEvent.ACTION_DOWN && action != KeyEvent.ACTION_UP) {
            return true;
        }
        put("K " + e.getDeviceId() + " " + code + " " + (action == KeyEvent.ACTION_DOWN ? 1 : 0)
                + " " + (e.getRepeatCount() > 0 ? 1 : 0) + " " + e.getSource());
        return true;
    }

    private static float centered(MotionEvent e, InputDevice d, int axis) {
        float v = e.getAxisValue(axis);
        InputDevice.MotionRange r = d == null ? null : d.getMotionRange(axis, e.getSource());
        return r != null && Math.abs(v) <= r.getFlat() ? 0f : v;
    }

    // How far a trigger is down, 0 to 1. A pad Android has no key layout for
    // can have its triggers on Z and RZ (`stick`), which Android then takes for
    // the right stick and centres on 0. They are the triggers when the right
    // stick has RX and RY, and nothing else is one.
    private static float trigger(MotionEvent e, InputDevice d, int axis, int pedal, int stick, int key) {
        if (d != null && has(d, e, MotionEvent.AXIS_RX) && has(d, e, MotionEvent.AXIS_RY)
                && has(d, e, stick) && !has(d, e, axis) && !has(d, e, pedal) && !d.hasKeys(key)[0]) {
            return (e.getAxisValue(stick) + 1f) / 2f;
        }
        return Math.max(e.getAxisValue(axis), e.getAxisValue(pedal));
    }

    private static boolean has(InputDevice d, MotionEvent e, int axis) {
        return d.getMotionRange(axis, e.getSource()) != null;
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent e) {
        if ((e.getSource() & InputDevice.SOURCE_CLASS_JOYSTICK) == 0) {
            return super.dispatchGenericMotionEvent(e);
        }
        InputDevice d = e.getDevice();
        float lt = trigger(e, d, MotionEvent.AXIS_LTRIGGER, MotionEvent.AXIS_BRAKE, MotionEvent.AXIS_Z,
                KeyEvent.KEYCODE_BUTTON_L2);
        float rt = trigger(e, d, MotionEvent.AXIS_RTRIGGER, MotionEvent.AXIS_GAS, MotionEvent.AXIS_RZ,
                KeyEvent.KEYCODE_BUTTON_R2);
        put("M " + e.getDeviceId() + " " + centered(e, d, MotionEvent.AXIS_X) + " "
                + centered(e, d, MotionEvent.AXIS_Y) + " " + e.getAxisValue(MotionEvent.AXIS_HAT_X) + " "
                + e.getAxisValue(MotionEvent.AXIS_HAT_Y) + " " + lt + " " + rt);
        return true;
    }

    private void touch(String phase, MotionEvent e, int i) {
        put("T " + phase + " " + e.getPointerId(i) + " " + e.getX(i) + " " + e.getY(i));
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent e) {
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
            case MotionEvent.ACTION_POINTER_DOWN:
                touch("d", e, e.getActionIndex());
                break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP:
                touch("u", e, e.getActionIndex());
                break;
            case MotionEvent.ACTION_MOVE:
                for (int i = 0; i < e.getPointerCount(); i++) {
                    touch("m", e, i);
                }
                break;
            case MotionEvent.ACTION_CANCEL:
                for (int i = 0; i < e.getPointerCount(); i++) {
                    touch("c", e, i);
                }
                break;
            default:
                break;
        }
        return true;
    }

    private void device(int id) {
        InputDevice d = InputDevice.getDevice(id);
        if (d == null) {
            return;
        }
        int flags = 0;
        if (d.isVirtual()) {
            flags |= 1;
        }
        if (d.isExternal()) {
            flags |= 2;
        }
        boolean[] face = d.hasKeys(KeyEvent.KEYCODE_BUTTON_A, KeyEvent.KEYCODE_BUTTON_B);
        if (face[0] || face[1]) {
            flags |= 4;
        }
        if (d.getMotionRange(MotionEvent.AXIS_X, InputDevice.SOURCE_JOYSTICK) != null
                && d.getMotionRange(MotionEvent.AXIS_Y, InputDevice.SOURCE_JOYSTICK) != null) {
            flags |= 8;
        }
        put("D+ " + id + " " + d.getVendorId() + " " + d.getProductId() + " " + d.getSources() + " "
                + d.getKeyboardType() + " " + flags + " " + d.getName().replace('\n', ' '));
    }

    @Override
    public void onInputDeviceAdded(int id) {
        device(id);
    }

    @Override
    public void onInputDeviceChanged(int id) {
        device(id);
    }

    @Override
    public void onInputDeviceRemoved(int id) {
        put("D- " + id);
    }

    // --- What the engine asks ---------------------------------------------

    /** The engine's one entry point, called from its own thread. */
    public String engine(String cmd, String arg) {
        switch (cmd) {
            case "poll":
                return poll();
            case "pick":
                pickKind = arg;
                cancelled = false;
                put("P choosing");
                runOnUiThread(() -> {
                    Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    i.addCategory(Intent.CATEGORY_OPENABLE);
                    i.setType("*/*");
                    startActivityForResult(i, PICK);
                });
                return "";
            case "cancel":
                cancelled = true;
                return "";
            case "share": {
                int nl = arg.indexOf('\n');
                String title = nl < 0 ? "" : arg.substring(0, nl);
                String text = nl < 0 ? arg : arg.substring(nl + 1);
                runOnUiThread(() -> {
                    Intent i = new Intent(Intent.ACTION_SEND);
                    i.setType("text/plain");
                    i.putExtra(Intent.EXTRA_SUBJECT, title);
                    i.putExtra(Intent.EXTRA_TEXT, text);
                    startActivity(Intent.createChooser(i, title));
                });
                return "";
            }
            case "copy":
                runOnUiThread(() -> getSystemService(ClipboardManager.class)
                        .setPrimaryClip(ClipData.newPlainText("Legend of Legaia", arg)));
                return "";
            case "export":
                exportFrom = new File(arg);
                runOnUiThread(() -> {
                    Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                    i.addCategory(Intent.CATEGORY_OPENABLE);
                    i.setType("application/octet-stream");
                    i.putExtra(Intent.EXTRA_TITLE, exportFrom.getName());
                    startActivityForResult(i, EXPORT);
                });
                return "";
            case "url":
                runOnUiThread(() -> {
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(arg)));
                    } catch (RuntimeException e) {
                        Toast.makeText(this, "No browser to open " + arg, Toast.LENGTH_LONG).show();
                    }
                });
                return "";
            case "tick":
                runOnUiThread(() -> getWindow().getDecorView()
                        .performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY));
                return "";
            case "rumble":
                rumble(arg);
                return "";
            case "report":
                return report();
            case "leave":
                runOnUiThread(() -> moveTaskToBack(true));
                return "";
            case "finish":
                runOnUiThread(this::finish);
                return "";
            case "package":
                return getPackageName();
            case "cache":
                return getCacheDir().getAbsolutePath();
            case "fetch":
                return fetch(arg);
            case "download":
                return download(arg);
            case "install":
                return install(arg);
            default:
                return "";
        }
    }

    private String poll() {
        View v = getWindow().getDecorView();
        WindowInsets wi = v.getRootWindowInsets();
        if (wi != null) {
            android.graphics.Insets s = wi.getInsetsIgnoringVisibility(WindowInsets.Type.displayCutout());
            String now = "I " + s.left + " " + s.top + " " + s.right + " " + s.bottom + " "
                    + getResources().getDisplayMetrics().density;
            if (!now.equals(insets)) {
                insets = now;
                put(now);
            }
        }
        synchronized (out) {
            String s = out.toString();
            out.setLength(0);
            return s;
        }
    }

    private void rumble(String arg) {
        String[] p = arg.split(" ");
        float level = 0f;
        for (String s : p) {
            try {
                level = Math.max(level, Float.parseFloat(s));
            } catch (NumberFormatException ignored) {
                // a bad level is no level
            }
        }
        int amp = Math.round(Math.min(1f, level) * 255f);
        for (int id : InputDevice.getDeviceIds()) {
            InputDevice d = InputDevice.getDevice(id);
            if (d == null || (d.getSources() & InputDevice.SOURCE_GAMEPAD) != InputDevice.SOURCE_GAMEPAD) {
                continue;
            }
            Vibrator vib = Build.VERSION.SDK_INT >= 31
                    ? d.getVibratorManager().getDefaultVibrator() : d.getVibrator();
            if (vib == null || !vib.hasVibrator()) {
                continue;
            }
            if (amp == 0) {
                vib.cancel();
            } else {
                vib.vibrate(VibrationEffect.createOneShot(2000, amp));
            }
        }
    }

    private String report() {
        StringBuilder r = new StringBuilder();
        r.append("Android ").append(Build.VERSION.RELEASE).append(" (API ").append(Build.VERSION.SDK_INT)
                .append("), ").append(Build.MANUFACTURER).append(' ').append(Build.MODEL).append('\n');
        r.append("ABI: ").append(String.join(", ", Build.SUPPORTED_ABIS)).append('\n');
        Display d = getWindowManager().getDefaultDisplay();
        Display.Mode m = d.getMode();
        r.append("Display: ").append(m.getPhysicalWidth()).append('x').append(m.getPhysicalHeight())
                .append(" at ").append(Math.round(m.getRefreshRate())).append(" Hz, modes:");
        for (Display.Mode mode : d.getSupportedModes()) {
            r.append(' ').append(Math.round(mode.getRefreshRate()));
        }
        r.append(" Hz, density ").append(getResources().getDisplayMetrics().density).append('\n');
        for (int id : InputDevice.getDeviceIds()) {
            InputDevice dev = InputDevice.getDevice(id);
            if (dev == null) {
                continue;
            }
            r.append("Input ").append(id).append(": ").append(dev.getName())
                    .append(String.format(" (%04x:%04x) sources %08x", dev.getVendorId(),
                            dev.getProductId(), dev.getSources()));
            if (dev.isVirtual()) {
                r.append(" virtual");
            }
            if (dev.isExternal()) {
                r.append(" external");
            }
            r.append('\n');
        }
        return r.toString();
    }

    // --- Files ------------------------------------------------------------

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        Uri uri = data == null ? null : data.getData();
        if (request == PICK) {
            if (result != RESULT_OK || uri == null) {
                put("P cancelled");
                return;
            }
            String kind = pickKind;
            new Thread(() -> copyIn(uri, kind), "legaia-pick").start();
        } else if (request == ALLOW_INSTALL) {
            installAnswer.offer("back");
        } else if (request == EXPORT && result == RESULT_OK && uri != null) {
            File from = exportFrom;
            new Thread(() -> copyOut(from, uri), "legaia-export").start();
        }
    }

    /** Copy the picked document into the app's own storage. */
    private void copyIn(Uri uri, String kind) {
        String name = "picked";
        long size = 0;
        try (Cursor c = getContentResolver().query(uri, null, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int n = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                int s = c.getColumnIndex(OpenableColumns.SIZE);
                if (n >= 0 && c.getString(n) != null) {
                    name = c.getString(n).replace('/', '_');
                }
                if (s >= 0 && !c.isNull(s)) {
                    size = c.getLong(s);
                }
            }
        } catch (RuntimeException e) {
            // the name and size are only for the progress line
        }
        File dir = new File(getFilesDir(), kind.equals("disc") ? "disc" : "imports");
        dir.mkdirs();
        File dest = new File(dir, name);
        File part = new File(dir, name + ".part");
        if (size > 0 && getFilesDir().getUsableSpace() < size + (64L << 20)) {
            put("P failed Not enough free space: the file needs " + (size >> 20) + " MB.");
            return;
        }
        long done = 0;
        long shown = 0;
        try (InputStream in = getContentResolver().openInputStream(uri);
             OutputStream o = new FileOutputStream(part)) {
            if (in == null) {
                throw new java.io.IOException("the file could not be opened");
            }
            byte[] buf = new byte[1 << 20];
            int n;
            while ((n = in.read(buf)) > 0) {
                if (cancelled) {
                    o.close();
                    part.delete();
                    put("P cancelled");
                    return;
                }
                o.write(buf, 0, n);
                done += n;
                if (done - shown >= (8L << 20)) {
                    shown = done;
                    put("P copying " + done + " " + size + " " + name);
                }
            }
        } catch (Exception e) {
            part.delete();
            put("P failed " + e.getMessage());
            return;
        }
        if (!part.renameTo(dest)) {
            part.delete();
            put("P failed the copy could not be kept");
            return;
        }
        put("P done " + kind + " " + dest.getAbsolutePath());
    }

    private void copyOut(File from, Uri uri) {
        String msg;
        try (InputStream in = new FileInputStream(from);
             OutputStream o = getContentResolver().openOutputStream(uri)) {
            if (o == null) {
                throw new java.io.IOException("the place could not be written");
            }
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) {
                o.write(buf, 0, n);
            }
            msg = "Saved a copy of " + from.getName();
        } catch (Exception e) {
            msg = "Could not save the copy: " + e.getMessage();
        }
        String m = msg;
        runOnUiThread(() -> Toast.makeText(this, m, Toast.LENGTH_LONG).show());
    }

    // --- Updates (crates/updater, through crates/android/src/app.rs) --------
    //
    // Each call comes from the updater's own thread and blocks until it is
    // done; the answer is "ok" or "err" on the first line, then the body or
    // the reason.

    private static HttpURLConnection open(String url, int readMs) throws java.io.IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setConnectTimeout(10000);
        c.setReadTimeout(readMs);
        c.setInstanceFollowRedirects(true);
        c.setRequestProperty("User-Agent", "legaia-updater");
        if (url.endsWith("/releases/latest")) {
            c.setRequestProperty("Accept", "application/vnd.github+json");
        }
        int code = c.getResponseCode();
        if (code / 100 != 2) {
            c.disconnect();
            throw new java.io.IOException("HTTP " + code + " from " + c.getURL().getHost());
        }
        return c;
    }

    /** The body of a URL as text, at most 4 MB. */
    private String fetch(String url) {
        HttpURLConnection c = null;
        try {
            c = open(url, 15000);
            java.io.ByteArrayOutputStream body = new java.io.ByteArrayOutputStream();
            try (InputStream in = c.getInputStream()) {
                byte[] buf = new byte[1 << 14];
                int n;
                while ((n = in.read(buf)) > 0) {
                    body.write(buf, 0, n);
                    if (body.size() > (4 << 20)) {
                        throw new java.io.IOException("the answer is too long");
                    }
                }
            }
            return "ok\n" + body.toString("UTF-8");
        } catch (Exception e) {
            return "err\ncould not reach the release server: " + e.getMessage();
        } finally {
            if (c != null) {
                c.disconnect();
            }
        }
    }

    /** Download "url\ndest" into dest. */
    private String download(String arg) {
        int nl = arg.indexOf('\n');
        if (nl < 0) {
            return "err\nno destination";
        }
        File dest = new File(arg.substring(nl + 1));
        HttpURLConnection c = null;
        try {
            c = open(arg.substring(0, nl), 30000);
            try (InputStream in = c.getInputStream(); OutputStream o = new FileOutputStream(dest)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) {
                    o.write(buf, 0, n);
                }
            }
            return "ok";
        } catch (Exception e) {
            dest.delete();
            return "err\n" + e.getMessage();
        } finally {
            if (c != null) {
                c.disconnect();
            }
        }
    }

    private static Signature[] signers(PackageInfo p) {
        if (p.signingInfo == null) {
            return null;
        }
        return p.signingInfo.hasMultipleSigners() ? p.signingInfo.getApkContentsSigners()
                : p.signingInfo.getSigningCertificateHistory();
    }

    /** Why the package at apk is not this app's next version, or null. */
    private String refusal(File apk) {
        PackageManager pm = getPackageManager();
        PackageInfo next = pm.getPackageArchiveInfo(apk.getPath(), PackageManager.GET_SIGNING_CERTIFICATES);
        if (next == null) {
            return "the download is not an Android package.";
        }
        if (!getPackageName().equals(next.packageName)) {
            return "the download is another app (" + next.packageName + ").";
        }
        PackageInfo now;
        try {
            now = pm.getPackageInfo(getPackageName(), PackageManager.GET_SIGNING_CERTIFICATES);
        } catch (PackageManager.NameNotFoundException e) {
            return "this app is not installed as a package.";
        }
        if (next.getLongVersionCode() <= now.getLongVersionCode()) {
            return "the download is not newer than this app.";
        }
        // The installer refuses another key too, and an uninstall would delete
        // the saves: say so before it is asked.
        Signature[] a = signers(next);
        Signature[] b = signers(now);
        if (a != null && b != null && a.length > 0 && b.length > 0
                && !Arrays.asList(b).contains(a[a.length - 1])
                && !Arrays.asList(a).contains(b[b.length - 1])) {
            return "the download is signed with another key than this app, so Android would not "
                    + "install it over this one.";
        }
        return null;
    }

    private String waitAnswer(long minutes) {
        try {
            String a = installAnswer.poll(minutes, TimeUnit.MINUTES);
            return a == null ? "err\nthe installer did not answer." : a;
        } catch (InterruptedException e) {
            return "err\nstopped waiting for the installer.";
        }
    }

    private final BroadcastReceiver installResult = new BroadcastReceiver() {
        @Override
        public void onReceive(Context ctx, Intent intent) {
            int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            String msg = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
            Log.i("legaia", "update install status " + status + (msg == null ? "" : ": " + msg));
            switch (status) {
                case PackageInstaller.STATUS_PENDING_USER_ACTION: {
                    Intent confirm = Build.VERSION.SDK_INT >= 33
                            ? intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent.class)
                            : intent.getParcelableExtra(Intent.EXTRA_INTENT);
                    if (confirm == null) {
                        installAnswer.offer("err\nthe installer asked nothing.");
                        return;
                    }
                    try {
                        startActivity(confirm);
                    } catch (RuntimeException e) {
                        installAnswer.offer("err\nthe installer could not open: " + e.getMessage());
                    }
                    return;
                }
                case PackageInstaller.STATUS_SUCCESS:
                    installAnswer.offer("ok");
                    return;
                case PackageInstaller.STATUS_FAILURE_ABORTED:
                    installAnswer.offer("cancelled");
                    return;
                default:
                    installAnswer.offer("err\nAndroid did not install it"
                            + (msg == null ? "." : " (" + msg + ")."));
            }
        }
    };

    /** Hand the verified APK at path to the package installer; wait for its answer. */
    private String install(String path) {
        File apk = new File(path);
        String why = refusal(apk);
        if (why != null) {
            return "err\n" + why;
        }
        installAnswer.clear();
        if (!getPackageManager().canRequestPackageInstalls()) {
            runOnUiThread(() -> {
                Toast.makeText(this, "Allow \"Install unknown apps\" for Legend of Legaia, then go back "
                        + "to finish the update.", Toast.LENGTH_LONG).show();
                try {
                    startActivityForResult(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                            Uri.parse("package:" + getPackageName())), ALLOW_INSTALL);
                } catch (RuntimeException e) {
                    installAnswer.offer("back");
                }
            });
            waitAnswer(15);
            // Still not allowed, the session goes ahead anyway: the system's
            // installer then explains it itself, with its own way to the
            // setting (and Android 17's "Ask every time" asks there).
            Log.i("legaia", "install unknown apps allowed: "
                    + getPackageManager().canRequestPackageInstalls());
        }
        installAnswer.clear();
        PackageInstaller pi = getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(getPackageName());
        params.setSize(apk.length());
        int id = -1;
        try {
            IntentFilter filter = new IntentFilter(INSTALL_RESULT);
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(installResult, filter, Context.RECEIVER_NOT_EXPORTED);
            } else {
                registerReceiver(installResult, filter);
            }
            id = pi.createSession(params);
            try (PackageInstaller.Session s = pi.openSession(id)) {
                try (InputStream in = new FileInputStream(apk);
                     OutputStream o = s.openWrite("base.apk", 0, apk.length())) {
                    byte[] buf = new byte[1 << 16];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        o.write(buf, 0, n);
                    }
                    s.fsync(o);
                }
                Intent done = new Intent(INSTALL_RESULT).setPackage(getPackageName());
                PendingIntent sender = PendingIntent.getBroadcast(this, id, done,
                        PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE);
                s.commit(sender.getIntentSender());
            }
            id = -1;
        } catch (Exception e) {
            if (id >= 0) {
                pi.abandonSession(id);
            }
            unregister();
            return "err\ncould not start the install: " + e.getMessage();
        }
        String answer = waitAnswer(30);
        unregister();
        return answer;
    }

    private void unregister() {
        try {
            unregisterReceiver(installResult);
        } catch (IllegalArgumentException e) {
            // not registered
        }
    }
}
