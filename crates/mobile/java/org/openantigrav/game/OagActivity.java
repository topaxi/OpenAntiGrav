package org.openantigrav.game;

import android.app.NativeActivity;
import android.app.Presentation;
import android.content.ClipData;
import android.content.ContentProviderClient;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.hardware.display.DisplayManager;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.system.ErrnoException;
import android.system.Os;
import android.system.OsConstants;
import android.view.Display;
import android.view.Window;
import android.view.WindowManager;
import android.widget.ImageView;

import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;

/**
 * NativeActivity plus the one thing it cannot do from native code: receive the document
 * picker's result. The game polls {@link #takePicked()} from a worker; nothing calls back into
 * native code. Every method is an instance method called on the activity object, because a
 * native thread's class loader does not see the app's own classes.
 * See docs/tools/android.md, "Adding a game".
 */
public class OagActivity extends NativeActivity {
    private static final int PICK = 0x0A6;
    private static final int PICK_FOLDER = 0x0A7;

    private final Object lock = new Object();
    private String[] picked;
    private final Map<Integer, InputStream> open = new HashMap<>();

    private DisplayManager displayManager;
    private final Object displayLock = new Object();
    private Display secondaryDisplay;
    private boolean resumed;
    private SecondScreenPresentation presentation;
    private Bitmap secondScreenBitmap;

    private final DisplayManager.DisplayListener displayListener =
            new DisplayManager.DisplayListener() {
                @Override
                public void onDisplayAdded(int displayId) {
                    refreshSecondaryDisplay();
                }

                @Override
                public void onDisplayRemoved(int displayId) {
                    refreshSecondaryDisplay();
                }

                @Override
                public void onDisplayChanged(int displayId) {
                    refreshSecondaryDisplay();
                }
            };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        displayManager = (DisplayManager) getSystemService(Context.DISPLAY_SERVICE);
        if (displayManager != null) {
            displayManager.registerDisplayListener(
                    displayListener, new Handler(Looper.getMainLooper()));
        }
        refreshSecondaryDisplay();
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
        refreshSecondaryDisplay();
    }

    @Override
    protected void onPause() {
        resumed = false;
        dismissPresentation();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        dismissPresentation();
        if (displayManager != null) {
            displayManager.unregisterDisplayListener(displayListener);
        }
        if (secondScreenBitmap != null) {
            secondScreenBitmap.recycle();
            secondScreenBitmap = null;
        }
        super.onDestroy();
    }

    private Display findSecondaryDisplay() {
        if (displayManager == null) {
            return null;
        }
        Display[] presentationDisplays =
                displayManager.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        if (presentationDisplays.length > 0) {
            return presentationDisplays[0];
        }
        int primaryId = Display.DEFAULT_DISPLAY;
        for (Display display : displayManager.getDisplays()) {
            if (display.getDisplayId() != primaryId
                    && (display.getFlags() & Display.FLAG_PRIVATE) == 0) {
                return display;
            }
        }
        return null;
    }

    private void refreshSecondaryDisplay() {
        Display found = findSecondaryDisplay();
        Display previous;
        synchronized (displayLock) {
            previous = secondaryDisplay;
            secondaryDisplay = found;
        }
        boolean changed = (previous == null) != (found == null)
                || (previous != null && found != null
                        && previous.getDisplayId() != found.getDisplayId());
        if (changed) {
            dismissPresentation();
        }
    }

    private void dismissPresentation() {
        if (presentation != null) {
            try {
                presentation.dismiss();
            } catch (RuntimeException e) {
                // Display may already be detached.
            }
            presentation = null;
        }
    }

    /** Returns true when a non-primary public display is currently attached. */
    public boolean hasSecondScreen() {
        synchronized (displayLock) {
            return secondaryDisplay != null;
        }
    }

    /**
     * Copies a row-major top-down RGB565 frame into the secondary display's {@link Presentation},
     * creating and showing it on the UI thread when needed.
     */
    public void showSecondScreenRgb565(int width, int height, byte[] rgb565) {
        if (width <= 0 || height <= 0 || rgb565 == null || rgb565.length < width * height * 2) {
            return;
        }
        runOnUiThread(() -> {
            if (!resumed) {
                return;
            }
            Display target;
            synchronized (displayLock) {
                target = secondaryDisplay;
            }
            if (target == null) {
                dismissPresentation();
                return;
            }
            if (presentation == null
                    || presentation.getDisplay().getDisplayId() != target.getDisplayId()) {
                dismissPresentation();
                try {
                    presentation = new SecondScreenPresentation(this, target);
                    presentation.show();
                } catch (RuntimeException e) {
                    presentation = null;
                    return;
                }
            }
            if (secondScreenBitmap == null
                    || secondScreenBitmap.getWidth() != width
                    || secondScreenBitmap.getHeight() != height) {
                if (secondScreenBitmap != null) {
                    secondScreenBitmap.recycle();
                }
                secondScreenBitmap = Bitmap.createBitmap(width, height, Bitmap.Config.RGB_565);
            }
            secondScreenBitmap.copyPixelsFromBuffer(ByteBuffer.wrap(rgb565));
            presentation.setFrame(secondScreenBitmap);
        });
    }

    /** Dismisses the secondary display's {@link Presentation}, if shown. */
    public void clearSecondScreen() {
        runOnUiThread(this::dismissPresentation);
    }

    private static final class SecondScreenPresentation extends Presentation {
        private ImageView imageView;

        SecondScreenPresentation(Context context, Display display) {
            super(context, display);
        }

        @Override
        protected void onCreate(Bundle savedInstanceState) {
            super.onCreate(savedInstanceState);
            Window window = getWindow();
            if (window != null) {
                window.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
            }
            imageView = new ImageView(getContext());
            imageView.setBackgroundColor(Color.BLACK);
            imageView.setScaleType(ImageView.ScaleType.FIT_CENTER);
            setContentView(imageView);
        }

        void setFrame(Bitmap bitmap) {
            if (imageView != null) {
                imageView.setImageBitmap(bitmap);
                imageView.invalidate();
            }
        }
    }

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
     * Opens the folder picker. A chosen folder is kept (to be read, never written) and
     * takePicked answers with it, else with nothing.
     */
    public void pickGamesFolder() {
        synchronized (lock) {
            picked = null;
        }
        runOnUiThread(() -> {
            try {
                startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE),
                        PICK_FOLDER);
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
        if (request == PICK_FOLDER) {
            keepFolder(result == RESULT_OK && data != null ? data.getData() : null);
            return;
        }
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

    private int nextId = 1;

    /** Opens a document for reading; its handle, until closeDocument. -1 on failure. */
    public int openDocument(String uriText) {
        try {
            InputStream in = getContentResolver().openInputStream(Uri.parse(uriText));
            if (in == null) {
                return -1;
            }
            synchronized (lock) {
                int id = nextId++;
                open.put(id, in);
                return id;
            }
        } catch (Exception e) {
            return -1;
        }
    }

    /**
     * The next bytes of an open document, at most max of them: null at the end. Throws when the
     * document can no longer be read (the provider went away, the file was removed).
     */
    public byte[] readDocument(int id, int max) throws IOException {
        InputStream in;
        synchronized (lock) {
            in = open.get(id);
        }
        if (in == null) {
            throw new IOException("the document is closed");
        }
        byte[] chunk = new byte[max];
        int n = in.read(chunk, 0, max);
        if (n < 0) {
            return null;
        }
        return n == max ? chunk : Arrays.copyOf(chunk, n);
    }

    /** Closes one document opened by openDocument. */
    public void closeDocument(int id) {
        InputStream in;
        synchronized (lock) {
            in = open.remove(id);
        }
        close(in);
    }

    /** Closes every document still open. */
    public void closeDocuments() {
        ArrayList<InputStream> all;
        synchronized (lock) {
            all = new ArrayList<>(open.values());
            open.clear();
        }
        for (InputStream in : all) {
            close(in);
        }
    }

    private static void close(InputStream in) {
        if (in == null) {
            return;
        }
        try {
            in.close();
        } catch (IOException e) {
            // Already closed or the provider is gone: nothing left to release.
        }
    }

    private static final String BORROWED = "borrowed";

    /**
     * The games read in place, one entry each as "origin\ngroup\nname\nsize\nmodified\nkey":
     * the installed release's (a nightly or a dev build only), the documents the player chose to use without
     * copying, and the files in the folders they added. A document that will not open any more
     * has size -1; a release that is not installed offers none. Files picked together and files
     * of one folder share a group.
     */
    public String[] sharedGames() {
        ArrayList<String> out = new ArrayList<>();
        releaseGames(out);
        for (String entry : borrowed()) {
            String[] part = entry.split("\n", -1);
            if ("tree".equals(part[0])) {
                folderGames(out, Uri.parse(part[1]));
            } else {
                String info = documentInfo(part[2]);
                String size = info == null ? "-1" : info.substring(info.lastIndexOf('\n') + 1);
                out.add("doc\n" + part[1] + "\n" + part[3] + "\n" + size + "\n"
                        + modified(Uri.parse(part[2])) + "\ndoc:" + part[2]);
            }
        }
        return out.toArray(new String[0]);
    }

    /** The release's package when this is a nightly or a dev build, else null. */
    private String release() {
        String name = getPackageName();
        for (String edition : new String[] {".nightly", ".dev"}) {
            if (name.endsWith(edition)) {
                return name.substring(0, name.length() - edition.length());
            }
        }
        return null;
    }

    private void releaseGames(ArrayList<String> out) {
        String from = release();
        if (from == null) {
            return;
        }
        Uri root = Uri.parse("content://" + from + ".games");
        try (ContentProviderClient client =
                getContentResolver().acquireUnstableContentProviderClient(root)) {
            if (client == null) {
                return;
            }
            try (Cursor c = client.query(root, null, null, null, null)) {
                while (c != null && c.moveToNext()) {
                    String name = c.getString(0);
                    out.add("release\nrelease\n" + name + "\n" + c.getLong(1) + "\n"
                            + c.getLong(2) + "\nrelease:" + name);
                }
            }
        } catch (Exception e) {
            // Not installed, another key, or gone while asked: it offers nothing.
        }
    }

    private void folderGames(ArrayList<String> out, Uri tree) {
        String group = Integer.toHexString(tree.toString().hashCode());
        String[] columns = {
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
        };
        try (Cursor c = getContentResolver().query(
                DocumentsContract.buildChildDocumentsUriUsingTree(
                        tree, DocumentsContract.getTreeDocumentId(tree)),
                columns, null, null, null)) {
            while (c != null && c.moveToNext()) {
                if (DocumentsContract.Document.MIME_TYPE_DIR.equals(c.getString(4))) {
                    continue;
                }
                Uri document = DocumentsContract.buildDocumentUriUsingTree(tree, c.getString(0));
                out.add("doc\n" + group + "\n" + c.getString(1) + "\n"
                        + (c.isNull(2) ? -1 : c.getLong(2)) + "\n" + c.getLong(3)
                        + "\ndoc:" + document);
            }
            if (c == null) {
                goneFolder(out, group, tree);
            }
        } catch (Exception e) {
            goneFolder(out, group, tree);
        }
    }

    /** A folder that is gone or no longer ours is listed as one gone game. */
    private static void goneFolder(ArrayList<String> out, String group, Uri tree) {
        String last = String.valueOf(tree.getLastPathSegment());
        String name = last.substring(Math.max(last.lastIndexOf('/'), last.lastIndexOf(':')) + 1);
        out.add("doc\n" + group + "\n" + (name.isEmpty() ? "folder" : name)
                + "\n-1\n0\ntree:" + tree);
    }

    private long modified(Uri uri) {
        String[] columns = {DocumentsContract.Document.COLUMN_LAST_MODIFIED};
        try (Cursor c = getContentResolver().query(uri, columns, null, null, null)) {
            return c != null && c.moveToFirst() ? c.getLong(0) : 0;
        } catch (Exception e) {
            return 0;
        }
    }

    /**
     * A descriptor of a shared game, by the key sharedGames gave, for the caller to own: it
     * reads at any offset. -1 when it cannot be opened or cannot be read that way.
     */
    public int openShared(String key) {
        try {
            ParcelFileDescriptor opened;
            if (key.startsWith("release:")) {
                Uri uri = new Uri.Builder().scheme("content").authority(release() + ".games")
                        .appendPath(key.substring(8)).build();
                // Unstable: a release being updated or removed must not take this app with it.
                try (ContentProviderClient client =
                        getContentResolver().acquireUnstableContentProviderClient(uri)) {
                    opened = client == null ? null : client.openFile(uri, "r");
                }
            } else {
                opened = getContentResolver()
                        .openFileDescriptor(Uri.parse(key.substring(4)), "r");
            }
            if (opened == null) {
                return -1;
            }
            try {
                // A cloud provider hands a pipe, which cannot be read at an offset.
                Os.lseek(opened.getFileDescriptor(), 0, OsConstants.SEEK_CUR);
            } catch (ErrnoException e) {
                opened.close();
                return -1;
            }
            return opened.detachFd();
        } catch (Exception e) {
            return -1;
        }
    }

    /**
     * Uses documents where they are: keeps the right to read them after a restart and remembers
     * them. False when the system will not give that right.
     */
    public boolean useInPlace(String[] uris, String[] names) {
        String group = Integer.toHexString(uris.length == 0 ? 0 : uris[0].hashCode());
        LinkedHashSet<String> entries = borrowed();
        try {
            for (int i = 0; i < uris.length; i++) {
                getContentResolver().takePersistableUriPermission(
                        Uri.parse(uris[i]), Intent.FLAG_GRANT_READ_URI_PERMISSION);
                entries.add("doc\n" + group + "\n" + uris[i] + "\n" + names[i]);
            }
        } catch (SecurityException e) {
            return false;
        }
        store(entries);
        return true;
    }

    private void keepFolder(Uri tree) {
        String[] answer = new String[0];
        if (tree != null) {
            try {
                getContentResolver().takePersistableUriPermission(
                        tree, Intent.FLAG_GRANT_READ_URI_PERMISSION);
                LinkedHashSet<String> entries = borrowed();
                entries.add("tree\n" + tree);
                store(entries);
                answer = new String[] {tree.toString()};
            } catch (SecurityException e) {
                answer = new String[] {"!" + e};
            }
        }
        synchronized (lock) {
            picked = answer;
        }
    }

    /** Takes a shared game off the list, by its key; the file itself is never touched. */
    public void forgetShared(String key) {
        LinkedHashSet<String> entries = borrowed();
        ArrayList<String> dropped = new ArrayList<>();
        entries.removeIf(entry -> {
            String[] part = entry.split("\n", -1);
            String uri = "doc".equals(part[0]) ? part[2] : part[1];
            String listed = ("doc".equals(part[0]) ? "doc:" : "tree:") + uri;
            boolean gone = key.equals(listed);
            if (gone) {
                dropped.add(uri);
            }
            return gone;
        });
        store(entries);
        for (String uri : dropped) {
            try {
                getContentResolver().releasePersistableUriPermission(
                        Uri.parse(uri), Intent.FLAG_GRANT_READ_URI_PERMISSION);
            } catch (SecurityException e) {
                // Already taken back by the system.
            }
        }
    }

    private LinkedHashSet<String> borrowed() {
        return new LinkedHashSet<>(getSharedPreferences(BORROWED, MODE_PRIVATE)
                .getStringSet(BORROWED, new LinkedHashSet<>()));
    }

    private void store(Set<String> entries) {
        getSharedPreferences(BORROWED, MODE_PRIVATE).edit().putStringSet(BORROWED, entries)
                .apply();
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
