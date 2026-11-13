#!/bin/sh
# Offscreen screenshots of ui/tests/MotifGallery.qml, PostGallery.qml, ComposerGallery.qml and PageGallery.qml (pages, thread, outbox, onboarding, accounts, network and settings, unread, search and lock sets; dark and light) into docs/screenshots (or $1). Needs the same Qt as qmltest.sh.
# Adapted from Pukaar's scripts/ui-shots.sh. The offscreen platform ignores the OS scheme, so the gallery sets Tokens.scheme itself.
set -e
QTD=${QTD:-$(ls -d /nix/store/*-qtdeclarative-6.9.2 2>/dev/null | head -1)}
QTB=${QTB:-$(ls -d /nix/store/*-qtbase-6.9.2 2>/dev/null | head -1)}
here=$(cd "$(dirname "$0")" && pwd)
out=$(cd "${1:-$here/../docs/screenshots}" 2>/dev/null && pwd || { mkdir -p "${1:-$here/../docs/screenshots}"; cd "${1:-$here/../docs/screenshots}" && pwd; })
cd "$here/../ui/tests"
for scheme in dark light; do
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" MotifGallery.qml -- $scheme "$out/motifs-$scheme.png"
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PostGallery.qml -- $scheme "$out/posts-$scheme.png"
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" ComposerGallery.qml -- $scheme "$out/composer-$scheme.png"
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/pages-$scheme.png"
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/thread-$scheme.png" thread
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/outbox-$scheme.png" outbox
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/onboarding-$scheme.png" onboarding
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/accounts-$scheme.png" accounts
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/network-$scheme.png" network
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/settings-$scheme.png" settings
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/unread-$scheme.png" unread
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/search-$scheme.png" search
  QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_LOGGING_RULES="qt.qpa.*=false;qt.text.*=false" \
  QT_PLUGIN_PATH="$QTB/lib/qt-6/plugins:$QTD/lib/qt-6/plugins" QML_IMPORT_PATH="$QTD/lib/qt-6/qml" \
    "$QTD/bin/qml" PageGallery.qml -- $scheme "$out/lock-$scheme.png" lock
done
ls "$out"/motifs-*.png "$out"/posts-*.png "$out"/composer-*.png "$out"/pages-*.png "$out"/thread-*.png "$out"/outbox-*.png "$out"/onboarding-*.png "$out"/accounts-*.png "$out"/network-*.png "$out"/settings-*.png "$out"/unread-*.png "$out"/search-*.png "$out"/lock-*.png
