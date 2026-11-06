#!/bin/sh
# Runs the UI smoke tests (ui/tests) offscreen. Needs Qt 6.9 qtdeclarative + qtbase in /nix/store, or set QTD and QTB.
set -e
QTD=${QTD:-$(ls -d /nix/store/*-qtdeclarative-6.9.2 2>/dev/null | head -1)}
QTB=${QTB:-$(ls -d /nix/store/*-qtbase-6.9.2 2>/dev/null | head -1)}
cd "$(dirname "$0")/../ui"
QT_QPA_PLATFORM=offscreen QML_IMPORT_PATH=$QTD/lib/qt-6/qml QT_PLUGIN_PATH=$QTB/lib/qt-6/plugins \
  "$QTD/bin/qmltestrunner" -input tests "$@"
