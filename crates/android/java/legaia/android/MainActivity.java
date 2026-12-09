// The activity the engine runs in. It is a NativeActivity whose input comes
// through Java instead of the native queue, so a controller's device, its axes
// and the Back key reach the engine as Android reports them. Everything it
// tells the engine is a text line (crates/android/src/wire.rs); everything the
// engine asks of it is engine(cmd, arg).
package legaia.android;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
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

public class MainActivity extends NativeActivity implements InputManager.InputDeviceListener {
    private static final int PICK = 1;
    private static final int EXPORT = 2;

    private final StringBuilder out = new StringBuilder();
    private String pickKind = "disc";
    private volatile boolean cancelled;
    private File exportFrom;
    private String insets = "";
    private AudioFocusRequest focus;

    private void put(String line) {
        synchronized (out) {
            out.append(line).append('\n');
        }
    }

    @Override
    protected void onCreate(Bundle saved) {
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
        if (focus != null) {
            getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
        }
        super.onStop();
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

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent e) {
        if ((e.getSource() & InputDevice.SOURCE_CLASS_JOYSTICK) == 0) {
            return super.dispatchGenericMotionEvent(e);
        }
        InputDevice d = e.getDevice();
        float lt = Math.max(e.getAxisValue(MotionEvent.AXIS_LTRIGGER), e.getAxisValue(MotionEvent.AXIS_BRAKE));
        float rt = Math.max(e.getAxisValue(MotionEvent.AXIS_RTRIGGER), e.getAxisValue(MotionEvent.AXIS_GAS));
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
}
