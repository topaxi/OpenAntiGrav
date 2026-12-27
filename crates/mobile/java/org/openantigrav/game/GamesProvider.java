package org.openantigrav.game;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Lets the nightly read the games this app holds, without copying them. Read-only, and only the
 * files directly in the games folders: no settings, saves or logs. A caller names a file of the
 * listing, never a path. The manifest guards it with a signature permission.
 *
 * It runs in its own process, so a query starts neither the game, its native code nor its
 * activity. See docs/tools/android.md, "Sharing games between the release and the nightly".
 */
public class GamesProvider extends ContentProvider {
    private static final String[] FOLDERS = {"data/images", "data/oag/images"};

    /** The files offered, by name; a name in both folders is the first folder's. */
    private Map<String, File> games() {
        Map<String, File> games = new LinkedHashMap<>();
        Context context = getContext();
        File files = context == null ? null : context.getExternalFilesDir(null);
        if (files == null) {
            return games;
        }
        for (String folder : FOLDERS) {
            File directory = new File(files, folder);
            File[] found = directory.listFiles();
            if (found == null) {
                continue;
            }
            for (File file : found) {
                String name = file.getName();
                if (!name.startsWith(".") && file.isFile() && inside(file, directory)
                        && !games.containsKey(name)) {
                    games.put(name, file);
                }
            }
        }
        return games;
    }

    /** Whether the file really is in the folder: a link out of it is not offered. */
    private static boolean inside(File file, File directory) {
        try {
            return file.getCanonicalFile().getParentFile()
                    .equals(directory.getCanonicalFile());
        } catch (IOException e) {
            return false;
        }
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    /** name, size and last change (milliseconds) of each game. */
    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] arguments,
            String order) {
        MatrixCursor out = new MatrixCursor(new String[] {"name", "size", "modified"});
        for (Map.Entry<String, File> game : games().entrySet()) {
            File file = game.getValue();
            out.addRow(new Object[] {game.getKey(), file.length(), file.lastModified()});
        }
        return out;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!"r".equals(mode)) {
            throw new SecurityException("the games are read only");
        }
        // The one path segment is looked up in the listing, never joined to a folder.
        if (uri.getPathSegments().size() != 1) {
            throw new FileNotFoundException("not a game");
        }
        File file = games().get(uri.getPathSegments().get(0));
        if (file == null) {
            throw new FileNotFoundException("not a game");
        }
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return "application/octet-stream";
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException("read only");
    }

    @Override
    public int delete(Uri uri, String selection, String[] arguments) {
        throw new UnsupportedOperationException("read only");
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] arguments) {
        throw new UnsupportedOperationException("read only");
    }
}
