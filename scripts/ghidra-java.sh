# Sourced by the Ghidra extension build scripts: the JDK and the Gradle they build with.
#
# An extension is compiled against Ghidra's own classes, so the compiler must be at least the
# Java release that Ghidra was built for (`application.java.compiler`: 21 for 12.1, 25 for 12.2).
#
#   GHIDRA_JAVA_HOME   the JDK to use. Default: the oldest installed one that is new enough.

# ghidra_java_home APP_PROPERTIES: prints the JDK's home, or fails naming what to install.
ghidra_java_home() {
    local want candidate major best="" best_major=0
    want="$(sed -n 's/^application\.java\.compiler=//p' "$1" | tr -d '\r[:space:]')"
    [[ -n $want ]] || { echo "error: no application.java.compiler in $1" >&2; return 1; }
    for candidate in ${GHIDRA_JAVA_HOME:+"$GHIDRA_JAVA_HOME"} \
        /usr/lib/jvm/* /Library/Java/JavaVirtualMachines/*/Contents/Home; do
        [[ -x $candidate/bin/javac ]] || continue
        major="$("$candidate/bin/javac" -version 2>&1 | sed -n 's/^javac \([0-9]*\).*/\1/p')"
        [[ -n $major && $major -ge $want ]] || continue
        if [[ -n ${GHIDRA_JAVA_HOME:-} && $candidate == "$GHIDRA_JAVA_HOME" ]]; then
            echo "$candidate"
            return 0
        fi
        if [[ -z $best || $major -lt $best_major ]]; then
            best="$candidate"
            best_major="$major"
        fi
    done
    [[ -n $best ]] || {
        echo "error: no JDK $want or newer found, which this Ghidra needs. Install one (Arch: sudo pacman -S jdk-openjdk) or set GHIDRA_JAVA_HOME." >&2
        return 1
    }
    echo "$best"
}
