package org.openantigrav.game;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.view.WindowManager;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.Map;

/**
 * NativeActivity plus the one thing it cannot do from native code: receive the document
 * picker's result. The game polls {@link #takePicked()} from a worker; nothing calls back into
 * native code. Every method is an instance method called on the activity object, because a
 * native thread's class loader does not see the app's own classes.
 * See docs/tools/android.md, "Adding a game".
 */
public class OagActivity extends NativeActivity {
    private static final int PICK = 0x0A6;

    private final Object lock = new Object();
    private String[] picked;
    private final Map<Integer, ParcelFileDescriptor> held = new HashMap<>();

    /** Opens the system's document picker for several files. The answer comes from takePicked. */
    public void pickDocuments() {
        synchronized (lock) {
            picked = null;
        }
        runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            try {
                startActivityForResult(intent, PICK);
            } catch (RuntimeException e) {
                synchronized (lock) {
                    picked = new String[] {"!" + e};
                }
            }
        });
    }

    /**
     * The picker's answer, once: null while it is open, an empty array when it was closed
     * with nothing chosen, else the chosen documents' URIs (one entry beginning with "!" is
     * an error text instead).
     */
    public String[] takePicked() {
        synchronized (lock) {
            String[] out = picked;
            picked = null;
            return out;
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request != PICK) {
            super.onActivityResult(request, result, data);
            return;
        }
        ArrayList<String> uris = new ArrayList<>();
        if (result == RESULT_OK && data != null) {
            ClipData clip = data.getClipData();
            if (clip != null) {
                for (int i = 0; i < clip.getItemCount(); i++) {
                    uris.add(clip.getItemAt(i).getUri().toString());
                }
            } else if (data.getData() != null) {
                uris.add(data.getData().toString());
            }
        }
        synchronized (lock) {
            picked = uris.toArray(new String[0]);
        }
    }

    /** "name\nsize" of a document; size is -1 when the provider will not say. Null on failure. */
    public String documentInfo(String uriText) {
        Uri uri = Uri.parse(uriText);
        String name = null;
        long size = -1;
        try (Cursor c = getContentResolver().query(uri, null, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int n = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                int s = c.getColumnIndex(OpenableColumns.SIZE);
                if (n >= 0 && !c.isNull(n)) {
                    name = c.getString(n);
                }
                if (s >= 0 && !c.isNull(s)) {
                    size = c.getLong(s);
                }
            }
        } catch (RuntimeException e) {
            return null;
        }
        if (name == null) {
            name = uri.getLastPathSegment();
        }
        if (size < 0) {
            try (ParcelFileDescriptor fd = getContentResolver().openFileDescriptor(uri, "r")) {
                if (fd != null) {
                    size = fd.getStatSize();
                }
            } catch (Exception e) {
                return null;
            }
        }
        return name + "\n" + size;
    }

    /** Opens a document for reading; the descriptor number, held until closeDocuments. -1 on failure. */
    public int openDocument(String uriText) {
        try {
            ParcelFileDescriptor fd =
                    getContentResolver().openFileDescriptor(Uri.parse(uriText), "r");
            if (fd == null) {
                return -1;
            }
            int number = fd.getFd();
            synchronized (lock) {
                held.put(number, fd);
            }
            return number;
        } catch (Exception e) {
            return -1;
        }
    }

    /** Closes every document opened by openDocument. */
    public void closeDocuments() {
        ArrayList<ParcelFileDescriptor> all;
        synchronized (lock) {
            all = new ArrayList<>(held.values());
            held.clear();
        }
        for (ParcelFileDescriptor fd : all) {
            try {
                fd.close();
            } catch (Exception e) {
                // Already closed or the provider is gone: nothing left to release.
            }
        }
    }

    /** Keeps the screen on while a long copy runs (true) and lets it sleep again (false). */
    public void keepAwake(boolean on) {
        runOnUiThread(() -> {
            if (on) {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            } else {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            }
        });
    }
}
