#!/bin/sh
QT_QPA_PLATFORM=offscreen QML_IMPORT_PATH=/nix/store/0jnxd2cwya279hyr7hmklbpdb0298lg1-qtdeclarative-6.12.0/lib/qt-6/qml QT_PLUGIN_PATH=/nix/store/h7wxgv3wpq6vm4367px3jdg7k4dhf1hz-qtbase-6.12.0/lib/qt-6/plugins:/nix/store/0jnxd2cwya279hyr7hmklbpdb0298lg1-qtdeclarative-6.12.0/lib/qt-6/plugins timeout 30 /nix/store/0jnxd2cwya279hyr7hmklbpdb0298lg1-qtdeclarative-6.12.0/bin/qml "$@"
