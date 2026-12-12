#!/usr/bin/env bash
# 交叉编译 neuron 的 Android (aarch64) 产物 —— 带 llama.cpp 腿（GGUF 向量化 / LLM）。
#
# 用法：
#   bash scripts/build-neuron-android.sh
#
# 环境变量（都有默认值）：
#   NEURON_DIR    本仓根（默认：脚本所在目录的上一级）
#   NDK_ROOT      NDK 根（默认：ANDROID_NDK / ANDROID_NDK_HOME / ANDROID_NDK_ROOT / $ANDROID_HOME/ndk/<ver>）
#   NDK_VERSION   默认 30.0.14904198
#   API_LEVEL     默认 21
#   TARGET        默认 aarch64-linux-android
#   ABI           默认 arm64-v8a
#   FEATURES      默认 candle,llamacpp
#   EXAMPLES      默认 "neuron_server gguf_embedding_probe"
#   CARGO_TARGET_DIR 默认 $NEURON_DIR/target-android
#
# ⚠️ **为什么需要这个脚本（2026-12-09 真机跑测撞出来的）**
#    llama.cpp 的 src/llama-mmap.cpp 在 __linux__ 分支里直接用
#    posix_madvise / POSIX_MADV_WILLNEED / POSIX_MADV_RANDOM
#    ⇒ ⇒ 那三个是 **glibc 的扩展**，Android 的 bionic **没有**
#    ⇒ ⇒ 交叉编译到 Android 时报
#    「use of undeclared identifier 'posix_madvise'」
#    ⇒ ⇒ llama-cpp-sys-2 整个构不出来（整个产物都出不来）。
#
# ⚠️ **修法只有一条：三个宏从 CFLAGS / CXXFLAGS 进去**
#    cmake 在**第一次 configure** 时把环境里的 CFLAGS / CXXFLAGS
#    读成 CMAKE_C_FLAGS / CMAKE_CXX_FLAGS
#    ⇒ ⇒ bionic 的 madvise(3) 语义一致（MADV_WILLNEED / MADV_RANDOM 都有定义）
#    ⇒ ⇒ 映射成 posix_madvise=madvise 是等价的
#    ⇒ ⇒ 且 llama.cpp 只判「非 0 就打一条 warn」⇒ ⇒ 返回值差异不影响正确性。
#
# ⚠️ **CFLAGS 是 cmake 的缓存变量** ⇒ ⇒ 缓存一旦存在，改环境变量**不生效**
#    ⇒ ⇒ 必须把那份 cmake 缓存删掉（脚本自己判、自己删、并且打印删了什么）
#    ⇒ ⇒ （2026-12-09 实测：只改 CFLAGS 不清缓存 ⇒ ⇒ 报的还是同一个错。）
#
# ⚠️ **不要试图用「自定义 cmake toolchain 文件」绕过**
#    llama-cpp-sys-2 的 build.rs 自己把
#    -DCMAKE_TOOLCHAIN_FILE=<NDK>/build/cmake/android.toolchain.cmake
#    传给 cmake ⇒ ⇒ 你设的 CMAKE_TOOLCHAIN_FILE 会被**静默覆盖**
#    ⇒ ⇒ 包装文件里的 add_compile_definitions 一次都没跑
#    ⇒ ⇒ （2026-12-09 实测：CMakeCache.txt 里 CMAKE_TOOLCHAIN_FILE 记的是 NDK 那一份，
#        不是包装文件 ⇒ ⇒ 包装文件是装饰品。）
#    ⇒ ⇒ 所以宏**只能**走 CFLAGS 这条路。
#
# ⚠️ **NDK 的 clang wrapper 在 Windows 上是 .cmd**
#    ⇒ ⇒ 这里按 host 选后缀（Linux / macOS 上没有后缀）。
#
# ⚠️ **设备侧还要单独推一份 libc++_shared.so**
#    ⇒ ⇒ 设备（Android 15）**没有** /system/lib64/libc++_shared.so
#    ⇒ ⇒ 不给 LD_LIBRARY_PATH ⇒ ⇒ 服务起不来（病根只是环境变量没给）。
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
NEURON_DIR="${NEURON_DIR:-$(cd "$SCRIPT_DIR/.." && pwd)}"
NDK_VERSION="${NDK_VERSION:-30.0.14904198}"
API_LEVEL="${API_LEVEL:-21}"
TARGET="${TARGET:-aarch64-linux-android}"
ABI="${ABI:-arm64-v8a}"
FEATURES="${FEATURES:-candle,llamacpp}"
EXAMPLES="${EXAMPLES:-neuron_server gguf_embedding_probe}"

die() { echo "::error::$1" >&2; exit 1; }

# ---- NDK ----
NDK="${NDK_ROOT:-}${ANDROID_NDK:+${ANDROID_NDK}}"
[ -n "$NDK" ] || NDK="${ANDROID_NDK_HOME:-}"
[ -n "$NDK" ] || NDK="${ANDROID_NDK_ROOT:-}"
[ -n "$NDK" ] || NDK="${NDK_ROOT:-}"
if [ -z "$NDK" ]; then
  for sdk in "${ANDROID_HOME:-}" "${ANDROID_SDK_ROOT:-}"; do
    if [ -n "$sdk" ] && [ -d "$sdk/ndk/$NDK_VERSION" ]; then NDK="$sdk/ndk/$NDK_VERSION"; break; fi
  done
fi
[ -n "$NDK" ] && [ -d "$NDK" ] || die "找不到 NDK（试 ANDROID_NDK / ANDROID_NDK_HOME / ANDROID_NDK_ROOT / NDK_ROOT，或 $ANDROID_HOME/ndk/$NDK_VERSION）"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) HOST_TAG="windows-x86_64"; CLANG_EXT=".cmd"; AR_NAME="llvm-ar.exe" ;;
  Linux*)  HOST_TAG="linux-x86_64"; CLANG_EXT=""; AR_NAME="llvm-ar" ;;
  Darwin*)
    if [ "$(uname -m)" = "arm64" ]; then HOST_TAG="darwin-arm64"; else HOST_TAG="darwin-x86_64"; fi
    CLANG_EXT=""; AR_NAME="llvm-ar"
    ;;
  *) die "只认 Windows / Linux / macOS（当前：$(uname -s)）" ;;
esac

NDKBIN="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin"
[ -d "$NDKBIN" ] || die "NDK 的工具链不在 $NDKBIN（host tag $HOST_TAG）"
CLANG="$NDKBIN/aarch64-linux-android$API_LEVEL-clang$CLANG_EXT"
CLANGXX="$NDKBIN/aarch64-linux-android$API_LEVEL-clang++$CLANG_EXT"
AR="$NDKBIN/$AR_NAME"
for f in "$CLANG" "$CLANGXX" "$AR"; do
  [ -f "$f" ] || die "NDK 的工具不在：$f"
done

# ---- cc / 链接器 ----
TARGET_UPPER="$(printf '%s' "$TARGET" | tr 'a-z-' 'A-Z_')"
TARGET_UNDERSCORE="$(printf '%s' "$TARGET" | tr '-' '_')"
export "CARGO_TARGET_${TARGET_UPPER}_LINKER=$CLANG"
export "CC_${TARGET_UNDERSCORE}=$CLANG"
export "CXX_${TARGET_UNDERSCORE}=$CLANGXX"
export "AR_${TARGET_UNDERSCORE}=$AR"
export ANDROID_NDK="$NDK"
export ANDROID_NDK_HOME="$NDK"
export ANDROID_ABI="$ABI"
export ANDROID_PLATFORM="android-$API_LEVEL"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$NEURON_DIR/target-android}"
# ⚠️ build.rs 在 Windows 上默认选 MSBuild 生成器 ⇒ ⇒ 交叉编译直接炸
#    （MSBUILD : error MSB1009）⇒ ⇒ 必须显式 Ninja。
export CMAKE_GENERATOR="${CMAKE_GENERATOR:-Ninja}"

# ---- bionic 没有 posix_madvise ⇒ ⇒ 三个宏必须从 CFLAGS 进去 ----
DEFS="-Dposix_madvise=madvise -DPOSIX_MADV_WILLNEED=MADV_WILLNEED -DPOSIX_MADV_RANDOM=MADV_RANDOM"
export CFLAGS="$DEFS"
export CXXFLAGS="$DEFS"
export "CFLAGS_${TARGET_UNDERSCORE}=$DEFS"
export "CXXFLAGS_${TARGET_UNDERSCORE}=$DEFS"

# ---- 陈旧的 cmake 缓存必须清掉（CMAKE_C_FLAGS 是缓存变量）----
BUILD_ROOT="$CARGO_TARGET_DIR/$TARGET/release/build"
STALE=0
for cache in "$BUILD_ROOT"/llama-cpp-sys-2/*/out/build/CMakeCache.txt; do
  [ -f "$cache" ] || continue
  if ! grep -q 'posix_madvise' "$cache"; then
    echo "::notice::发现陈旧的 cmake 缓存（里面没有 posix_madvise 宏）：$cache"
    STALE=1
  fi
done
if [ "$STALE" = 1 ]; then
  for d in "$BUILD_ROOT"/llama-cpp-sys-2; do
    [ -d "$d" ] || continue
    echo "::notice::删掉重建目录（**只是构建缓存**，可再生）：$d"
    rm -rf "$d"
  done
fi

echo "neuron    : $NEURON_DIR"
echo "ndk       : $NDK"
echo "target    : $TARGET (api $API_LEVEL, $ABI)"
echo "features  : $FEATURES"
echo "examples  : $EXAMPLES"
echo "target dir: $CARGO_TARGET_DIR"

# ---- 编 ----
BUILD_ARGS=(build --manifest-path "$NEURON_DIR/Cargo.toml" --target "$TARGET" --release
            --no-default-features --features "$FEATURES")
for ex in $EXAMPLES; do BUILD_ARGS+=(--example "$ex"); done
cargo "${BUILD_ARGS[@]}" "$@"

# ---- 产物核验 ----
for ex in $EXAMPLES; do
  ART="$CARGO_TARGET_DIR/$TARGET/release/examples/$ex"
  [ -f "$ART" ] || die "cargo 说编成功了，但 $ART 不在"
  printf 'OK: %s (%s bytes)\n' "$ART" "$(wc -c < "$ART" | tr -d ' ')"
done

echo "设备侧还要单独推这一份（设备上没有 /system/lib64/libc++_shared.so）："
echo "  $NDK/toolchains/llvm/prebuilt/$HOST_TAG/sysroot/usr/lib/$TARGET/libc++_shared.so"
