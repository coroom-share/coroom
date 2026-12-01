#!/usr/bin/env bash
set -euo pipefail

if [ $# -ne 3 ]; then
    echo "usage: $0 BUILD_REPO BUNDLE.flatpak SITE_DIR" >&2
    exit 2
fi
build_repo="$1"
bundle="$2"
site="$3"
root="$(cd "$(dirname "$0")/.." && pwd)"

app_id=io.github.coroom_share.coroom
arch=x86_64
branch=stable
runtime_repo=https://dl.flathub.org/repo/flathub.flatpakrepo
prune_depth=2
expiry_warning_days=90
version="${VERSION:?set VERSION to the workspace version}"
github_repository="${GITHUB_REPOSITORY:-coroom-share/coroom}"
owner="${github_repository%%/*}"
name="${github_repository#*/}"
pages_url="${COROOM_PAGES_URL:-https://${owner,,}.github.io/$name/}"
pages_url="${pages_url%/}/"
repo_url="${pages_url}repo/"
homepage="https://github.com/$github_repository"

notice() {
    if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::$1::$2"; else echo "$1: $2" >&2; fi
}

output() {
    if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "$1" >> "$GITHUB_OUTPUT"; fi
}

if [ "${COROOM_FLATPAK_RELEASE:-false}" != true ]; then
    notice notice "not a release: the .flatpak is unsigned, without a repository, and nothing is published"
    rm -f "$bundle"
    flatpak build-bundle --arch="$arch" --runtime-repo="$runtime_repo" \
        "$build_repo" "$bundle" "$app_id" "$branch"
    output publish=false
    exit 0
fi
fail() {
    notice error "$1"
    exit 1
}
[ -n "${COROOM_FLATPAK_GPG_KEY:-}" ] || fail "a release needs COROOM_FLATPAK_GPG_KEY in the release environment"

for tool in gpg gpgconf ostree flatpak curl base64; do
    command -v "$tool" >/dev/null || fail "$tool is needed to sign the Flatpak repository"
done

GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
chmod 700 "$GNUPGHOME"
work="$(mktemp -d)"
cleanup() {
    gpgconf --kill gpg-agent 2>/dev/null || true
    rm -rf "$GNUPGHOME" "$work"
}
trap cleanup EXIT

printf '%s\n' "$COROOM_FLATPAK_GPG_KEY" | gpg --batch --quiet --import ||
    fail "COROOM_FLATPAK_GPG_KEY is not an ASCII-armored OpenPGP key"
keys="$(gpg --batch --with-colons --list-secret-keys)"
fingerprint="$(awk -F: '$1 == "fpr" { print $10; exit }' <<<"$keys")"
[ -n "$fingerprint" ] || fail "COROOM_FLATPAK_GPG_KEY carries no OpenPGP private key"
echo "Signing with key $fingerprint"

while IFS= read -r uid; do
    email="$(sed -n 's/.*<\([^>]*\)>.*/\1/p' <<<"$uid")"
    if [ -n "$email" ] && [[ "${email,,}" != *@example.com ]]; then
        fail "the Flatpak repository key has an email in its identity, which would be published on GitHub Pages: create one without an email (such as \"Coroom (Flatpak repository)\") or with an @example.com one"
    fi
done < <(awk -F: '$1 == "uid" { print $10 }' <<<"$keys")

now="$(date +%s)"
expires="$(awk -F: '($1 == "sec" || ($1 == "ssb" && $12 ~ /s/)) && $7 != "" { print $7 }' <<<"$keys" | sort -n | head -1)"
if [ -n "$expires" ]; then
    days=$(( (expires - now) / 86400 ))
    if [ "$expires" -le "$now" ]; then
        fail "the Flatpak repository key expired: renew it (gpg --quick-set-expire $fingerprint) and update COROOM_FLATPAK_GPG_KEY"
    elif [ "$days" -lt "$expiry_warning_days" ]; then
        notice warning "the Flatpak repository key expires in $days days: renew it (gpg --quick-set-expire $fingerprint) and update COROOM_FLATPAK_GPG_KEY; once expired, installations reject updates"
    fi
fi

rm -rf "$site"
mkdir -p "$site"
site="$(cd "$site" && pwd)"
repo="$site/repo"
public_key="$site/coroom.gpg"
gpg --batch --export --export-options export-minimal "$fingerprint" > "$public_key"

fresh_repo() {
    rm -rf "$repo"
    ostree init --repo="$repo" --mode=archive
}
mirror() {
    fresh_repo
    ostree remote add --repo="$repo" --gpg-import="$public_key" \
        --set=gpg-verify=true --set=gpg-verify-summary=true published "$repo_url" &&
        ostree pull --repo="$repo" --mirror --depth="$prune_depth" published &&
        ostree remote delete --repo="$repo" published
}
fresh_repo
status="$(curl -sSL -o /dev/null -w '%{http_code}' "${repo_url}config" || true)"
case "$status" in
    200)
        echo "Mirroring the published repository at $repo_url"
        if ! mirror; then
            echo "Second attempt to mirror the published repository"
            if ! mirror; then
                notice warning "could not mirror the published repository at $repo_url: starting from scratch (this version downloads whole, without a delta)"
                fresh_repo
            fi
        fi
        ;;
    404)
        echo "No repository published at $repo_url yet: starting from scratch"
        ;;
    *)
        notice warning "the published repository at $repo_url answers '$status': starting from scratch (this version downloads whole, without a delta)"
        ;;
esac
rm -f "$repo"/published.trustedkeys.gpg

build_refs="$(ostree refs --repo="$build_repo")"
refs="$(grep -E "^(app/$app_id|runtime/$app_id\.Locale)/$arch/$branch\$" <<<"$build_refs" || true)"
grep -qx "app/$app_id/$arch/$branch" <<<"$refs" || fail "$build_repo has no app/$app_id/$arch/$branch"
for ref in $refs; do
    flatpak build-commit-from --src-repo="$build_repo" --no-update-summary \
        --gpg-sign="$fingerprint" --gpg-homedir="$GNUPGHOME" "$repo" "$ref"
done

flatpak build-update-repo --gpg-sign="$fingerprint" --gpg-homedir="$GNUPGHOME" \
    --gpg-import="$public_key" --title=Coroom --comment="Play remotely with your friends" \
    --homepage="$homepage" --icon="${pages_url}coroom.svg" --default-branch="$branch" \
    --generate-static-deltas --prune --prune-depth="$prune_depth" "$repo"
find "$repo/tmp" -mindepth 1 -delete

rm -f "$bundle"
flatpak build-bundle --arch="$arch" --runtime-repo="$runtime_repo" \
    --repo-url="$repo_url" --gpg-keys="$public_key" "$repo" "$bundle" "$app_id" "$branch"

check="$work/check"
ostree init --repo="$check" --mode=bare-user
ostree remote add --repo="$check" --gpg-import="$public_key" \
    --set=gpg-verify=true --set=gpg-verify-summary=true site "file://$repo"
ostree pull --repo="$check" --commit-metadata-only site "app/$app_id/$arch/$branch"
shown="$(ostree show --repo="$check" --gpg-verify-remote=site "app/$app_id/$arch/$branch")"
grep -q "Good signature" <<<"$shown" || fail "the published commit has no valid signature by $fingerprint"

gpg_key_base64="$(base64 -w0 < "$public_key")"
cat > "$site/coroom.flatpakrepo" <<EOF
[Flatpak Repo]
Title=Coroom
Url=$repo_url
Homepage=$homepage
Comment=Play remotely with your friends
Description=The signed Coroom Flatpak repository, updated with every release.
Icon=${pages_url}coroom.svg
DefaultBranch=$branch
GPGKey=$gpg_key_base64
EOF
cat > "$site/$app_id.flatpakref" <<EOF
[Flatpak Ref]
Name=$app_id
Branch=$branch
Title=Coroom
Url=$repo_url
SuggestRemoteName=coroom
Homepage=$homepage
Icon=${pages_url}coroom.svg
RuntimeRepo=$runtime_repo
IsRuntime=false
GPGKey=$gpg_key_base64
EOF
echo "$version" > "$site/version"
cp "$root/packaging/icons/coroom.svg" "$site/coroom.svg"
cp "$public_key" "$(dirname "$bundle")/coroom.gpg"
sed -e "s|@PAGES_URL@|$pages_url|g" -e "s|@VERSION@|$version|g" -e "s|@APP_ID@|$app_id|g" \
    -e "s|@HOMEPAGE@|$homepage|g" -e "s|@FINGERPRINT@|$fingerprint|g" \
    "$root/packaging/flatpak/pages/index.html" > "$site/index.html"

history="$(ostree log --repo="$repo" "app/$app_id/$arch/$branch")"
grep -E '^(commit|Date)' <<<"$history" || true
deltas="$(find "$repo/deltas" -name superblock 2>/dev/null | wc -l)"
size="$(du -sh "$site" | cut -f1)"
echo "Site: $size, $deltas deltas"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    echo "Flatpak repository $version: $size, $deltas deltas, signed with $fingerprint" >> "$GITHUB_STEP_SUMMARY"
fi
ls -l "$bundle"
output publish=true
