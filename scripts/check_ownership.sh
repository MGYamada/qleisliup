#!/bin/sh
# Check the managed-directory owner rule against real ownership.
# The cases need another user and root, so this needs passwordless sudo.
set -eu

if [ "$#" -ne 1 ]; then
    printf '%s\n' 'usage: check_ownership.sh <qleisliup-binary>' >&2
    exit 2
fi
case $1 in
    /*) manager=$1 ;;
    *) manager=$PWD/$1 ;;
esac
if [ ! -x "$manager" ]; then
    printf '%s\n' "check_ownership.sh: $manager is not executable" >&2
    exit 2
fi
if ! sudo -n true 2>/dev/null; then
    printf '%s\n' 'check_ownership.sh: passwordless sudo is required' >&2
    exit 2
fi

user=$(id -u)
other=$(id -u daemon)
if [ "$user" -eq 0 ] || [ "$user" -eq "$other" ]; then
    printf '%s\n' 'check_ownership.sh: run as an unprivileged user other than daemon' >&2
    exit 2
fi

test_dir=$(mktemp -d "${TMPDIR:-/tmp}/qleisliup-owner-tests.XXXXXXXX")
home="$test_dir/home"
cleanup() {
    sudo -n chown "$user" "$home" 2>/dev/null || :
    rm -rf "$test_dir"
}
trap cleanup 0
trap 'exit 1' HUP INT TERM

fail() {
    printf '%s\n' "Ownership check failed: $*" >&2
    if [ -s "$test_dir/err" ]; then
        cat "$test_dir/err" >&2
    fi
    exit 1
}

# Run `list` on the home, as root when the first argument is `root`.
list() {
    status=0
    if [ "$1" = root ]; then
        sudo -n env QLEISLIUP_HOME="$home" "$manager" list \
            >"$test_dir/out" 2>"$test_dir/err" || status=$?
    else
        QLEISLIUP_HOME="$home" "$manager" list \
            >"$test_dir/out" 2>"$test_dir/err" || status=$?
    fi
}

accepted() {
    list "$1"
    [ "$status" -eq 0 ] || fail "$2 was rejected with status $status"
    [ ! -s "$test_dir/err" ] || fail "$2 produced a diagnostic"
}

# Arguments: who runs, what the case is, the owner ID, the effective ID.
rejected() {
    list "$1"
    [ "$status" -eq 1 ] || fail "$2 ended with status $status, not 1"
    grep -F "managed directory is owned by user ID $3, not by the current user ID $4 or root" \
        "$test_dir/err" >/dev/null || fail "$2 lacks the ownership diagnostic"
    [ ! -s "$test_dir/out" ] || fail "$2 wrote to standard output"
}

mkdir "$home"
chmod 755 "$home"
accepted user 'a home owned by the current user'

sudo -n chown "$other" "$home"
rejected user "a home owned by another user" "$other" "$user"

sudo -n chown 0 "$home"
accepted user 'a home owned by root'
accepted root 'a home owned by root, run as root'

sudo -n chown "$user" "$home"
rejected root "a user-owned home, run as root" "$user" 0

: >"$test_dir/err"
[ -z "$(ls -A "$home")" ] || fail 'an inspection wrote into the home'
