#!/usr/bin/env bash

BOBE_NODE_VERSION="26.15.0"
BOBE_PI_VERSION="1.8.0"
BOBE_RG_VERSION="16.0.0"
BOBE_FD_VERSION="10.5.2"
BOBE_LIBATOMIC_SOURCE="gcc-14"
BOBE_LIBATOMIC_VERSION="14.2.0-4ubuntu2~24.04.1"
BOBE_PATCHELF_VERSION="0.19.3"

bobe_node_platform() {
    local system architecture
    system="$(uname -s)"
    architecture="$(uname -m)"
    case "$system" in
        Darwin) system="darwin" ;;
        Linux) system="linux" ;;
        *) echo "Unsupported Node platform: $system" >&2; return 1 ;;
    esac
    case "$architecture" in
        arm64|aarch64) architecture="arm64" ;;
        x86_64|amd64) architecture="x64" ;;
        *) echo "Unsupported Node architecture: $architecture" >&2; return 1 ;;
    esac
    printf '%s-%s\n' "$system" "$architecture"
}

bobe_node_archive_sha256() {
    case "$1" in
        darwin-arm64) echo "6de622de10ad1bd66a25d6d5d9cef09aafc9b9985a79e83dfa0d52f0c93be406" ;;
        darwin-x64) echo "4cb7bb2d4757f21159359588d340a77df31c6055af4948e0891de910474f7f06" ;;
        linux-arm64) echo "7fee839b2ac4e5f1ed4cf56c2e484b317e9ca8e06b7829fa10ba465a98251e67" ;;
        linux-x64) echo "a531f5c08156828506cb0db029ef0ed4c4411482a2961763bcb1408ff2dbc0c0" ;;
        *) echo "No pinned Node checksum for $1" >&2; return 1 ;;
    esac
}

bobe_sha256() {
    if command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$@" | awk '{print $1}'
    else
        sha256sum "$@" | awk '{print $1}'
    fi
}

bobe_fetch() {
    local url="$1" file="$2" expected="$3" download
    if [[ -f "$file" && "$(bobe_sha256 "$file")" != "$expected" ]]; then
        echo "Discarding cached download with a checksum mismatch: $file" >&2
        rm -f "$file"
    fi
    [[ -f "$file" ]] && return
    mkdir -p "$(dirname "$file")"
    download="$file.download-$$"
    if ! curl --fail --location --silent --show-error --connect-timeout 30 --speed-limit 1024 --speed-time 60 \
        --proto '=https' --proto-redir '=https' "$url" -o "$download"; then
        rm -f "$download"
        return 1
    fi
    if [[ "$(bobe_sha256 "$download")" != "$expected" ]]; then
        echo "Checksum mismatch for $url" >&2
        rm -f "$download"
        return 1
    fi
    mv "$download" "$file"
}

bobe_prepare_node() {
    local root="$1" platform archive_name archive expected node_home binary_hash
    platform="$(bobe_node_platform)" || return
    archive_name="node-v$BOBE_NODE_VERSION-$platform"
    archive="$root/.tools/cache/node/$archive_name.tar.gz"
    expected="$(bobe_node_archive_sha256 "$platform")" || return
    node_home="$root/.tools/node/$archive_name"
    bobe_fetch "https://nodejs.org/dist/v$BOBE_NODE_VERSION/$archive_name.tar.gz" "$archive" "$expected" || return
    binary_hash="$(tar -xOzf "$archive" "$archive_name/bin/node" | bobe_sha256)"
    if [[ ! -x "$node_home/bin/node" || ! -f "$node_home/lib/node_modules/npm/bin/npm-cli.js" ]] \
        || [[ "$(bobe_sha256 "$node_home/bin/node")" != "$binary_hash" ]]; then
        rm -rf "$node_home"
        mkdir -p "$root/.tools/node"
        tar -xzf "$archive" -C "$root/.tools/node"
    fi
    printf '%s\n' "$node_home"
}

bobe_stage_node() {
    local root="$1" node_home="$2" destination="$3" platform
    platform="$(bobe_node_platform)" || return
    mkdir -p "$destination/agent/licenses"
    install -m 0755 "$node_home/bin/node" "$destination/node"
    install -m 0644 "$node_home/LICENSE" "$destination/agent/licenses/node-LICENSE"
    if [[ "$platform" == linux-* ]]; then
        bobe_stage_libatomic "$root" "$platform" "$destination" || return
    fi
    [[ "$("$destination/node" --version)" == "v$BOBE_NODE_VERSION" ]] || {
        echo "Pinned Node runtime failed its version check" >&2
        return 1
    }
}

bobe_stage_libatomic() {
    local root="$1" platform="$2" destination="$3" architecture triplet machine archive package package_sha patchelf patchelf_sha
    case "$platform" in
        linux-arm64)
            architecture=arm64 triplet=aarch64-linux-gnu machine=aarch64
            archive=https://ports.ubuntu.com/ubuntu-ports
            package_sha=fdeab74e7ad8572cf69c7024e8040c7ac851f6e667d35f0d429e7a0352840f73
            patchelf_sha=2281dd071995b449b9ce7c53c71d6d56ec3a280ae1cc66b779442abf624f7c10 ;;
        linux-x64)
            architecture=amd64 triplet=x86_64-linux-gnu machine=x86_64
            archive=https://archive.ubuntu.com/ubuntu
            package_sha=fe49cbbc7be753528380c724a8eef5f1e31dffa9221f692c5069048d81c7449d
            patchelf_sha=38861b171079e440b25ac86483284f690d0ee7921dba98b0c8fe04a9b0a11667 ;;
        *) echo "No pinned libatomic for $platform" >&2; return 1 ;;
    esac
    command -v dpkg-deb >/dev/null || {
        echo "Bundling libatomic with the Linux Node runtime needs dpkg-deb (package dpkg)" >&2
        return 1
    }
    package="$root/.tools/cache/libatomic/libatomic1_${BOBE_LIBATOMIC_VERSION}_$architecture.deb"
    patchelf="$root/.tools/cache/patchelf/patchelf-$BOBE_PATCHELF_VERSION-$machine.tar.gz"
    bobe_fetch "$archive/pool/main/g/$BOBE_LIBATOMIC_SOURCE/${package##*/}" "$package" "$package_sha" ||
        bobe_fetch "https://launchpad.net/ubuntu/+archive/primary/+files/${package##*/}" "$package" "$package_sha" ||
        return
    bobe_fetch "https://github.com/NixOS/patchelf/releases/download/$BOBE_PATCHELF_VERSION/${patchelf##*/}" \
        "$patchelf" "$patchelf_sha" || return
    mkdir -p "$destination/agent/lib" "$destination/.patchelf"
    dpkg-deb --fsys-tarfile "$package" | tar -xO "./usr/lib/$triplet/libatomic.so.1.2.0" \
        >"$destination/agent/lib/libatomic.so.1" || return
    [[ -s "$destination/agent/lib/libatomic.so.1" ]] || { echo "libatomic1 package has no library" >&2; return 1; }
    chmod 0644 "$destination/agent/lib/libatomic.so.1"
    tar -xzf "$patchelf" -C "$destination/.patchelf" ./bin/patchelf || return
    "$destination/.patchelf/bin/patchelf" --set-rpath '$ORIGIN/agent/lib' "$destination/node" || return
    rm -rf "$destination/.patchelf"
    {
        printf 'lib/libatomic.so.1 is the GNU Atomic Library from GCC, unmodified from the Ubuntu\n'
        printf 'package libatomic1 %s (source package %s).\n' "$BOBE_LIBATOMIC_VERSION" "$BOBE_LIBATOMIC_SOURCE"
        printf 'It is licensed under the GNU General Public License version 3 or later with the\n'
        printf 'GCC Runtime Library Exception version 3.1, both reproduced below.\n'
        printf 'Corresponding source: https://launchpad.net/ubuntu/+source/%s/%s\n\n' \
            "$BOBE_LIBATOMIC_SOURCE" "$BOBE_LIBATOMIC_VERSION"
        cat "$root/third_party/libatomic/COPYING.RUNTIME"
        printf '\n'
        cat "$root/third_party/libatomic/COPYING3"
    } >"$destination/agent/licenses/libatomic-LICENSE" || return
    chmod 0644 "$destination/agent/licenses/libatomic-LICENSE"
}

bobe_stage_search_tools() {
    local root="$1" destination="$2" platform target tool version repo asset expected archive extracted
    platform="$(bobe_node_platform)" || return
    mkdir -p "$destination/bin" "$destination/licenses"
    for tool in rg fd; do
        case "$platform" in
            darwin-arm64) target=aarch64-apple-darwin ;;
            darwin-x64) target=x86_64-apple-darwin ;;
            linux-arm64)
                if [[ "$tool" == rg ]]; then target=aarch64-unknown-linux-gnu
                else target=aarch64-unknown-linux-musl; fi ;;
            linux-x64) target=x86_64-unknown-linux-musl ;;
        esac
        case "$tool:$platform" in
            rg:darwin-arm64) expected=5a145656d5067144001bfce6648767fd3254599aa736f1ffdb7fb907760b8ca1 ;;
            rg:darwin-x64) expected=aa9183b0e0bfac03c5818895ad18b75001c402d230063898abfe5a58cd413caa ;;
            rg:linux-arm64) expected=0b0bddcfaf42be1f3c56bf929d70defd1a2d96f2577aecbd7029a3734ddb4740 ;;
            rg:linux-x64) expected=54268ab4643c00a290a29b0086066d64b3f56236dd805ec64629a86f9bd29fd0 ;;
            fd:darwin-arm64) expected=81bf98a16d3d7230e4a9123fcede243d71ea31a577113476ed43f1cdf4773162 ;;
            fd:darwin-x64) expected=0f02e6000a8c896cd254cf4dccc7da1e604e77a32c6783609eed5e4cb07785e3 ;;
            fd:linux-arm64) expected=63ea52cb31586e6d98efa2f06d73d542f16c7d0c4af0f07b579aaf9714cf907a ;;
            fd:linux-x64) expected=7e2d07fa2b8807642aaec67b7e2972a9fbe4db26fcb340a7372392db42b26694 ;;
            *) echo "Unsupported native pi tool platform: $platform" >&2; return 1 ;;
        esac
        if [[ "$tool" == rg ]]; then
            version="$BOBE_RG_VERSION"
            repo=BurntSushi/ripgrep
            asset="ripgrep-$version-$target"
        else
            version="v$BOBE_FD_VERSION"
            repo=sharkdp/fd
            asset="fd-$version-$target"
        fi
        archive="$root/.tools/cache/pi-tools/$asset.tar.gz"
        bobe_fetch "https://github.com/$repo/releases/download/$version/$asset.tar.gz" "$archive" "$expected" || return
        extracted="$destination/.extract-$tool"
        mkdir "$extracted"
        tar -xzf "$archive" -C "$extracted" --strip-components=1
        install -m 0755 "$extracted/$tool" "$destination/bin/$tool"
        [[ -f "$extracted/LICENSE-MIT" ]] || {
            echo "Missing native tool license: $asset" >&2
            return 1
        }
        install -m 0644 "$extracted/LICENSE-MIT" "$destination/licenses/$tool-MIT"
        rm -rf "$extracted"
    done
}

bobe_sign_agent_modules() {
    local agent="$1"
    shift
    [[ -d "$agent" ]] || { echo "Missing agent distribution: $agent" >&2; return 1; }
    while IFS= read -r -d '' artifact; do
        if [[ "$(file -b "$artifact")" == *Mach-O* ]]; then
            codesign "$@" "$artifact"
        fi
    done < <(find "$agent" -type f -print0)
}
