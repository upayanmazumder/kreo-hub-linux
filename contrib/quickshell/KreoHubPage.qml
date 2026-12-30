// Kreo KB Hub page for Quickshell.
//
// It reads the settings with `kreo-hub get --json` and changes them with
// `kreo-hub lighting`, `kreo-hub music` and `kreo-hub open`.
// It runs no other command. kreo-hub.service must run for the changes.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

Item {
    id: root

    implicitWidth: content.implicitWidth
    implicitHeight: content.implicitHeight

    // The command that runs the CLI. Change it if kreo-hub is not on PATH.
    property string kreoHub: "kreo-hub"

    // Hub names in index order. They match docs/spec/settings.md.
    readonly property var lightingNames: [
        "Static", "Breathing", "Color Cycle", "Reactive Line", "Raindrops",
        "Color Wheel", "Reactive Ripples", "Twinkling Stars", "Retro Snake",
        "Neon Stream", "Reaction Single Key", "Sinewave", "Color Windmill",
        "Color Waterfall", "Blossom", "Static Per Key", "Off"
    ]
    readonly property var musicNames: [
        "Audio dance - soft", "Dazzling - rock",
        "Clouds rise and snow fly - routine", "Light Field Change - voice",
        "The gurgling stream - regular", "Blooming - passion",
        "Pearl falling jade plate - rock", "Clouds follow the moon - passion",
        "Mountains and Flowing Waters - regular", "Raining like silk - regular"
    ]
    readonly property var editors: [
        { "section": "device", "label": "Device" },
        { "section": "keys", "label": "Keys" },
        { "section": "lighting", "label": "Lighting" },
        { "section": "audio", "label": "Audio" },
        { "section": "macros", "label": "Macros" }
    ]

    // The last values that `kreo-hub get --json` printed.
    property string mode: ""
    property int lighting: -1
    property int audio: -1
    property int gain: 19
    property int smoothness: 8
    property bool loaded: false

    property string errorText: ""
    property string warningText: ""
    property bool refreshPending: false
    readonly property bool busy: action.running

    function modeName(wire) {
        if (wire === "audio")
            return "Music"
        if (wire === "lighting")
            return "Lighting"
        if (wire === "native")
            return "Hub"
        return "Unknown"
    }

    function musicName(index) {
        if (index >= 0 && index < musicNames.length)
            return musicNames[index]
        return "None"
    }

    function refresh() {
        if (reader.running) {
            refreshPending = true
            return
        }
        reader.launching = true
        reader.running = true
    }

    function run(args) {
        if (action.running)
            return
        errorText = ""
        action.lastExit = 0
        action.command = [kreoHub].concat(args)
        action.launching = true
        action.running = true
    }

    function applyState(text) {
        let state
        try {
            state = JSON.parse(text)
        } catch (e) {
            errorText = "kreo-hub get printed no settings."
            return
        }
        mode = state.mode
        lighting = state.lighting
        audio = state.audio
        gain = state.gain
        smoothness = state.smoothness
        loaded = true
        lightingBox.currentIndex = lighting
        gainBox.value = gain
        smoothnessBox.value = smoothness
    }

    Component.onCompleted: refresh()
    onVisibleChanged: if (visible) refresh()

    Process {
        id: reader

        // True from the start request until the process starts or exits.
        // Quickshell emits neither signal when the command is missing.
        property bool launching: false

        command: [root.kreoHub, "get", "--json"]
        stdout: StdioCollector {
            onStreamFinished: root.applyState(this.text)
        }
        stderr: StdioCollector {
            onStreamFinished: root.warningText = this.text.trim()
        }
        onStarted: launching = false
        onRunningChanged: {
            if (!running && launching) {
                launching = false
                root.errorText = "Could not run " + root.kreoHub + ". Check that kreo-hub is on PATH."
            }
        }
        onExited: (exitCode, exitStatus) => {
            launching = false
            if (exitCode !== 0)
                root.errorText = "kreo-hub get failed. Check that kreo-hub is installed."
            if (root.refreshPending) {
                root.refreshPending = false
                root.refresh()
            }
        }
    }

    Process {
        id: action

        property int lastExit: 0
        property bool launching: false

        stderr: StdioCollector {
            id: actionErr

            onStreamFinished: {
                if (action.lastExit !== 0 && this.text.trim() !== "")
                    root.errorText = this.text.trim()
            }
        }
        onStarted: launching = false
        onRunningChanged: {
            if (!running && launching) {
                launching = false
                root.errorText = "Could not run " + root.kreoHub + ". Check that kreo-hub is on PATH."
            }
        }
        onExited: (exitCode, exitStatus) => {
            launching = false
            lastExit = exitCode
            if (exitCode !== 0) {
                const message = actionErr.text.trim()
                root.errorText = message !== "" ? message : "kreo-hub exited with code " + exitCode + "."
            }
            root.refresh()
        }
    }

    ColumnLayout {
        id: content

        anchors.fill: parent
        spacing: 12

        Label {
            Layout.fillWidth: true
            text: root.loaded ? "Mode: " + root.modeName(root.mode) : "Reading the Kreo settings."
            font.bold: true
        }

        GroupBox {
            Layout.fillWidth: true
            title: "Keyboard lighting"

            RowLayout {
                anchors.fill: parent
                spacing: 8

                ComboBox {
                    id: lightingBox

                    Layout.fillWidth: true
                    model: root.lightingNames
                    currentIndex: root.lighting
                    displayText: currentIndex < 0 ? "Pick a preset" : currentText
                }

                Button {
                    text: "Apply"
                    enabled: !root.busy && lightingBox.currentIndex >= 0
                    onClicked: root.run(["lighting", String(lightingBox.currentIndex)])
                }
            }
        }

        GroupBox {
            Layout.fillWidth: true
            title: "Music lighting"

            GridLayout {
                anchors.fill: parent
                columns: 2
                columnSpacing: 8
                rowSpacing: 8

                Label {
                    text: "Effect"
                }
                Label {
                    Layout.fillWidth: true
                    text: root.musicName(root.audio)
                    elide: Text.ElideRight
                }

                Label {
                    text: "Gain"
                }
                SpinBox {
                    id: gainBox

                    from: 5
                    to: 20
                    stepSize: 1
                    value: root.gain
                    editable: true
                    textFromValue: (value, locale) => (value / 10).toFixed(1)
                    // The CLI takes a dot as the decimal mark. Accept a comma too.
                    valueFromText: (text, locale) => Math.round(parseFloat(text.replace(",", ".")) * 10)
                    validator: DoubleValidator {
                        locale: "C"
                        bottom: 0.5
                        top: 2.0
                        decimals: 1
                        notation: DoubleValidator.StandardNotation
                    }
                }

                Label {
                    text: "Smoothness"
                }
                SpinBox {
                    id: smoothnessBox

                    from: 1
                    to: 12
                    value: root.smoothness
                    editable: true
                }

                Button {
                    text: "Change music effect in the Hub"
                    enabled: !root.busy
                    onClicked: root.run(["open", "audio"])
                }
                Button {
                    Layout.alignment: Qt.AlignRight
                    text: "Apply"
                    enabled: !root.busy
                    onClicked: root.run([
                        "music",
                        "--gain", (gainBox.value / 10).toFixed(1),
                        "--smoothness", String(smoothnessBox.value)
                    ])
                }
            }
        }

        GroupBox {
            Layout.fillWidth: true
            title: "Hub editors"

            Flow {
                anchors.fill: parent
                spacing: 8

                Repeater {
                    model: root.editors

                    Button {
                        required property var modelData

                        text: modelData.label
                        enabled: !root.busy
                        onClicked: root.run(["open", modelData.section])
                    }
                }
            }
        }

        Label {
            Layout.fillWidth: true
            visible: root.warningText !== ""
            text: root.warningText
            wrapMode: Text.Wrap
        }

        Label {
            Layout.fillWidth: true
            visible: root.errorText !== ""
            text: root.errorText
            color: "red"
            wrapMode: Text.Wrap
        }
    }
}
