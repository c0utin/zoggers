package com.zoggers.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;

import androidx.core.content.FileProvider;

import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/**
 * Checks the update server for a newer build and installs it in place.
 *
 * The latest GitHub release holds version.json ({"versionCode": 2900000, "versionName": "...", "notes": "..."})
 * next to the APK it describes, zoggers.apk. Every build is signed with the same key, so Android
 * installs the new APK over the old one and keeps nothing but the app's own data.
 */
final class Updater {
    private final Activity activity;
    /** A downloaded update waiting for the permission to install unknown apps. */
    private File pending;

    Updater(Activity activity) {
        this.activity = activity;
    }

    /** Looks for an update in the background; asks the player only when there is one. */
    void check() {
        if (BuildConfig.UPDATE_URL.isEmpty()) {
            return;
        }
        new Thread(() -> {
            try {
                JSONObject latest = new JSONObject(fetch(BuildConfig.UPDATE_URL + "/version.json"));
                if (latest.getLong("versionCode") > BuildConfig.VERSION_CODE) {
                    activity.runOnUiThread(() -> offer(latest));
                }
            } catch (Exception ignored) {
                // Offline or the server is down: play the version installed.
            }
        }, "zoggers-update-check").start();
    }

    /** Call from onResume: installs an update once the player has allowed it. */
    void resume() {
        if (pending != null && canInstall()) {
            File apk = pending;
            pending = null;
            install(apk);
        }
    }

    private void offer(JSONObject latest) {
        String notes = latest.optString("notes", "");
        new AlertDialog.Builder(activity)
                .setTitle("Update available")
                .setMessage("Version " + latest.optString("versionName", "?")
                        + (notes.isEmpty() ? "" : "\n\n" + notes))
                .setPositiveButton("Update", (dialog, which) -> download())
                .setNegativeButton("Later", null)
                .show();
    }

    private void download() {
        AlertDialog progress = new AlertDialog.Builder(activity)
                .setTitle("Downloading update")
                .setMessage("Starting...")
                .setCancelable(false)
                .show();
        new Thread(() -> {
            try {
                File dir = new File(activity.getCacheDir(), "updates");
                dir.mkdirs();
                File apk = new File(dir, "zoggers.apk");
                HttpURLConnection connection = open(BuildConfig.UPDATE_URL + "/zoggers.apk");
                long total = connection.getContentLengthLong();
                try (InputStream in = connection.getInputStream();
                     OutputStream out = new FileOutputStream(apk)) {
                    byte[] buffer = new byte[64 * 1024];
                    long done = 0;
                    int lastPercent = -1;
                    for (int read; (read = in.read(buffer)) > 0; ) {
                        out.write(buffer, 0, read);
                        done += read;
                        int percent = total > 0 ? (int) (done * 100 / total) : -1;
                        if (percent != lastPercent) {
                            lastPercent = percent;
                            String text = percent >= 0 ? percent + "%" : (done >> 20) + " MB";
                            activity.runOnUiThread(() -> progress.setMessage(text));
                        }
                    }
                }
                activity.runOnUiThread(() -> {
                    progress.dismiss();
                    installWhenAllowed(apk);
                });
            } catch (Exception e) {
                activity.runOnUiThread(() -> progress.setMessage("Download failed: " + e.getMessage()));
                activity.runOnUiThread(() -> progress.setCancelable(true));
            }
        }, "zoggers-update-download").start();
    }

    private void installWhenAllowed(File apk) {
        if (canInstall()) {
            install(apk);
            return;
        }
        // Android asks once per app: allow Zoggers to install apps, then come back.
        pending = apk;
        Intent settings = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:" + activity.getPackageName()));
        activity.startActivity(settings);
    }

    private boolean canInstall() {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.O
                || activity.getPackageManager().canRequestPackageInstalls();
    }

    private void install(File apk) {
        Uri uri = FileProvider.getUriForFile(activity, activity.getPackageName() + ".updates", apk);
        Intent intent = new Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, "application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
        activity.startActivity(intent);
    }

    private static HttpURLConnection open(String url) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setConnectTimeout(10_000);
        connection.setReadTimeout(30_000);
        connection.setUseCaches(false);
        if (connection.getResponseCode() != 200) {
            throw new Exception("HTTP " + connection.getResponseCode());
        }
        return connection;
    }

    private static String fetch(String url) throws Exception {
        try (InputStream in = open(url).getInputStream()) {
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            for (int read; (read = in.read(buffer)) > 0; ) {
                out.write(buffer, 0, read);
            }
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        }
    }
}
